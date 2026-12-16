//! Offline mode, a proxy or Tor, and What this app sent, for the whole app (the privacy round, docs/PRIVACY-ROUND.md).
//!
//! - **Offline mode** (`plenty_offline`, off to start) stops every connection beyond this phone's Wi-Fi: each outside
//!   fetch ([`crate::http::fetch`], [`crate::http::fetch_limited`], [`crate::http::fetch_step`],
//!   [`crate::http::fetch_hop`], map tiles, [`crate::socket::Socket`]) and Plenty Connect itself
//!   ([`crate::http::UreqHttp`]). Sending to a phone nearby on the same Wi-Fi still works: it never leaves the room.
//!   A stopped fetch fails as "couldn't reach it"; the app says why with [`offline`].
//! - **A proxy or Tor** (`plenty_proxy`, off to start) carries outside fetches only, never the household's own
//!   Plenty Connect (Declan's answer P4). "orbot" is Orbot's SOCKS address on this phone; names are looked up by the
//!   proxy (`socks5h`), so no look-up leaks around it.
//! - **What this app sent**: each outside fetch's address goes to the app's recorder ([`set_recorder`]), which keeps
//!   the host only (`plenty_privacy::sent::record_in`).
//!
//! The app calls [`set`] at start and whenever the switches change.
//!
//! ```
//! use plenty_sync::outside::proxy_address;
//! assert_eq!(proxy_address("").unwrap(), None);
//! assert_eq!(proxy_address("orbot").unwrap().as_deref(), Some("socks5h://127.0.0.1:9050"));
//! assert_eq!(proxy_address("socks5://10.0.0.2:1080").unwrap().as_deref(), Some("socks5h://10.0.0.2:1080"));
//! assert!(proxy_address("ftp://x").is_err());
//! ```

use std::sync::RwLock;

/// Orbot's SOCKS address on the phone.
pub const ORBOT: &str = "socks5h://127.0.0.1:9050";

/// Words for an app to show when a fetch didn't happen because offline mode is on.
pub const OFFLINE_WORDS: &str =
    "Offline mode is on, so nothing goes online. Turn it off in Settings, Privacy and security.";

type Recorder = Box<dyn Fn(&str) + Send + Sync>;

struct State {
    offline: bool,
    proxy: Option<String>,
}

static STATE: RwLock<State> = RwLock::new(State {
    offline: false,
    proxy: None,
});
static RECORDER: RwLock<Option<Recorder>> = RwLock::new(None);

/// A proxy setting the app can't use, in plain words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProxyProblem {
    /// Not socks5:// or http:// with a host and a port.
    #[error("Type a proxy as socks5://address:port or http://address:port, or choose Orbot.")]
    NotUnderstood,
}

/// The proxy address for a `plenty_proxy` setting: None for "" (off), Orbot's for "orbot", and a SOCKS or HTTP
/// address with a host and a port. SOCKS always has the proxy look names up (`socks5h`).
pub fn proxy_address(setting: &str) -> Result<Option<String>, ProxyProblem> {
    let s = setting.trim();
    if s.is_empty() {
        return Ok(None);
    }
    if s.eq_ignore_ascii_case("orbot") {
        return Ok(Some(ORBOT.into()));
    }
    let (scheme, rest) = s.split_once("://").ok_or(ProxyProblem::NotUnderstood)?;
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "socks" | "socks5" | "socks5h" => "socks5h",
        "http" => "http",
        _ => return Err(ProxyProblem::NotUnderstood),
    };
    let rest = rest.trim_end_matches('/');
    let (host, port) = rest.rsplit_once(':').ok_or(ProxyProblem::NotUnderstood)?;
    let port: u16 = port.parse().map_err(|_| ProxyProblem::NotUnderstood)?;
    let host_ok = !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'[' | b']' | b':'));
    if port == 0 || !host_ok {
        return Err(ProxyProblem::NotUnderstood);
    }
    Ok(Some(format!("{scheme}://{host}:{port}")))
}

/// Sets offline mode and the proxy from the switches. A proxy setting that can't be used is refused (the proxy
/// stays off) and its problem given, so the app can say so.
pub fn set(offline: bool, proxy_setting: &str) -> Result<(), ProxyProblem> {
    let proxy = proxy_address(proxy_setting);
    if let Ok(mut s) = STATE.write() {
        s.offline = offline;
        s.proxy = proxy.clone().unwrap_or(None);
    }
    proxy.map(|_| ())
}

/// Whether offline mode is on.
pub fn offline() -> bool {
    STATE.read().map(|s| s.offline).unwrap_or(false)
}

/// The proxy outside fetches go through, if any.
pub fn proxy() -> Option<String> {
    STATE.read().ok().and_then(|s| s.proxy.clone())
}

/// The app's recorder for What this app sent (None: nothing is noted).
pub fn set_recorder(recorder: Option<Recorder>) {
    if let Ok(mut r) = RECORDER.write() {
        *r = recorder;
    }
}

/// Before an outside connection to `address`: false (don't go) when offline mode is on; else it's noted for What
/// this app sent.
pub fn may_go(address: &str) -> bool {
    if offline() {
        return false;
    }
    if let Ok(r) = RECORDER.read() {
        if let Some(f) = r.as_ref() {
            f(address);
        }
    }
    true
}

/// Before a connection to the household's own Plenty Connect: false when offline mode is on. Not noted (it isn't an
/// outside address) and never through the proxy.
pub fn may_reach_home() -> bool {
    !offline()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    // The switches are the whole app's, and other tests fetch from local servers side by side, so these tests only
    // read them, never change them.
    #[test]
    fn nothing_is_stopped_or_rerouted_until_the_app_says() {
        assert!(!offline());
        assert_eq!(proxy(), None);
        assert!(may_reach_home());
    }

    #[test]
    fn proxy_settings() {
        assert!(proxy_address("socks5://host").is_err());
        assert!(proxy_address("http://:80").is_err());
        assert!(proxy_address("http://a b:80").is_err());
        assert!(proxy_address("http://a:0").is_err());
        assert!(proxy_address("gopher://a:70").is_err());
        assert_eq!(
            proxy_address("HTTP://proxy.lan:3128/").unwrap().as_deref(),
            Some("http://proxy.lan:3128")
        );
        assert_eq!(proxy_address(" Orbot ").unwrap().as_deref(), Some(ORBOT));
    }
}
