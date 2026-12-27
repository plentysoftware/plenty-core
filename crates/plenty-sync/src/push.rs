//! Instant sync (Plenty Core 0.35.0, C1 and K1; on by default): an app listens for a tiny ping from Plenty Connect
//! through the phone's UnifiedPush distributor (no Google: ntfy, the Plenty Connect app, any other), and syncs
//! within seconds of a change. The 15-minute round stays as the fallback, and is all an app does with no push app
//! on the phone, with instant sync turned off, or with a server that doesn't send pings.
//!
//! The shell (`plenty_shell::push`) speaks UnifiedPush; this module keeps what it's told in the app's folder
//! (`plenty-push.json`, never in Core's state file), and tells the server the endpoint (`PUT /api/v1/push
//! {endpoint}`, `DELETE /api/v1/push` when it stops listening; Plenty Connect 0.36.0's `push` feature).
//!
//! ```
//! use plenty_sync::push::{pick_distributor, status, Instant, PushState};
//! let found = vec!["io.heckel.ntfy".to_string()];
//! assert_eq!(pick_distributor(None, &found).as_deref(), Some("io.heckel.ntfy"));
//! let s = PushState { endpoint: Some("https://ntfy.example.org/up1".into()), sent: Some("https://ntfy.example.org/up1".into()), ..PushState::default() };
//! assert_eq!(status(&s, 1, true, true), Instant::On);
//! assert_eq!(status(&PushState::default(), 0, true, true), Instant::NoPushApp);
//! ```

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rand_core::{OsRng, RngCore};
use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

/// The one-off job a ping starts (the shell's `PlentyWorker` runs a round for it, as for the 15-minute repeat).
pub const JOB: &str = "plenty.sync.push";
/// The server's hello lists this when it sends pings (Plenty Connect 0.36.0).
pub const FEATURE: &str = "push";
/// Where an app's instant sync state is kept, in its folder.
pub const FILE: &str = "plenty-push.json";

/// What an app knows about its instant sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushState {
    /// The person's switch (Settings › Plenty Connect › Instant sync): on by default.
    pub on: bool,
    /// This app's UnifiedPush instance token (random, made once, never shown).
    pub token: String,
    /// The push app it registered with (a package name).
    pub distributor: Option<String>,
    /// The address the push app gave (`NEW_ENDPOINT`).
    pub endpoint: Option<String>,
    /// The endpoint the server was last told (None: told nothing, or told to stop).
    pub sent: Option<String>,
    /// The server answered that instant sync is off for the household (an admin turned it off).
    pub server_off: bool,
    /// The push app refused the registration, in its words ("" when it gave none).
    pub failed: Option<String>,
    /// When the last ping came (ms; 0 never).
    pub last_ping: i64,
}

impl Default for PushState {
    fn default() -> PushState {
        PushState {
            on: true,
            token: String::new(),
            distributor: None,
            endpoint: None,
            sent: None,
            server_off: false,
            failed: None,
            last_ping: 0,
        }
    }
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    static L: Mutex<()> = Mutex::new(());
    L.lock().unwrap_or_else(|e| e.into_inner())
}

impl PushState {
    /// Reads the app's state (the default when there's none, or it can't be read).
    pub fn read(dir: &Path) -> PushState {
        let Some(v) = std::fs::read(path(dir))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            return PushState::default();
        };
        PushState {
            on: v.get("on").and_then(Value::as_bool).unwrap_or(true),
            token: text(&v, "token").unwrap_or_default(),
            distributor: text(&v, "distributor"),
            endpoint: text(&v, "endpoint"),
            sent: text(&v, "sent"),
            server_off: v.get("serverOff").and_then(Value::as_bool).unwrap_or(false),
            failed: v.get("failed").and_then(Value::as_str).map(str::to_string),
            last_ping: v.get("lastPing").and_then(Value::as_i64).unwrap_or(0),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "on": self.on,
            "token": self.token,
            "distributor": self.distributor,
            "endpoint": self.endpoint,
            "sent": self.sent,
            "serverOff": self.server_off,
            "failed": self.failed,
            "lastPing": self.last_ping,
        })
    }

    /// Changes the kept state with `f`, one change at a time in this process; returns what was kept.
    pub fn update(dir: &Path, f: impl FnOnce(&mut PushState)) -> PushState {
        let _held = lock();
        let mut s = PushState::read(dir);
        f(&mut s);
        let tmp = dir.join(format!("{FILE}.tmp"));
        if let Ok(b) = serde_json::to_vec(&s.to_json()) {
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, path(dir));
            }
        }
        s
    }
}

