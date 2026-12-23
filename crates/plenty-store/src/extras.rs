//! The family store kept in an app's [`Store`] (Plenty Core 0.34.3; Talk's TALK-05): extras by collection and key,
//! the newest change winning ([`plenty_model::extras`]).
//!
//! - **Where:** a collection of the app's own whose name ends in `-extras` (Talk's `talk-extras`), one record per key:
//!   `{"key", "value", "changed"}`.
//! - **Ids:** `<person id>.<key>` once joined, so every phone of the person writes the same record and nobody else
//!   can take it (`plenty_model::ids`). Before joining, `here.<key>`, kept on this phone only until [`Extras::rekey`]
//!   moves it under the person's id. A key that isn't an id's shape (or is too long) is hashed into the id; the key
//!   itself is always in the data.
//! - **Syncing:** [`Store::apply`](crate::Store) for an `-extras` collection keeps the newest change both ways: an
//!   older copy from the server never replaces a newer one here (which is then sent again), and a newer one from the
//!   server replaces one waiting here. So a phone coming back after a reinstall, or a second phone, can never send an
//!   older value over a newer one, whatever the order the phones sync in.
//!
//! ```
//! use plenty_model::extras::FamilyStore;
//! use plenty_store::{extras::Extras, Store};
//! let dir = tempfile::tempdir().unwrap();
//! let store = Store::open(dir.path()).unwrap();
//! let x = Extras::new(&store).with_person(Some("per_aaaaaaaa"));
//! assert!(x.put("talk-extras", "colour:0412345678", serde_json::json!("#1D4ED8"), 10));
//! assert!(!x.put("talk-extras", "colour:0412345678", serde_json::json!("#BE123C"), 9));
//! assert_eq!(x.get("talk-extras", "colour:0412345678").unwrap().value, "#1D4ED8");
//! assert_eq!(store.list("talk-extras").unwrap()[0].id, "per_aaaaaaaa.colour:0412345678");
//! ```

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use plenty_model::extras::{newer, Extra, FamilyStore};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{Store, StoreError, Stored};

pub use plenty_model::extras::{is_extras, SUFFIX};

/// The start of an extra's id before joining (kept on this phone only).
pub const HERE: &str = "here.";
/// The longest key kept as it is in the id (longer ones are hashed).
const LONGEST_KEY: usize = 100;

/// The key's part of an id: the key itself when it's an id's shape (`[A-Za-z0-9_.:-]`, at most 100 long), else
/// `h-` and its SHA-256.
///
/// ```
/// use plenty_store::extras::id_part;
/// assert_eq!(id_part("note:412345678:1766400000000"), "note:412345678:1766400000000");
/// assert!(id_part("colour:Sam Smith").starts_with("h-"));
/// ```
pub fn id_part(key: &str) -> String {
    let plain = !key.is_empty()
        && key.len() <= LONGEST_KEY
        && !key.starts_with("h-")
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'));
    if plain {
        key.to_string()
    } else {
        format!(
            "h-{}",
            URL_SAFE_NO_PAD.encode(Sha256::digest(key.as_bytes()))
        )
    }
}

/// When a kept record's extra last changed (its data's `changed`; 0 when it has none).
pub fn changed_of(data: &Value) -> i64 {
    data.get("changed").and_then(Value::as_i64).unwrap_or(0)
}

fn extra_of(s: &Stored) -> Option<Extra> {
    Some(Extra {
        key: s.data.get("key")?.as_str()?.to_string(),
        value: s.data.get("value").cloned().unwrap_or(Value::Null),
        changed: changed_of(&s.data),
    })
}

/// An app's family store in its [`Store`].
pub struct Extras<'a> {
    store: &'a Store,
    person: Option<String>,
}

impl<'a> Extras<'a> {
    /// The family store in `store`, before joining (every extra kept on this phone only).
    pub fn new(store: &'a Store) -> Extras<'a> {
        Extras {
            store,
            person: None,
        }
    }

    /// The same for the person joined (`Client::person_id()`); `None`: not joined.
    pub fn with_person(mut self, person: Option<&str>) -> Extras<'a> {
        self.person = person.filter(|p| !p.is_empty()).map(str::to_string);
        self
    }

    fn id(&self, key: &str) -> String {
        match &self.person {
            Some(p) => format!("{p}.{}", id_part(key)),
            None => format!("{HERE}{}", id_part(key)),
        }
    }

