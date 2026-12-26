//! Home and away server addresses, never locked to one (Plenty Core 0.34.9; Declan, 26 Dec 2026; the Standard 5.0.0
//! §7 and §9.6; the Carry list's row 90). A server has two boxes, "Server address (at home, optional)" and "Server
//! address (away from home)", and either one is enough. On Wi-Fi the home address is tried first and the away one is
//! used when home doesn't answer within 2 seconds ([`crate::http::HOME_TIMEOUT`]); on mobile data only the away
//! address is tried (the home one, when it's the only one). The choice is made again on every network change, after a
//! failed call and every 15 minutes while the app is open, and a quiet line says which address is in use. Some
//! people almost always use the away address; that's fine.
//!
//! ```
//! use plenty_sync::addresses::{order, Network};
//! let (home, away) = (Some("http://192.168.1.20:8787"), Some("https://connect.example.com"));
//! assert_eq!(order(home, away, Network::Wifi), ["http://192.168.1.20:8787", "https://connect.example.com"]);
//! assert_eq!(order(home, away, Network::Mobile), ["https://connect.example.com"]);
//! ```

use std::sync::OnceLock;

/// The connection the phone is on now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    /// Wi-Fi or Ethernet: home first, then away.
    Wifi,
    /// Mobile data: away only (home when it's the only address).
    Mobile,
    /// Not known (the computer, a test, or no connection): home first, then away.
    Unknown,
}

/// How the phone's connection is read: the shell's, set once as the app starts (`plenty_shell::phone::Phone::kept`).
pub type NetworkSource = fn() -> Network;

static SOURCE: OnceLock<NetworkSource> = OnceLock::new();

/// Sets how the phone's connection is read (once; later calls do nothing).
pub fn set_network_source(read: NetworkSource) {
    let _ = SOURCE.set(read);
}

/// The phone's connection now ([`Network::Unknown`] when nothing reads it).
pub fn network_now() -> Network {
    SOURCE.get().map_or(Network::Unknown, |read| read())
}

/// The choice is made again at least this often while the app is open (15 minutes).
pub const CHECK_EVERY_MS: i64 = 15 * 60 * 1000;

/// The addresses to try on this network, in order. Empty boxes are left out, and the same address twice is tried
/// once.
pub fn order(home: Option<&str>, away: Option<&str>, network: Network) -> Vec<String> {
    let given = |a: Option<&str>| {
        a.map(str::trim)
            .filter(|a| !a.is_empty())
            .map(str::to_string)
    };
    let (home, away) = (given(home), given(away));
    let mut out: Vec<String> = match network {
        Network::Mobile => away.or(home).into_iter().collect(),
        Network::Wifi | Network::Unknown => home.into_iter().chain(away).collect(),
    };
    out.dedup();
    out
}

/// Which address is in use, and when to choose again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    /// The address that answered last, or none yet.
    pub in_use: Option<String>,
    network: Option<Network>,
    checked_at: i64,
    failed: bool,
}

impl Choice {
    /// Whether to choose again now: nothing chosen yet, a call failed, the network changed, or 15 minutes went by.
    pub fn needs_check(&self, network: Network, now: i64) -> bool {
        self.in_use.is_none()
            || self.failed
            || self.network != Some(network)
            || now - self.checked_at >= CHECK_EVERY_MS
    }

    /// Chooses: the first address in [`order`] that `answers` (each try waits 2 seconds at home, longer away). The
    /// address chosen, or none when neither answered.
    pub fn pick(
        &mut self,
        home: Option<&str>,
        away: Option<&str>,
        network: Network,
        now: i64,
        mut answers: impl FnMut(&str) -> bool,
    ) -> Option<String> {
        self.network = Some(network);
        self.checked_at = now;
        self.in_use = order(home, away, network).into_iter().find(|a| answers(a));
        self.failed = self.in_use.is_none();
        self.in_use.clone()
    }

    /// A call to the address in use failed: the next call chooses again.
    pub fn failed(&mut self) {
        self.failed = true;
    }

    /// Whether the address in use is the home one.
    pub fn at_home(&self, home: Option<&str>) -> bool {
        matches!((&self.in_use, home), (Some(u), Some(h)) if u.trim() == h.trim())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const HOME: &str = "http://192.168.1.20:8787";
    const AWAY: &str = "https://connect.example.com";

    #[test]
    fn home_only() {
        assert_eq!(order(Some(HOME), None, Network::Wifi), [HOME]);
        // on mobile data the home address is still tried when it's the only one (a Tailscale address, say)
        assert_eq!(order(Some(HOME), Some(" "), Network::Mobile), [HOME]);
    }

    #[test]
    fn away_only() {
        assert_eq!(order(None, Some(AWAY), Network::Wifi), [AWAY]);
        assert_eq!(order(Some(""), Some(AWAY), Network::Mobile), [AWAY]);
    }

    #[test]
    fn both() {
        assert_eq!(order(Some(HOME), Some(AWAY), Network::Wifi), [HOME, AWAY]);
        assert_eq!(
            order(Some(HOME), Some(AWAY), Network::Unknown),
            [HOME, AWAY]
        );
        assert_eq!(order(Some(HOME), Some(AWAY), Network::Mobile), [AWAY]);
        assert_eq!(order(Some(HOME), Some(HOME), Network::Wifi), [HOME]);
        assert!(order(None, None, Network::Wifi).is_empty());
    }

    #[test]
    fn home_failing_uses_away_within_two_seconds() {
        assert_eq!(crate::http::HOME_TIMEOUT.as_secs(), 2);
        let mut c = Choice::default();
        let mut tried = Vec::new();
        let got = c.pick(Some(HOME), Some(AWAY), Network::Wifi, 1_000, |a| {
            tried.push(a.to_string());
            a == AWAY
        });
        assert_eq!(got.as_deref(), Some(AWAY));
        assert_eq!(tried, [HOME, AWAY]);
        assert!(!c.at_home(Some(HOME)));
        assert!(!c.needs_check(Network::Wifi, 2_000));
        // a failed call chooses again, and home answers this time
        c.failed();
        assert!(c.needs_check(Network::Wifi, 2_000));
        c.pick(Some(HOME), Some(AWAY), Network::Wifi, 3_000, |_| true);
        assert!(c.at_home(Some(HOME)));
        // neither answering: nothing in use, and the next call tries again
        assert_eq!(
            c.pick(Some(HOME), Some(AWAY), Network::Wifi, 4_000, |_| false),
            None
        );
        assert!(c.needs_check(Network::Wifi, 4_001));
    }

    #[test]
    fn wifi_to_mobile_data_chooses_again() {
        let mut c = Choice::default();
        assert!(c.needs_check(Network::Wifi, 0));
        c.pick(Some(HOME), Some(AWAY), Network::Wifi, 0, |_| true);
        assert!(c.at_home(Some(HOME)));
        assert!(!c.needs_check(Network::Wifi, 60_000));
        assert!(c.needs_check(Network::Mobile, 60_000));
        let mut tried = Vec::new();
        c.pick(Some(HOME), Some(AWAY), Network::Mobile, 60_000, |a| {
            tried.push(a.to_string());
            true
        });
        assert_eq!(tried, [AWAY]);
        assert_eq!(c.in_use.as_deref(), Some(AWAY));
        // and every 15 minutes on the same network
        assert!(!c.needs_check(Network::Mobile, 60_000 + CHECK_EVERY_MS - 1));
        assert!(c.needs_check(Network::Mobile, 60_000 + CHECK_EVERY_MS));
    }
}
