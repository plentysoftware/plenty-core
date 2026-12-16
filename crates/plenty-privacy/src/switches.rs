//! The privacy round's settings: their keys (kept in the app's settings file, the Kotlin `Prefs` style) and their
//! starting values (Declan's answer P4, 16 December 2026). Each app shows only the rows for the pieces it turns on
//! (`plenty_ui::privacy::Pieces`).
//!
//! ```
//! use plenty_privacy::switches::{Switches, SHARE_PRIVATELY};
//! let mut s = Switches::default();
//! assert!(s.share_privately && s.plain_names && s.rough_location && !s.offline);
//! assert_eq!(s.clipboard_clear_ms, 60_000);
//! assert!(s.set(SHARE_PRIVATELY, &serde_json::json!(false)));
//! assert!(!s.share_privately);
//! ```

use serde_json::{Map, Value};

/// Share privately: strip hidden details from everything this app shares.
pub const SHARE_PRIVATELY: &str = "plenty_share_privately";
/// Plain file names when sharing.
pub const PLAIN_NAMES: &str = "plenty_plain_names";
/// Rough location for outside services.
pub const ROUGH_LOCATION: &str = "plenty_rough_location";
/// Clear the clipboard this long after copying something sensitive (ms; 0 is never).
pub const CLIPBOARD_CLEAR_MS: &str = "plenty_clipboard_clear_ms";
/// Private notifications: no names or details.
pub const PRIVATE_NOTIFICATIONS: &str = "plenty_private_notifications";
/// Lock exports and backups with a password.
pub const LOCK_EXPORTS: &str = "plenty_lock_exports";
/// Offline mode: no outside connection at all, Plenty Connect included.
pub const OFFLINE: &str = "plenty_offline";
/// A proxy or Tor for outside services ("" off, "orbot", or "socks5://host:port" / "http://host:port").
pub const PROXY: &str = "plenty_proxy";
/// Keep for: clean up piled-up things after this many days (0 keeps everything).
pub const KEEP_FOR_DAYS: &str = "plenty_keep_for_days";

/// Every key, with its starting value (P4).
pub fn defaults() -> Vec<(&'static str, Value)> {
    let d = Switches::default();
    vec![
        (SHARE_PRIVATELY, Value::Bool(d.share_privately)),
        (PLAIN_NAMES, Value::Bool(d.plain_names)),
        (ROUGH_LOCATION, Value::Bool(d.rough_location)),
        (CLIPBOARD_CLEAR_MS, Value::from(d.clipboard_clear_ms)),
        (PRIVATE_NOTIFICATIONS, Value::Bool(d.private_notifications)),
        (LOCK_EXPORTS, Value::Bool(d.lock_exports)),
        (OFFLINE, Value::Bool(d.offline)),
        (PROXY, Value::String(d.proxy.clone())),
        (KEEP_FOR_DAYS, Value::from(d.keep_for_days)),
    ]
}

/// The settings a settings file, a Move or a copy on Plenty Connect may only turn **on** (the safe way), never off:
/// a crafted file can't quietly stop the protections. (key, its safe value)
pub fn guarded() -> Vec<(&'static str, Value)> {
    vec![
        (SHARE_PRIVATELY, Value::Bool(true)),
        (PLAIN_NAMES, Value::Bool(true)),
        (ROUGH_LOCATION, Value::Bool(true)),
        (PRIVATE_NOTIFICATIONS, Value::Bool(true)),
        (LOCK_EXPORTS, Value::Bool(true)),
    ]
}

/// The settings kept on this phone only (never taken from a file): offline mode and the proxy are about this phone
/// and its network, and a file setting a proxy could send the app's requests somewhere else.
pub const PHONE_ONLY: [&str; 2] = [OFFLINE, PROXY];

/// The switches as they are now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switches {
    /// [`SHARE_PRIVATELY`], on to start.
    pub share_privately: bool,
    /// [`PLAIN_NAMES`], on to start.
    pub plain_names: bool,
    /// [`ROUGH_LOCATION`], on to start.
    pub rough_location: bool,
    /// [`CLIPBOARD_CLEAR_MS`], 1 minute to start.
    pub clipboard_clear_ms: i64,
    /// [`PRIVATE_NOTIFICATIONS`], off to start.
    pub private_notifications: bool,
    /// [`LOCK_EXPORTS`], off to start.
    pub lock_exports: bool,
    /// [`OFFLINE`], off to start.
    pub offline: bool,
    /// [`PROXY`], off ("") to start.
    pub proxy: String,
    /// [`KEEP_FOR_DAYS`], off (0) to start.
    pub keep_for_days: i64,
}

