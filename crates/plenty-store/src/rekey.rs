//! Records made before this phone joined Plenty Connect take this phone's ids when it joins: Plenty Core's id rule is
//! `<device prefix><local id>` (`dev_abcdefgh.…`), so two phones never clash and nobody else can take the id.
//! Records kept by person move to the person's id. References between records follow (a child's entries, a folder's
//! links), anywhere in a record's data, as whole values or as keys.
//!
//! It runs once for each server (the device prefix it ran for is kept in the ledger), after a pull and before the
//! first push. A record a paired phone sent across (Sync with another device) and that phone has already sent to the
//! server under its own prefix isn't made twice: this phone's copy goes onto that record (this phone's fields on
//! top, the last change winning as every change does), and references follow it there. Only records the server has
//! never had (rev 0) move; anything already there keeps its id.
//!
//! Plenty Core 0.32.0 took it in from the seven new apps (Little Joey, Bookmarks, News, Code Scanner, Health, Find and
//! Refuel each carried the same `crates/logic/src/rekey.rs`), with their tests: an app calls [`on_join`] from
//! `plenty_sync::Engine::ready_to_push`, which pulls first, so nothing is sent before it's done.
//!
//! ```
//! use plenty_store::{rekey, Store};
//! let dir = tempfile::tempdir().unwrap();
//! let s = Store::open(dir.path()).unwrap();
//! s.put("links", "l1", serde_json::json!({ "folder": "f1" }), 1).unwrap();
//! s.put("links", "f1", serde_json::json!({ "name": "Recipes" }), 1).unwrap();
//! let p = "dev_abcdefgh.";
//! let moves = rekey::on_join(&s, "links", p, |id, _| Some(format!("{p}{id}"))).unwrap();
//! assert_eq!(moves.len(), 2);
//! let l = s.get("links", "dev_abcdefgh.l1").unwrap().unwrap();
//! assert_eq!(l.data["folder"], "dev_abcdefgh.f1");
//! assert!(!rekey::due(&s, "links", p), "once for each server");
//! ```

use std::collections::BTreeMap;

use crate::{Store, StoreError, Stored, TakenIn};
use plenty_model::source::Ledger;
use serde_json::{Map, Value};

/// What moved: each old id and its new one.
pub type Moves = BTreeMap<String, String>;

/// Where the prefix it ran for is kept.
fn key(collection: &str) -> String {
    format!("app.rekeyed.{collection}")
}

/// Whether the move is still to do for this server (`prefix`: this phone's device prefix there; "" while not joined).
pub fn due(store: &Store, collection: &str, prefix: &str) -> bool {
    !prefix.is_empty()
        && Ledger::get(store, &key(collection))
            .ok()
            .flatten()
            .as_deref()
            != Some(prefix)
}

