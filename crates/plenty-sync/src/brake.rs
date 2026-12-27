//! The brake on mass deletes (Plenty Core 0.35.0, ENG-10; Plenty Connect 0.36.0's `delete-brake`). A phone that
//! wants to delete most of one kind of thing at once is stopped and the person is asked first ("This phone wants to
//! delete 2,400 of 2,500 contacts. Go ahead?"), so a fault, a bad import or a wrong tap can't empty the household's
//! copy. Two brakes, with the same limits by default (at least [`MIN`] things and more than [`SHARE`] per cent of
//! the kind):
//!
//! - **This phone's own:** before a round sends, a kind whose waiting deletes pass the limits keeps them back (the
//!   other changes still go) until the person answers. Nothing is lost: the things stay in the bin here.
//! - **The server's:** a sync's deletes can come back `error: "held"` (the server waits for the person's answer:
//!   they stay waiting here and go again with the next round, which the server takes as the same question) or
//!   `"kept"` (the person said Keep them: the things come back on this phone, [`SyncSource::keep_back`]).
//!
//! What waits is kept in the client's ledger ([`waiting`]), one line per kind, for the app's question (Core's one
//! dialog, red, with `plenty_ui::brake::question`). Go ahead ([`go_ahead`]) lets that kind's deletes through for an
//! hour, here and (when the server asked) on the server; Keep them ([`keep_them`]) brings every waiting delete of
//! that kind back here and tells the server to keep its copies.
//!
//! ```
//! use plenty_sync::brake::too_many;
//! assert!(too_many(2400, 2500));
//! assert!(!too_many(49, 60), "fewer than 50 never stop");
//! assert!(!too_many(50, 100), "half isn't more than half");
//! assert!(too_many(51, 100));
//! ```

use plenty_model::source::SyncSource;
use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

/// Fewer deletes of one kind than this never stop (Plenty Connect's default).
pub const MIN: usize = 50;
/// The share of a kind, in per cent, that a phone's deletes must pass to stop (Plenty Connect's default).
pub const SHARE: usize = 50;
/// How long a Go ahead holds (ms): an hour, as on the server.
pub const HOUR: i64 = 3_600_000;

const WAITING: &str = "connect.deletes_waiting";
const GO: &str = "connect.deletes_go.";

/// Whether `n` deletes out of `total` things of one kind pull the brake.
pub fn too_many(n: usize, total: usize) -> bool {
    let wide = |x: usize| u128::try_from(x).unwrap_or(u128::MAX);
    n >= MIN && wide(n) * 100 > wide(total) * wide(SHARE)
}

/// Deletes of one kind waiting for the person's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The collection (`contacts`).
    pub c: String,
    /// How many things this phone wants to delete.
    pub count: usize,
    /// How many there are of that kind.
    pub total: usize,
    /// The server's hold (`del_…`) when the server is waiting; None when this phone held them back itself.
    pub hold: Option<String>,
}

impl Held {
    fn to_json(&self) -> Value {
        json!({ "c": self.c, "count": self.count, "total": self.total, "hold": self.hold })
    }

    fn from_json(v: &Value) -> Option<Held> {
        let n = |k: &str| {
            v.get(k)
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0)
        };
        Some(Held {
            c: v.get("c")?.as_str()?.to_string(),
            count: n("count"),
            total: n("total"),
            hold: v.get("hold").and_then(Value::as_str).map(str::to_string),
        })
    }
}

/// Every kind whose deletes wait for the person, as the last round left them (kept between rounds and starts).
pub fn waiting(client: &Client) -> Vec<Held> {
    let text = client.ledger().get(WAITING).ok().flatten();
    let v: Value = text
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    v.as_array()
        .map(|a| a.iter().filter_map(Held::from_json).collect())
        .unwrap_or_default()
}

fn keep_waiting(client: &Client, all: &[Held]) -> Result<(), SyncError> {
    let ledger = client.ledger();
    if all.is_empty() {
        return ledger.remove(WAITING).map_err(SyncError::store);
    }
    let v = Value::Array(all.iter().map(Held::to_json).collect());
    ledger
        .put(WAITING, &v.to_string())
        .map_err(SyncError::store)
}

/// Keeps what this round found waiting: a kind found again replaces its line, a kind that went through is taken
/// off (`settled`: the kinds whose deletes all went or came back this round).
pub(crate) fn note(client: &Client, found: &[Held], settled: &[String]) -> Result<(), SyncError> {
    let mut all = waiting(client);
    all.retain(|h| !settled.contains(&h.c) && !found.iter().any(|f| f.c == h.c));
    all.extend(found.iter().cloned());
    keep_waiting(client, &all)
}