impl Default for Switches {
    fn default() -> Self {
        Switches {
            share_privately: true,
            plain_names: true,
            rough_location: true,
            clipboard_clear_ms: 60_000,
            private_notifications: false,
            lock_exports: false,
            offline: false,
            proxy: String::new(),
            keep_for_days: 0,
        }
    }
}

impl Switches {
    /// Sets one by its key; false when the key isn't one of these, or the value isn't its kind.
    pub fn set(&mut self, key: &str, v: &Value) -> bool {
        let int = |v: &Value| v.as_i64();
        match (key, v) {
            (SHARE_PRIVATELY, Value::Bool(b)) => self.share_privately = *b,
            (PLAIN_NAMES, Value::Bool(b)) => self.plain_names = *b,
            (ROUGH_LOCATION, Value::Bool(b)) => self.rough_location = *b,
            (PRIVATE_NOTIFICATIONS, Value::Bool(b)) => self.private_notifications = *b,
            (LOCK_EXPORTS, Value::Bool(b)) => self.lock_exports = *b,
            (OFFLINE, Value::Bool(b)) => self.offline = *b,
            (CLIPBOARD_CLEAR_MS, v) => match int(v) {
                Some(ms) => self.clipboard_clear_ms = ms.clamp(0, 3_600_000),
                None => return false,
            },
            (KEEP_FOR_DAYS, v) => match int(v) {
                Some(d) => self.keep_for_days = d.clamp(0, 3650),
                None => return false,
            },
            (PROXY, Value::String(p)) => self.proxy = p.trim().chars().take(200).collect(),
            _ => return false,
        }
        true
    }

    /// From the settings file's values; keys missing keep their starting values.
    pub fn from_prefs(p: &Map<String, Value>) -> Switches {
        let mut s = Switches::default();
        for (k, _) in defaults() {
            if let Some(v) = p.get(k) {
                s.set(k, v);
            }
        }
        s
    }

    /// Into the settings file's values.
    pub fn to_prefs(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert(SHARE_PRIVATELY.into(), self.share_privately.into());
        m.insert(PLAIN_NAMES.into(), self.plain_names.into());
        m.insert(ROUGH_LOCATION.into(), self.rough_location.into());
        m.insert(CLIPBOARD_CLEAR_MS.into(), self.clipboard_clear_ms.into());
        m.insert(
            PRIVATE_NOTIFICATIONS.into(),
            self.private_notifications.into(),
        );
        m.insert(LOCK_EXPORTS.into(), self.lock_exports.into());
        m.insert(OFFLINE.into(), self.offline.into());
        m.insert(PROXY.into(), self.proxy.clone().into());
        m.insert(KEEP_FOR_DAYS.into(), self.keep_for_days.into());
        m
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_starting_values_are_declans() {
        let m: Map<String, Value> = defaults()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        assert_eq!(m, Switches::default().to_prefs());
        assert_eq!(m[SHARE_PRIVATELY], true);
        assert_eq!(m[PLAIN_NAMES], true);
        assert_eq!(m[ROUGH_LOCATION], true);
        assert_eq!(m[CLIPBOARD_CLEAR_MS], 60_000);
        for k in [PRIVATE_NOTIFICATIONS, LOCK_EXPORTS, OFFLINE] {
            assert_eq!(m[k], false, "{k}");
        }
        assert_eq!(m[PROXY], "");
        assert_eq!(m[KEEP_FOR_DAYS], 0);
    }

    #[test]
    fn round_trip_and_wrong_kinds() {
        let mut s = Switches::default();
        assert!(s.set(OFFLINE, &Value::Bool(true)));
        assert!(s.set(PROXY, &Value::String(" orbot ".into())));
        assert!(s.set(KEEP_FOR_DAYS, &Value::from(99_999)));
        assert!(!s.set(OFFLINE, &Value::from(1)));
        assert!(!s.set("font_size", &Value::from(1)));
        assert_eq!(s.proxy, "orbot");
        assert_eq!(s.keep_for_days, 3650);
        assert_eq!(Switches::from_prefs(&s.to_prefs()), s);
    }

    #[test]
    fn guarded_ones_are_safe_when_on() {
        for (k, safe) in guarded() {
            let d = defaults().into_iter().find(|(kk, _)| *kk == k).unwrap().1;
            assert_eq!(safe, Value::Bool(true), "{k}");
            assert!(d.is_boolean());
        }
    }
}
