//! The family live channel's client (Plenty Core, branch `joey-core`, for Little Joey's two parents and Need a hand?;
//! Plenty Find's live view later). A server that lists `live` in `hello.features` answers `POST /api/v1/live` as
//! soon as something this person can see changes (or after about 25 seconds with nothing), with the collections that
//! changed and any Need a hand? calls for them. It's a long poll through the same signed, sealed request as every
//! other call, so nothing new is needed on the wire, and it works at home and away.
//!
//! The app runs [`listen`] on its own thread while it's open, while a timer runs, or while "Get Need a hand? straight
//! away" is on (with the shell's `listen` service keeping the app alive). On "changed" it pulls at once. Without
//! `live` on the server, [`listen`] returns [`Ended::NotOnServer`] and the app falls back to syncing soon after each
//! change and when it comes to the front.
//!
//! ```
//! use plenty_sync::live::{has_live, Backoff};
//! assert!(has_live(&serde_json::json!({"features": ["settings-copy", "live"]})));
//! let mut b = Backoff::default();
//! assert_eq!(b.failed(), 2_000);
//! assert_eq!(b.failed(), 4_000);
//! b.worked();
//! assert_eq!(b.failed(), 2_000);
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

/// The feature a server lists in `hello.features` when it has the live channel.
pub const FEATURE: &str = "live";
/// The path of the long poll.
pub const PATH: &str = "/api/v1/live";
/// How long the server holds a quiet poll (the client's read timeout is longer).
pub const HOLD_MS: i64 = 25_000;

/// Whether a server's hello lists the live channel.
pub fn has_live(hello: &Value) -> bool {
    hello
        .get("features")
        .and_then(Value::as_array)
        .is_some_and(|f| f.iter().any(|x| x == FEATURE))
}

/// What one poll heard.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Heard {
    /// The collections with changes this person can see.
    pub changed: Vec<String>,
    /// Need a hand? calls (and their answers) for this person, as the server keeps them (`{id, data}`).
    pub nudges: Vec<Value>,
    /// Where to carry on from next time.
    pub cursor: i64,
}

impl Heard {
    /// Reads the server's answer. Anything odd is read as "nothing", never an error.
    pub fn read(v: &Value, cursor_before: i64) -> Heard {
        let changed = v
            .get("changed")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .filter(|c| !c.is_empty() && c.len() <= 64)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let nudges = v
            .get("nudges")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter(|n| n.is_object())
                    .take(50)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let cursor = v
            .get("cursor")
            .and_then(Value::as_i64)
            .filter(|c| *c >= 0)
            .unwrap_or(cursor_before);
        Heard {
            changed,
            nudges,
            cursor,
        }
    }

    /// Whether there's anything in it.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.nudges.is_empty()
    }
}

/// One poll: waits on the server until something changes in `collections` after `cursor`, or the server's hold
/// runs out. A server without the live channel answers 404, given back as an error with that status.
pub fn wait(client: &Client, cursor: i64, collections: &[&str]) -> Result<Heard, SyncError> {
    let body = json!({ "since": cursor, "c": collections });
    let v = client.call("POST", PATH, Some(&body))?;
    Ok(Heard::read(&v, cursor))
}

/// Waiting longer after each failure: 2 s, 4 s, 8 s… up to 5 minutes; back to 2 s once a poll works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Backoff {
    failures: u32,
}

impl Backoff {
    /// A poll failed: how long to wait before the next (ms).
    pub fn failed(&mut self) -> u64 {
        self.failures = self.failures.saturating_add(1);
        let shift = self.failures.saturating_sub(1).min(8);
        (2_000u64 << shift).min(300_000)
    }

    /// A poll worked.
    pub fn worked(&mut self) {
        self.failures = 0;
    }
}

/// Why [`listen`] stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// `stop` was set.
    Stopped,
    /// The server doesn't have the live channel (an older server): sync soon after changes instead.
    NotOnServer,
    /// This phone isn't joined (any more).
    NotJoined,
}

/// Listens until `stop` is set: each poll's news goes to `heard`; failures wait longer each time (checking `stop`
/// every second while waiting). Blocking: run it on its own thread.
pub fn listen(
    client: &Client,
    collections: &[&str],
    mut cursor: i64,
    stop: &AtomicBool,
    mut heard: impl FnMut(&Heard),
) -> Ended {
    let mut backoff = Backoff::default();
    while !stop.load(Ordering::Relaxed) {
        if !client.is_joined() {
            return Ended::NotJoined;
        }
        match wait(client, cursor, collections) {
            Ok(h) => {
                backoff.worked();
                cursor = h.cursor;
                if !h.is_empty() {
                    heard(&h);
                }
            }
            Err(e) if e.status == 404 => return Ended::NotOnServer,
            Err(_) => {
                let mut left = backoff.failed();
                while left > 0 && !stop.load(Ordering::Relaxed) {
                    let step = left.min(1_000);
                    std::thread::sleep(Duration::from_millis(step));
                    left -= step;
                }
            }
        }
    }
    Ended::Stopped
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn reads_answers_and_ignores_rubbish() {
        let v =
            json!({"changed": ["littlejoey", 5, ""], "nudges": [{"id": "n1"}, "x"], "cursor": 42});
        let h = Heard::read(&v, 7);
        assert_eq!(h.changed, vec!["littlejoey"]);
        assert_eq!(h.nudges.len(), 1);
        assert_eq!(h.cursor, 42);
        let quiet = Heard::read(&json!({"cursor": -3}), 7);
        assert!(quiet.is_empty());
        assert_eq!(quiet.cursor, 7);
        assert!(Heard::read(&json!("nonsense"), 9).is_empty());
    }

    #[test]
    fn backoff_tops_out_at_five_minutes() {
        let mut b = Backoff::default();
        let waits: Vec<u64> = (0..12).map(|_| b.failed()).collect();
        assert_eq!(&waits[..4], &[2_000, 4_000, 8_000, 16_000]);
        assert_eq!(*waits.last().unwrap(), 300_000);
    }

    #[test]
    fn features() {
        assert!(!has_live(&json!({"features": ["settings-copy"]})));
        assert!(!has_live(&json!({})));
    }
}