/// This app's instance token, made once (32 random hex digits).
pub fn token(dir: &Path) -> String {
    let s = PushState::update(dir, |s| {
        if s.token.is_empty() {
            let mut b = [0u8; 16];
            OsRng.fill_bytes(&mut b);
            s.token = b.iter().map(|x| format!("{x:02x}")).collect();
        }
    });
    s.token
}

/// Whether a message from the push app is for this app (its token).
pub fn is_mine(dir: &Path, token: &str) -> bool {
    let s = PushState::read(dir);
    !s.token.is_empty() && s.token == token
}

/// The push app to register with: the one chosen before while it's still on the phone, else the only one, else the
/// first by name (`found`: every distributor on the phone). `None` with none.
pub fn pick_distributor(saved: Option<&str>, found: &[String]) -> Option<String> {
    if let Some(s) = saved.filter(|s| found.iter().any(|f| f == s)) {
        return Some(s.to_string());
    }
    let mut all: Vec<&String> = found.iter().collect();
    all.sort();
    all.first().map(|s| (*s).clone())
}

/// What instant sync is doing, for Settings › Plenty Connect's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instant {
    /// Listening: changes arrive in seconds.
    On,
    /// Registered with the push app, waiting for its address, or for the server to hear it.
    Starting,
    /// The person turned it off: every 15 minutes (or as chosen).
    Off,
    /// No push app on this phone: syncing on the repeat.
    NoPushApp,
    /// The push app refused.
    Refused,
    /// The server doesn't send pings (older, or an admin turned instant sync off).
    ServerOff,
    /// Not joined.
    NotJoined,
}

impl Instant {
    /// The shared words' key for the line.
    pub fn key(self) -> &'static str {
        match self {
            Instant::On => "plenty_core_instant_on",
            Instant::Starting => "plenty_core_instant_starting",
            Instant::Off => "plenty_core_instant_off",
            Instant::NoPushApp => "plenty_core_instant_no_app",
            Instant::Refused => "plenty_core_instant_refused",
            Instant::ServerOff => "plenty_core_instant_server_off",
            Instant::NotJoined => "plenty_core_instant_not_joined",
        }
    }
}

/// What instant sync is doing: `distributors`, how many push apps the phone has; `heard_push`, the server's hello
/// listed [`FEATURE`].
pub fn status(s: &PushState, distributors: usize, joined: bool, heard_push: bool) -> Instant {
    if !joined {
        Instant::NotJoined
    } else if !s.on {
        Instant::Off
    } else if !heard_push || s.server_off {
        Instant::ServerOff
    } else if s.failed.is_some() && s.endpoint.is_none() {
        Instant::Refused
    } else if distributors == 0 && s.endpoint.is_none() {
        Instant::NoPushApp
    } else if s.endpoint.is_some() && s.endpoint == s.sent {
        Instant::On
    } else {
        Instant::Starting
    }
}

/// What the server should be told now: `Some(Some(e))` listen at `e`, `Some(None)` stop, `None` nothing to say.
pub fn to_tell(s: &PushState) -> Option<Option<String>> {
    let want = s.endpoint.clone().filter(|_| s.on);
    (want != s.sent).then_some(want)
}

/// Tells the server what changed ([`to_tell`]) and keeps what it heard. Nothing is sent to a server whose hello
/// didn't list [`FEATURE`]. Runs the network: never on the screen's thread.
pub fn tell_server(dir: &Path, client: &Client) -> Result<Instant, SyncError> {
    let s = PushState::read(dir);
    if !client.is_joined() {
        return Ok(Instant::NotJoined);
    }
    if !client.heard_feature(FEATURE) {
        return Ok(Instant::ServerOff);
    }
    if let Some(want) = to_tell(&s) {
        match &want {
            Some(e) => {
                let a = client.call("PUT", "/api/v1/push", Some(&json!({ "endpoint": e })))?;
                let on = a.get("on").and_then(Value::as_bool).unwrap_or(true);
                PushState::update(dir, |s| {
                    s.sent = Some(e.clone());
                    s.server_off = !on;
                });
            }
            None => {
                client.call("DELETE", "/api/v1/push", None)?;
                PushState::update(dir, |s| s.sent = None);
            }
        }
    }
    Ok(status(&PushState::read(dir), 1, true, true))
}