    /// Every kept record for `key`, newest first (one under the person's id, perhaps one from before joining).
    fn kept(&self, collection: &str, key: &str) -> Result<Vec<Stored>, StoreError> {
        let mut ids = vec![self.id(key)];
        if self.person.is_some() {
            ids.push(format!("{HERE}{}", id_part(key)));
        }
        let mut out: Vec<Stored> = Vec::new();
        for id in ids {
            if let Some(s) = self.store.get(collection, &id)? {
                if !s.deleted && s.data.get("key").and_then(Value::as_str) == Some(key) {
                    out.push(s);
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(changed_of(&s.data)));
        Ok(out)
    }

    /// Moves every extra made before joining under the person's id (call it before each round's send: the round's
    /// `before_push`). Where the person's record is newer, the one from before joining just goes. Returns how many
    /// moved.
    pub fn rekey(&self, collection: &str) -> Result<usize, StoreError> {
        let Some(person) = self.person.clone() else {
            return Ok(0);
        };
        let mut moved = 0;
        for s in self.store.list(collection)? {
            let Some(part) = s.id.strip_prefix(HERE) else {
                continue;
            };
            let to = format!("{person}.{part}");
            let theirs = self.store.get(collection, &to)?;
            if theirs.is_none_or(|t| changed_of(&s.data) > changed_of(&t.data)) {
                self.store.put(collection, &to, s.data.clone(), 0)?;
                moved += 1;
            }
            self.store.forget(collection, &s.id)?;
        }
        Ok(moved)
    }

    /// Keeps `value` under `key`, changed at `changed`; Err when the store couldn't be written.
    pub fn try_put(
        &self,
        collection: &str,
        key: &str,
        value: Value,
        changed: i64,
    ) -> Result<bool, StoreError> {
        let here = self.kept(collection, key)?;
        if !newer(here.first().and_then(extra_of).as_ref(), changed) {
            return Ok(false);
        }
        let id = self.id(key);
        self.store.put(
            collection,
            &id,
            json!({"key": key, "value": value, "changed": changed}),
            changed,
        )?;
        if self.person.is_none() {
            // nobody's id yet: it never leaves the phone until rekey moves it under the person's
            self.store.set_here_only(collection, &id, true)?;
        }
        Ok(true)
    }

    /// Every extra in `collection`; Err when the store couldn't be read.
    pub fn try_all(&self, collection: &str) -> Result<Vec<Extra>, StoreError> {
        let mut by_key: std::collections::BTreeMap<String, Extra> =
            std::collections::BTreeMap::new();
        for e in self.store.list(collection)?.iter().filter_map(extra_of) {
            if newer(by_key.get(&e.key), e.changed) {
                by_key.insert(e.key.clone(), e);
            }
        }
        Ok(by_key.into_values().collect())
    }
}

impl FamilyStore for Extras<'_> {
    fn get(&self, collection: &str, key: &str) -> Option<Extra> {
        self.kept(collection, key).ok()?.first().and_then(extra_of)
    }

    fn put(&self, collection: &str, key: &str, value: Value, changed: i64) -> bool {
        self.try_put(collection, key, value, changed)
            .unwrap_or(false)
    }

    fn all(&self, collection: &str) -> Vec<Extra> {
        self.try_all(collection).unwrap_or_default()
    }
}

/// An app's family store that owns its [`Store`] (for a door or a background job that keeps it for good).
pub struct OwnedExtras {
    store: std::sync::Arc<Store>,
    person: std::sync::Mutex<Option<String>>,
}

impl OwnedExtras {
    /// The family store in `store`, for the person joined (`None`: not joined).
    pub fn new(store: std::sync::Arc<Store>, person: Option<&str>) -> OwnedExtras {
        OwnedExtras {
            store,
            person: std::sync::Mutex::new(person.map(str::to_string)),
        }
    }

    /// The person joined changed (joined, or left).
    pub fn set_person(&self, person: Option<&str>) {
        *self.person.lock().unwrap_or_else(|e| e.into_inner()) = person.map(str::to_string);
    }

    fn view(&self) -> Extras<'_> {
        let p = self
            .person
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Extras::new(&self.store).with_person(p.as_deref())
    }

    /// [`Extras::rekey`].
    pub fn rekey(&self, collection: &str) -> Result<usize, StoreError> {
        self.view().rekey(collection)
    }
}

impl FamilyStore for OwnedExtras {
    fn get(&self, collection: &str, key: &str) -> Option<Extra> {
        self.view().get(collection, key)
    }

    fn put(&self, collection: &str, key: &str, value: Value, changed: i64) -> bool {
        self.view().put(collection, key, value, changed)
    }

