//! Sync clashes, shown and never silently lost (Plenty Core 0.35.0, K8; design page 38 `.clash`). When a thing was
//! changed on two phones while one was offline, the round sees it as it sends: Plenty Connect answers that it has a
//! newer copy (`conflict`, with `current`). This phone's change still goes on top (as before, so nothing waits),
//! and both versions are kept here as a clash for the person: Keep mine, Keep theirs or Keep both, listed under
//! Waiting for you. The one not kept stays here for [`KEEP_DAYS`] days in the clash's record, then goes.
//!
//! Only things (`Kind::Things`) are watched: a `Single` record and a `Merged` set are merged by the round already,
//! and a family store's extras keep the newest change.
//!
//! ```
//! use plenty_sync::clash::differences;
//! use serde_json::json;
//! let mine = json!({ "name": "Nan", "mobile": "0400 000 001", "address": "4 Example St" });
//! let theirs = json!({ "name": "Nan", "mobile": "0400 000 002", "address": "4 Example St" });
//! assert_eq!(differences(&mine, &theirs), vec!["mobile".to_string()]);
//! ```

use plenty_model::source::SyncSource;
use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

const CLASHES: &str = "connect.clashes";
/// How long a clash (and the version not kept) stays on this phone.
pub const KEEP_DAYS: i64 = 30;
/// The most clashes kept (the oldest go first).
pub const MOST: usize = 200;
const DAY: i64 = 86_400_000;

/// A thing changed on two phones: this phone's version (which went on top) and the other one.
#[derive(Debug, Clone, PartialEq)]
pub struct Clash {
    /// The collection.
    pub c: String,
    /// The thing's id.
    pub id: String,
    /// This phone's version (what the household has now).
    pub mine: Value,
    /// The version it went on top of.
    pub theirs: Value,
    /// When this phone saw the clash (ms).
    pub at: i64,
}

impl Clash {
    fn to_json(&self) -> Value {
        json!({ "c": self.c, "id": self.id, "mine": self.mine, "theirs": self.theirs, "at": self.at })
    }

    fn from_json(v: &Value) -> Option<Clash> {
        Some(Clash {
            c: v.get("c")?.as_str()?.to_string(),
            id: v.get("id")?.as_str()?.to_string(),
            mine: v.get("mine").cloned().unwrap_or(Value::Null),
            theirs: v.get("theirs").cloned().unwrap_or(Value::Null),
            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
        })
    }

    /// The fields that differ, in the order they come (for marking them side by side).
    pub fn differences(&self) -> Vec<String> {
        differences(&self.mine, &self.theirs)
    }
}

/// The top-level fields whose values differ between two versions (a field only one has counts), in the order
/// `mine` has them, then the ones only `theirs` has.
pub fn differences(mine: &Value, theirs: &Value) -> Vec<String> {
    let empty = serde_json::Map::new();
    let a = mine.as_object().unwrap_or(&empty);
    let b = theirs.as_object().unwrap_or(&empty);
    let mut out: Vec<String> = a
        .iter()
        .filter(|(k, v)| b.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .collect();
    out.extend(b.keys().filter(|k| !a.contains_key(*k)).cloned());
    out
}

/// Every clash waiting for the person, newest first.
pub fn all(client: &Client) -> Vec<Clash> {
    let now = client.clock().now_ms();
    let mut out: Vec<Clash> = read(client)
        .into_iter()
        .filter(|c| now - c.at < KEEP_DAYS * DAY)
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

fn read(client: &Client) -> Vec<Clash> {
    let text = client.ledger().get(CLASHES).ok().flatten();
    text.and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| {
            v.as_array()
                .map(|a| a.iter().filter_map(Clash::from_json).collect())
        })
        .unwrap_or_default()
}

fn write(client: &Client, all: &[Clash]) -> Result<(), SyncError> {
    let ledger = client.ledger();
    if all.is_empty() {
        return ledger.remove(CLASHES).map_err(SyncError::store);
    }
    let v = Value::Array(all.iter().map(Clash::to_json).collect());
    ledger
        .put(CLASHES, &v.to_string())
        .map_err(SyncError::store)
}

/// Keeps a clash the round found (one per thing: a newer clash on the same thing replaces it; the oldest go past
/// [`MOST`], and any older than [`KEEP_DAYS`]).
pub(crate) fn note(client: &Client, clash: Clash) -> Result<(), SyncError> {
    let now = client.clock().now_ms();
    let mut kept = read(client);
    kept.retain(|k| !(k.c == clash.c && k.id == clash.id) && now - k.at < KEEP_DAYS * DAY);
    kept.push(clash);
    kept.sort_by(|a, b| a.at.cmp(&b.at));
    let extra = kept.len().saturating_sub(MOST);
    kept.drain(..extra);
    write(client, &kept)
}

/// What the person chose for a clash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// This phone's version (it's the household's already: the clash just goes).
    Mine,
    /// The other version: written here again, and sent with the next round.
    Theirs,
    /// Both: the other version comes back as a copy of its own, beside this phone's.
    Both,
}

/// Settles a clash as the person chose, through the app's store ([`SyncSource::write_back`]): Keep theirs writes
/// the other version over this phone's, Keep both writes it as a new thing with a new id under this install's
/// prefix (returned). The clash goes from the list either way, once the write worked.
pub fn settle(
    client: &Client,
    source: &dyn SyncSource,
    clash: &Clash,
    keep: Keep,
) -> Result<Option<String>, SyncError> {
    let made = match keep {
        Keep::Mine => None,
        Keep::Theirs => {
            if !source
                .write_back(&clash.c, &clash.id, &clash.theirs)
                .map_err(SyncError::store)?
            {
                return Err(cant_write());
            }
            None
        }
        Keep::Both => {
            let prefix = client.prefix().ok_or_else(SyncError::not_joined)?;
            let id = format!(
                "{prefix}{}",
                plenty_crypto::keys::random_bytes(6)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            );
            if !source
                .write_back(&clash.c, &id, &clash.theirs)
                .map_err(SyncError::store)?
            {
                return Err(cant_write());
            }
            Some(id)
        }
    };
    let mut kept = read(client);
    kept.retain(|k| !(k.c == clash.c && k.id == clash.id));
    write(client, &kept)?;
    Ok(made)
}

fn cant_write() -> SyncError {
    SyncError::new(
        "clash",
        "This app can't write that version back yet, so both are kept as they are.",
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn differences_are_each_field_that_changed() {
        let mine = json!({ "a": 1, "b": 2, "c": 3 });
        let theirs = json!({ "a": 1, "b": 5, "d": 4 });
        assert_eq!(differences(&mine, &theirs), vec!["b", "c", "d"]);
        assert!(differences(&mine, &mine).is_empty());
        assert_eq!(differences(&json!(null), &json!({ "x": 1 })), vec!["x"]);
    }

    #[test]
    fn a_clash_survives_its_json() {
        let c = Clash {
            c: "contacts".into(),
            id: "dev_abcdefgh.c1".into(),
            mine: json!({ "mobile": "0400 000 001" }),
            theirs: json!({ "mobile": "0400 000 002" }),
            at: 42,
        };
        assert_eq!(Clash::from_json(&c.to_json()), Some(c.clone()));
        assert_eq!(c.differences(), vec!["mobile"]);
    }
}