/// The push app gave an address: kept (the server is told by [`tell_server`]).
pub fn new_endpoint(dir: &Path, endpoint: &str) {
    let e = endpoint.trim().to_string();
    PushState::update(dir, |s| {
        s.endpoint = (!e.is_empty()).then_some(e);
        s.failed = None;
    });
}

/// The push app stopped (`UNREGISTERED`) or refused (`REGISTRATION_FAILED`, with its reason).
pub fn lost(dir: &Path, refused: Option<&str>) {
    PushState::update(dir, |s| {
        s.endpoint = None;
        s.failed = refused.map(str::to_string);
    });
}

/// A ping came at `now`: the app syncs now.
pub fn pinged(dir: &Path, now: i64) {
    PushState::update(dir, |s| s.last_ping = now);
}

/// The person's switch.
pub fn set_on(dir: &Path, on: bool) -> PushState {
    PushState::update(dir, |s| s.on = on)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_state_survives_and_the_token_is_made_once() {
        let d = tempfile::tempdir().unwrap();
        assert!(PushState::read(d.path()).on);
        let t = token(d.path());
        assert_eq!(t.len(), 32);
        assert_eq!(token(d.path()), t);
        assert!(is_mine(d.path(), &t));
        assert!(!is_mine(d.path(), "someone else"));
        new_endpoint(d.path(), " https://push.example.org/abc ");
        let s = PushState::read(d.path());
        assert_eq!(s.endpoint.as_deref(), Some("https://push.example.org/abc"));
        assert_eq!(
            to_tell(&s),
            Some(Some("https://push.example.org/abc".into()))
        );
        set_on(d.path(), false);
        let s = PushState::read(d.path());
        assert!(!s.on);
        // off, and the server never heard: nothing to say
        assert_eq!(to_tell(&s), None);
        pinged(d.path(), 7);
        assert_eq!(PushState::read(d.path()).last_ping, 7);
        lost(d.path(), Some("No account"));
        let s = PushState::read(d.path());
        assert_eq!(
            (s.endpoint, s.failed.as_deref()),
            (None, Some("No account"))
        );
    }

    #[test]
    fn what_the_server_is_told() {
        let mut s = PushState {
            endpoint: Some("https://p.example.org/1".into()),
            ..PushState::default()
        };
        assert_eq!(to_tell(&s), Some(Some("https://p.example.org/1".into())));
        s.sent = s.endpoint.clone();
        assert_eq!(to_tell(&s), None);
        s.on = false;
        assert_eq!(to_tell(&s), Some(None));
        s.sent = None;
        assert_eq!(to_tell(&s), None);
    }

    #[test]
    fn the_line_says_what_it_does() {
        let on = PushState {
            endpoint: Some("https://p.example.org/1".into()),
            sent: Some("https://p.example.org/1".into()),
            ..PushState::default()
        };
        assert_eq!(status(&on, 1, true, true), Instant::On);
        assert_eq!(status(&on, 1, false, true), Instant::NotJoined);
        assert_eq!(status(&on, 1, true, false), Instant::ServerOff);
        let admin_off = PushState {
            server_off: true,
            ..on.clone()
        };
        assert_eq!(status(&admin_off, 1, true, true), Instant::ServerOff);
        let off = PushState {
            on: false,
            ..on.clone()
        };
        assert_eq!(status(&off, 1, true, true), Instant::Off);
        assert_eq!(
            status(&PushState::default(), 0, true, true),
            Instant::NoPushApp
        );
        assert_eq!(
            status(&PushState::default(), 2, true, true),
            Instant::Starting
        );
        let refused = PushState {
            failed: Some(String::new()),
            ..PushState::default()
        };
        assert_eq!(status(&refused, 1, true, true), Instant::Refused);
        for i in [
            Instant::On,
            Instant::Starting,
            Instant::Off,
            Instant::NoPushApp,
            Instant::Refused,
            Instant::ServerOff,
            Instant::NotJoined,
        ] {
            assert!(i.key().starts_with("plenty_core_instant_"));
        }
    }

    #[test]
    fn the_push_app_chosen() {
        let found = vec!["org.b".to_string(), "org.a".to_string()];
        assert_eq!(pick_distributor(None, &found).as_deref(), Some("org.a"));
        assert_eq!(
            pick_distributor(Some("org.b"), &found).as_deref(),
            Some("org.b")
        );
        // the one chosen before was uninstalled
        assert_eq!(
            pick_distributor(Some("org.c"), &found).as_deref(),
            Some("org.a")
        );
        assert_eq!(pick_distributor(Some("org.c"), &[]), None);
    }
}