/// Whether the person said Go ahead to `c`'s deletes within the hour.
pub fn allowed(client: &Client, c: &str, now: i64) -> bool {
    let at = client
        .ledger()
        .get(&format!("{GO}{c}"))
        .ok()
        .flatten()
        .and_then(|t| t.parse::<i64>().ok());
    at.is_some_and(|at| now >= at && now - at < HOUR)
}

/// Go ahead: `c`'s deletes go through for the next hour. When the server is waiting too, it's told (`{ go: true }`)
/// so the person is asked once. The app runs a round next ("Sync now") to send them.
pub fn go_ahead(client: &Client, held: &Held) -> Result<(), SyncError> {
    let now = client.clock().now_ms();
    client
        .ledger()
        .put(&format!("{GO}{}", held.c), &now.to_string())
        .map_err(SyncError::store)?;
    if let Some(id) = &held.hold {
        answer(client, id, true)?;
    }
    note(client, &[], std::slice::from_ref(&held.c))
}

/// Keep them: every delete of `c` waiting on this phone comes back (out of the bin, nothing sent), and the server,
/// when it's waiting, is told to keep its copies (`{ go: false }`). Returns how many came back.
pub fn keep_them(
    client: &Client,
    source: &dyn SyncSource,
    held: &Held,
) -> Result<usize, SyncError> {
    if let Some(id) = &held.hold {
        answer(client, id, false)?;
    }
    let pending = source.pending(&held.c).map_err(SyncError::store)?;
    let mut back = 0;
    for p in pending.iter().filter(|p| p.change.deleted) {
        if source
            .keep_back(&p.change.c, &p.change.id, p.mark)
            .map_err(SyncError::store)?
        {
            back += 1;
        }
    }
    let _ = client.ledger().remove(&format!("{GO}{}", held.c));
    note(client, &[], std::slice::from_ref(&held.c))?;
    Ok(back)
}

/// The server's waiting deletes for this person, from any of their phones (`GET /api/v1/mine/deletes/held`).
pub fn server_held(client: &Client) -> Result<Vec<Held>, SyncError> {
    let v = client.call("GET", "/api/v1/mine/deletes/held", None)?;
    let n = |h: &Value, k: &str| {
        h.get(k)
            .and_then(Value::as_i64)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0)
    };
    Ok(v.get("held")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|h| h.get("state").and_then(Value::as_str) == Some("waiting"))
                .filter_map(|h| {
                    Some(Held {
                        c: h.get("c")?.as_str()?.to_string(),
                        count: n(h, "count"),
                        total: n(h, "total"),
                        hold: Some(h.get("id")?.as_str()?.to_string()),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Answers the server's hold `id` (`POST /api/v1/mine/deletes/held/<id>`, `{ go }`); gives the state it took
/// (`allowed` or `kept`).
pub fn answer(client: &Client, id: &str, go: bool) -> Result<String, SyncError> {
    let ok = id.len() == 12
        && id.starts_with("del_")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !ok {
        return Err(SyncError::new(
            "bad",
            "There's no waiting delete like that.",
        ));
    }
    let v = client.call(
        "POST",
        &format!("/api/v1/mine/deletes/held/{id}"),
        Some(&json!({ "go": go })),
    )?;
    Ok(v.get("state")
        .and_then(Value::as_str)
        .unwrap_or(if go { "allowed" } else { "kept" })
        .to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_match_the_servers_defaults() {
        assert!(!too_many(0, 0));
        assert!(!too_many(49, 49), "under 50, even all of them");
        assert!(too_many(50, 50));
        assert!(too_many(50, 99));
        assert!(!too_many(50, 100));
        assert!(!too_many(100, 300));
        assert!(too_many(usize::MAX, usize::MAX));
    }

    #[test]
    fn a_held_line_survives_its_json() {
        let h = Held {
            c: "contacts".into(),
            count: 2400,
            total: 2500,
            hold: Some("del_abcdefgh".into()),
        };
        assert_eq!(Held::from_json(&h.to_json()), Some(h.clone()));
        let mine = Held { hold: None, ..h };
        assert_eq!(Held::from_json(&mine.to_json()), Some(mine));
        assert!(Held::from_json(&json!({ "count": 3 })).is_none());
    }
}