/// `dev_xxxxxxxx.` at the start of an id, if it has one (Plenty Core's `ids::device_part`).
pub fn device_part(id: &str) -> Option<&str> {
    let p = id.get(..13)?;
    let tail = p.get(4..12)?;
    (p.starts_with("dev_")
        && p.ends_with('.')
        && tail
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
    .then_some(p)
}

/// The data with every reference to a moved id (a whole string value, or an object's key) changed to the new id.
pub fn follow(v: &Value, moves: &Moves) -> Value {
    match v {
        Value::String(s) => Value::String(moves.get(s).cloned().unwrap_or_else(|| s.clone())),
        Value::Array(a) => Value::Array(a.iter().map(|x| follow(x, moves)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| {
                    (
                        moves.get(k).cloned().unwrap_or_else(|| k.clone()),
                        follow(x, moves),
                    )
                })
                .collect::<Map<String, Value>>(),
        ),
        other => other.clone(),
    }
}

/// `over`'s fields on top of `under`'s (or `over` itself when either isn't an object).
fn on_top(under: &Value, over: &Value) -> Value {
    match (under, over) {
        (Value::Object(u), Value::Object(o)) => {
            let mut m = u.clone();
            for (k, v) in o {
                m.insert(k.clone(), v.clone());
            }
            Value::Object(m)
        }
        _ => over.clone(),
    }
}

/// Moves the records made before joining to their new ids, once for this `prefix`. `rule(id, moved)` gives a record's
/// new id, or `None` to leave it: it's asked first with nothing moved, then again (for what it left) with every move
/// from the first round, for ids made from other ids (`<person>.<link id>`). A new id that is this phone's prefix and
/// the old id goes onto a paired phone's copy already on the server, when there is one. Gives what moved.
pub fn on_join(
    store: &Store,
    collection: &str,
    prefix: &str,
    rule: impl Fn(&str, &Moves) -> Option<String>,
) -> Result<Moves, String> {
    if !due(store, collection, prefix) {
        return Ok(Moves::new());
    }
    let err = |e: StoreError| e.to_string();
    let mut all = store.list(collection).map_err(err)?;
    all.extend(store.bin(collection).map_err(err)?);
    // records already on the server under a device prefix, by what follows the prefix
    let mut sent: BTreeMap<&str, &str> = BTreeMap::new();
    for s in all.iter().filter(|s| s.rev > 0) {
        if let Some(rest) = device_part(&s.id).and_then(|d| s.id.get(d.len()..)) {
            sent.entry(rest).or_insert(&s.id);
        }
    }
    let fresh: Vec<&Stored> = all.iter().filter(|s| s.rev == 0).collect();
    let mut moves = Moves::new();
    for s in &fresh {
        if let Some(to) = rule(&s.id, &Moves::new()).filter(|t| *t != s.id) {
            let to = match sent.get(s.id.as_str()) {
                Some(there) if to.strip_prefix(prefix) == Some(s.id.as_str()) => {
                    (*there).to_string()
                }
                _ => to,
            };
            moves.insert(s.id.clone(), to);
        }
    }
    let first = moves.clone();
    for s in &fresh {
        if !moves.contains_key(&s.id) {
            if let Some(to) = rule(&s.id, &first).filter(|t| *t != s.id) {
                moves.insert(s.id.clone(), to);
            }
        }
    }
    for s in &fresh {
        if let Some(to) = moves.get(&s.id) {
            move_one(store, collection, s, to, follow(&s.data, &moves)).map_err(err)?;
        }
    }
    // references in the records that stayed (a record something moved onto already has them)
    let onto: Vec<&String> = moves.values().collect();
    for s in all
        .iter()
        .filter(|s| !moves.contains_key(&s.id) && !onto.contains(&&s.id))
    {
        let data = follow(&s.data, &moves);
        if data != s.data {
            if s.deleted {
                store
                    .take_in(&TakenIn {
                        collection: collection.into(),
                        id: s.id.clone(),
                        rev: s.rev,
                        deleted: true,
                        deleted_at: s.deleted_at,
                        waiting: true,
                        data,
                    })
                    .map_err(err)?;
            } else {
                store.put(collection, &s.id, data, 0).map_err(err)?;
            }
        }
    }
    Ledger::put(store, &key(collection), prefix).map_err(|e| e.to_string())?;
    Ok(moves)
}

/// One record onto its new id: a new record waiting to be sent (in the bin if it was, its sharing and "on this phone
/// only" kept), or this phone's fields on top of a record already there. The old id goes.
fn move_one(
    store: &Store,
    collection: &str,
    s: &Stored,
    to: &str,
    data: Value,
) -> Result<(), StoreError> {
    match store.get(collection, to)? {
        Some(t) if !t.deleted => {
            // a copy deleted here before joining leaves the one that's there alone
            let both = on_top(&t.data, &data);
            if !s.deleted && both != t.data {
                store.take_in(&TakenIn {
                    collection: collection.into(),
                    id: to.into(),
                    rev: t.rev,
                    deleted: false,
                    deleted_at: None,
                    waiting: true,
                    data: both,
                })?;
            }
        }
        there => {
            store.take_in(&TakenIn {
                collection: collection.into(),
                id: to.into(),
                rev: there.map_or(0, |t| t.rev),
                deleted: s.deleted,
                deleted_at: s.deleted_at,
                waiting: true,
                data,
            })?;
            if s.share != "private" {
                store.set_share(collection, to, &s.share)?;
            }
            if s.here_only {
                store.set_here_only(collection, to, true)?;
            }
        }
    }
    store.forget(collection, &s.id)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use plenty_model::record::Record;
    use plenty_model::source::SyncSource;
    use serde_json::json;

    const P: &str = "dev_abcdefgh.";

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path()).unwrap();
        (dir, s)
    }

    fn bare(id: &str, _: &Moves) -> Option<String> {
        (!id.contains('.')).then(|| format!("{P}{id}"))
    }

    fn waiting(s: &Store) -> Vec<String> {
        s.pending("c")
            .unwrap()
            .into_iter()
            .map(|p| p.change.id)
            .collect()
    }

    /// A record as the server sends it.
    fn from_server(s: &Store, id: &str, rev: i64, data: Value) {
        let r: Record = serde_json::from_value(json!({
            "c": "c", "id": id, "rev": rev, "owner": "per_aaaaaaaa", "share": "household", "deleted": false,
            "data": data
        }))
        .unwrap();
        s.apply(&r).unwrap();
    }

    #[test]
    fn made_before_joining_goes_under_the_prefix_and_references_follow() {
        let (_d, s) = store();
        s.put("c", "f1", json!({"name": "Recipes"}), 1).unwrap();
        s.put("c", "l1", json!({"folder": "f1", "tags": ["f1"]}), 1)
            .unwrap();
        s.put("c", "fixed.one", json!({"of": {"f1": true}}), 1)
            .unwrap();
        s.set_share("c", "f1", "household").unwrap();
        let moves = on_join(&s, "c", P, bare).unwrap();
        assert_eq!(moves.len(), 2);
        assert!(s.get("c", "f1").unwrap().is_none());
        let f = s.get("c", &format!("{P}f1")).unwrap().unwrap();
        assert_eq!(f.share, "household");
        assert_eq!(f.rev, 0);
        let l = s.get("c", &format!("{P}l1")).unwrap().unwrap();
        assert_eq!(l.data["folder"], json!(format!("{P}f1")));
        assert_eq!(l.data["tags"][0], json!(format!("{P}f1")));
        let fixed = s.get("c", "fixed.one").unwrap().unwrap();
        assert_eq!(fixed.data["of"][format!("{P}f1")], json!(true));
        let mut w = waiting(&s);
        w.sort();
        assert_eq!(
            w,
            vec![format!("{P}f1"), format!("{P}l1"), "fixed.one".into()]
        );
    }

    #[test]
    fn it_runs_once_for_each_server() {
        let (_d, s) = store();
        assert!(!due(&s, "c", ""));
        assert!(due(&s, "c", P));
        on_join(&s, "c", P, bare).unwrap();
        assert!(!due(&s, "c", P));
        s.put("c", "later", json!({}), 1).unwrap();
        assert!(on_join(&s, "c", P, bare).unwrap().is_empty());
        assert!(s.get("c", "later").unwrap().is_some());
        // another server, another prefix: it runs again
        assert!(due(&s, "c", "dev_zzzzzzzz."));
    }

    #[test]
    fn what_the_server_has_keeps_its_id() {
        let (_d, s) = store();
        from_server(&s, "old", 4, json!({"a": 1}));
        on_join(&s, "c", P, bare).unwrap();
        assert!(s.get("c", "old").unwrap().is_some());
        assert!(waiting(&s).is_empty());
    }

    #[test]
    fn a_paired_phones_copy_goes_onto_what_that_phone_sent() {
        let (_d, s) = store();
        // the other phone joined first and sent its record under its own prefix; this phone has the copy it was sent
        from_server(&s, "dev_otherone.x1", 3, json!({"n": 1, "theirs": true}));
        s.put("c", "x1", json!({"n": 2}), 1).unwrap();
        s.put("c", "y1", json!({"about": "x1"}), 1).unwrap();
        on_join(&s, "c", P, bare).unwrap();
        assert!(s.get("c", "x1").unwrap().is_none());
        assert!(s.get("c", &format!("{P}x1")).unwrap().is_none());
        let x = s.get("c", "dev_otherone.x1").unwrap().unwrap();
        assert_eq!(x.rev, 3);
        assert_eq!(x.data, json!({"n": 2, "theirs": true}));
        let y = s.get("c", &format!("{P}y1")).unwrap().unwrap();
        assert_eq!(y.data["about"], json!("dev_otherone.x1"));
        // the same copy, unchanged: nothing to send for it
        let (_d2, s2) = store();
        from_server(&s2, "dev_otherone.x1", 3, json!({"n": 1}));
        s2.put("c", "x1", json!({"n": 1}), 1).unwrap();
        on_join(&s2, "c", P, bare).unwrap();
        assert!(waiting(&s2).is_empty());
        assert!(s2.get("c", "x1").unwrap().is_none());
    }

    #[test]
    fn ids_made_from_other_ids_follow_them_and_the_bin_and_phone_only_stay() {
        let (_d, s) = store();
        s.put("c", "l1", json!({}), 1).unwrap();
        s.put("c", "per_aaaaaaaa.l1", json!({"fav": true}), 1)
            .unwrap();
        s.put("c", "gone", json!({}), 1).unwrap();
        s.delete("c", "gone", 50).unwrap();
        s.put("c", "here", json!({}), 1).unwrap();
        s.set_here_only("c", "here", true).unwrap();
        let rule = |id: &str, moved: &Moves| match id.split_once('.') {
            None => Some(format!("{P}{id}")),
            Some((who, rest)) => moved.get(rest).map(|to| format!("{who}.{to}")),
        };
        on_join(&s, "c", P, rule).unwrap();
        assert!(s
            .get("c", &format!("per_aaaaaaaa.{P}l1"))
            .unwrap()
            .is_some());
        let g = s.get("c", &format!("{P}gone")).unwrap().unwrap();
        assert!(g.deleted);
        assert_eq!(g.deleted_at, Some(50));
        assert!(s.get("c", &format!("{P}here")).unwrap().unwrap().here_only);
        assert!(!waiting(&s).contains(&format!("{P}here")));
    }

    #[test]
    fn device_parts() {
        assert_eq!(device_part("dev_abcdefgh.x"), Some("dev_abcdefgh."));
        assert_eq!(device_part("dev_abc.x"), None);
        assert_eq!(device_part("per_abcdefgh.x"), None);
    }
}