    fn all(&self, collection: &str) -> Vec<Extra> {
        self.view().all(collection)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_model::record::Record;
    use plenty_model::source::SyncSource;
    use serde_json::Map;

    const C: &str = "talk-extras";
    const ME: &str = "per_aaaaaaaa";

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path()).unwrap();
        (dir, s)
    }

    fn from_server(id: &str, key: &str, value: Value, changed: i64, rev: i64) -> Record {
        Record {
            c: C.into(),
            id: id.into(),
            rev,
            owner: ME.into(),
            share: "private".into(),
            deleted: false,
            updated: None,
            data: json!({"key": key, "value": value, "changed": changed}),
            gone: None,
            other: Map::new(),
        }
    }

    #[test]
    fn the_newest_change_wins_and_a_removal_is_kept() {
        let (_d, s) = store();
        let x = Extras::new(&s).with_person(Some(ME));
        assert!(x.put(C, "colour:1", json!("#111111"), 5));
        assert!(!x.put(C, "colour:1", json!("#222222"), 5));
        assert!(x.put(C, "colour:1", Value::Null, 6));
        let got = x.get(C, "colour:1").unwrap();
        assert!(got.is_gone());
        assert_eq!(got.changed, 6);
        assert_eq!(x.all(C).len(), 1);
    }

    #[test]
    fn before_joining_extras_stay_here_then_move_under_the_person() {
        let (_d, s) = store();
        let before = Extras::new(&s);
        assert!(before.put(C, "note:412345678:1000", json!("Call back"), 7));
        assert_eq!(s.list(C).unwrap()[0].id, "here.note:412345678:1000");
        assert!(
            s.pending(C).unwrap().is_empty(),
            "nothing leaves before joining"
        );
        let joined = Extras::new(&s).with_person(Some(ME));
        assert_eq!(
            joined.get(C, "note:412345678:1000").unwrap().value,
            "Call back"
        );
        assert_eq!(joined.rekey(C).unwrap(), 1);
        let ids: Vec<String> = s.list(C).unwrap().into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["per_aaaaaaaa.note:412345678:1000"]);
        assert_eq!(s.pending(C).unwrap().len(), 1);
    }

    #[test]
    fn odd_keys_are_hashed_into_the_id_and_read_back() {
        let (_d, s) = store();
        let x = Extras::new(&s).with_person(Some(ME));
        let key = format!("colour:{}", "Sam Smith ".repeat(20));
        assert!(x.put(C, &key, json!("#333333"), 1));
        let all = s.list(C).unwrap();
        let id = &all[0].id;
        assert!(id.starts_with("per_aaaaaaaa.h-") && id.len() <= 128, "{id}");
        assert_eq!(x.get(C, &key).unwrap().value, "#333333");
    }

    #[test]
    fn an_older_copy_from_the_server_never_wins_and_ours_goes_again() {
        let (_d, s) = store();
        let x = Extras::new(&s).with_person(Some(ME));
        let id = "per_aaaaaaaa.colour:1";
        assert!(x.put(C, "colour:1", json!("#newer0"), 20));
        // sent and kept by the server at rev 3
        let p = s.pending(C).unwrap();
        s.sent(C, id, 3, p[0].mark).unwrap();
        assert!(s.pending(C).unwrap().is_empty());
        // another phone's older change arrives afterwards (it sent before it pulled)
        s.apply(&from_server(id, "colour:1", json!("#older0"), 10, 4))
            .unwrap();
        assert_eq!(x.get(C, "colour:1").unwrap().value, "#newer0");
        let again = s.pending(C).unwrap();
        assert_eq!(again.len(), 1, "the newer one goes up again");
        assert_eq!(again[0].change.base, Some(4));
    }

    #[test]
    fn a_newer_copy_from_the_server_replaces_one_waiting_here() {
        let (_d, s) = store();
        let x = Extras::new(&s).with_person(Some(ME));
        let id = "per_aaaaaaaa.colour:1";
        assert!(x.put(C, "colour:1", json!("#older0"), 10));
        assert_eq!(s.pending(C).unwrap().len(), 1);
        s.apply(&from_server(id, "colour:1", json!("#newer0"), 20, 2))
            .unwrap();
        assert_eq!(x.get(C, "colour:1").unwrap().value, "#newer0");
        assert!(
            s.pending(C).unwrap().is_empty(),
            "the older one waiting here gave way"
        );
    }

    #[test]
    fn other_collections_keep_the_store_s_rule() {
        let (_d, s) = store();
        s.put("notes", "n1", json!({"changed": 50, "title": "mine"}), 0)
            .unwrap();
        let mut r = from_server("n1", "x", json!(1), 1, 2);
        r.c = "notes".into();
        r.data = json!({"changed": 1, "title": "theirs"});
        s.apply(&r).unwrap();
        // a change waiting here wins, whatever its fields say
        assert_eq!(s.get("notes", "n1").unwrap().unwrap().data["title"], "mine");
    }
}
