//! What an app has synced with your other phones or a folder (the Kotlin `SyncLedger`, sync-engine.md): one entry
//! per record, with its sync id (the same on every phone), its id on this phone, a hash of what it holds, when it last
//! changed, and whether it was deleted. Saved as the same JSON as the Kotlin ledger.
//!
//! The rules: a record's sync id is made once, by the phone it was first seen on (`<that phone's id>.<its own id>`),
//! or is the id other phones already know it by. What a record holds is compared by hash, so taking what came from
//! another phone is never a change of this phone's own. Clashes: the last change wins (on the same millisecond, the
//! larger hash). A delete is a change like any other. A big delete waits an hour.

use std::collections::{BTreeMap, HashMap};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

/// References to other records, by the server's names for them.
pub const REFS: &[&str] = &[
    "calendar", "listId", "folder", "group", "recipe", "homeId", "parentId",
];
/// A delete this big waits for a second look: more than half of what's here, and more than this many.
pub const SMALL_DELETE: usize = 20;
/// How long a held big delete waits.
pub const CONFIRM_MS: i64 = 60 * 60 * 1000;

/// One record in the ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its collection.
    pub collection: String,
    /// Its sync id.
    pub id: String,
    /// Its id on this phone, when it's here.
    pub local: Option<String>,
    /// base64url SHA-256 of its data in sync form, or "" for a delete.
    pub hash: String,
    /// When it last changed (ms).
    pub changed: i64,
    /// Whether it's deleted.
    pub deleted: bool,
    /// The ledger's count when it last changed here.
    pub seq: i64,
    /// Where its state came from: "" for this phone, else the other phone's (or folder file's) id.
    pub origin: String,
}

/// A record on its way between phones; `data` in sync form, `None` for a delete.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Its collection.
    pub collection: String,
    /// Its sync id.
    pub id: String,
    /// When it changed.
    pub changed: i64,
    /// Whether it's a delete.
    pub deleted: bool,
    /// Its data.
    pub data: Option<Map<String, Value>>,
}

impl Item {
    /// Its hash ("" for a delete).
    pub fn hash(&self) -> String {
        match (&self.data, self.deleted) {
            (Some(d), false) => hash_of(d),
            _ => String::new(),
        }
    }

    /// As it goes between phones: `{c, id, ch, d?, data?}`.
    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("c".into(), json!(self.collection));
        o.insert("id".into(), json!(self.id));
        o.insert("ch".into(), json!(self.changed));
        if self.deleted {
            o.insert("d".into(), json!(true));
        }
        if let Some(d) = &self.data {
            o.insert("data".into(), Value::Object(d.clone()));
        }
        Value::Object(o)
    }

    /// An item from another phone or a folder file, checked; `None` if it isn't one.
    pub fn from_json(v: &Value) -> Option<Item> {
        let c = v
            .get("c")?
            .as_str()
            .filter(|s| !s.is_empty() && s.encode_utf16().count() <= 64)?;
        let id = v
            .get("id")?
            .as_str()
            .filter(|s| !s.is_empty() && s.encode_utf16().count() <= 200)?;
        let ch = v.get("ch").and_then(|x| {
            x.as_i64()
                .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        })?;
        let d = v.get("d").and_then(Value::as_bool) == Some(true);
        let data = v.get("data").and_then(Value::as_object).cloned();
        if !d && data.is_none() {
            return None;
        }
        Some(Item {
            collection: c.to_string(),
            id: id.to_string(),
            changed: ch,
            deleted: d,
            data: if d { None } else { data },
        })
    }
}

/// A record's data in sync form, by collection and sync id.
pub type Current<'a> = dyn Fn(&str, &str) -> Option<Map<String, Value>> + 'a;
/// Turns an app's data into sync form.
pub type ToSync<'a> = dyn Fn(&Ledger, &Map<String, Value>) -> Map<String, Value> + 'a;

/// What taking an incoming item means for the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Make it here.
    Create,
    /// Change it here.
    Update,
    /// Delete it here.
    Delete,
    /// Note the delete (it isn't here).
    Tombstone,
    /// Already the same.
    Same,
    /// What's here is newer.
    Keep,
}

/// One record as the app reads it.
#[derive(Debug, Clone)]
pub struct Local {
    /// Its data (the app's own form).
    pub data: Map<String, Value>,
    /// When it changed, if the app knows.
    pub changed: Option<i64>,
    /// The id other phones already know it by (its Plenty Connect record id), if any.
    pub shared_id: Option<String>,
}

/// The JSON a hash is made from: keys in order, no spaces.
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            let parts: Vec<String> = keys
                .into_iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        Value::String(k.clone()),
                        canonical(m.get(k).unwrap_or(&Value::Null))
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(canonical).collect::<Vec<_>>().join(",")
        ),
        other => other.to_string(),
    }
}

/// The same data always gives the same hash, whatever order its keys are in.
pub fn hash_of(data: &Map<String, Value>) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(
        canonical(&Value::Object(data.clone())).as_bytes(),
    ))
}

/// The data with its references renamed by `rename` (a reference it doesn't know is left as it is).
pub fn rename_refs(
    data: &Map<String, Value>,
    refs: &[&str],
    rename: &dyn Fn(&str) -> Option<String>,
) -> Map<String, Value> {
    if !refs.iter().any(|r| data.contains_key(*r)) {
        return data.clone();
    }
    data.iter()
        .map(|(k, v)| {
            let to = v
                .as_str()
                .filter(|_| refs.contains(&k.as_str()))
                .and_then(rename);
            (
                k.clone(),
                to.map(Value::String).unwrap_or_else(|| v.clone()),
            )
        })
        .collect()
}

/// Whether deletes go now or wait (the Kotlin `ConnectPush.deletes`).
pub fn deletes_go(known: usize, deleting: usize, held_since: Option<i64>, now: i64) -> bool {
    if deleting == 0 {
        return true;
    }
    let big = deleting > SMALL_DELETE && deleting * 2 > known;
    !big || held_since.is_some_and(|h| now - h >= CONFIRM_MS)
}

/// The clash rule.
pub fn decide(local: Option<&Entry>, item: &Item) -> Decision {
    let Some(local) = local else {
        return if item.deleted {
            Decision::Tombstone
        } else {
            Decision::Create
        };
    };
    let hash = item.hash();
    if item.deleted == local.deleted && hash == local.hash {
        return Decision::Same;
    }
    let newer =
        item.changed > local.changed || (item.changed == local.changed && hash > local.hash);
    if !newer {
        return Decision::Keep;
    }
    if item.deleted {
        if local.local.is_some() && !local.deleted {
            Decision::Delete
        } else {
            Decision::Tombstone
        }
    } else if local.local.is_none() || local.deleted {
        Decision::Create
    } else {
        Decision::Update
    }
}

/// The ledger.
#[derive(Debug, Clone, Default)]
pub struct Ledger {
    /// This phone's id for this app.
    pub me: String,
    /// The count.
    pub seq: i64,
    entries: Vec<Entry>,
    index: HashMap<(String, String), usize>,
    by_local: HashMap<(String, String), usize>,
    /// Collection to when a big delete was first seen there.
    pub held: BTreeMap<String, i64>,
    /// Other phone (or folder file) id to the count it has everything up to.
    pub sent_to: BTreeMap<String, i64>,
}

impl Ledger {
    /// A new ledger for this phone's id.
    pub fn new(me: &str) -> Ledger {
        Ledger {
            me: me.to_string(),
            ..Ledger::default()
        }
    }

    /// An entry by sync id.
    pub fn entry(&self, collection: &str, id: &str) -> Option<&Entry> {
        self.index
            .get(&(collection.to_string(), id.to_string()))
            .and_then(|&i| self.entries.get(i))
    }

    /// An entry by this phone's id.
    pub fn by_local(&self, collection: &str, local: &str) -> Option<&Entry> {
        self.by_local
            .get(&(collection.to_string(), local.to_string()))
            .and_then(|&i| self.entries.get(i))
    }

    /// Every entry, in order.
    pub fn all(&self) -> &[Entry] {
        &self.entries
    }

    fn push(&mut self, e: Entry) -> usize {
        let key = (e.collection.clone(), e.id.clone());
        if let Some(&i) = self.index.get(&key) {
            self.set_local(i, e.local.clone());
            if let Some(slot) = self.entries.get_mut(i) {
                *slot = e;
            }
            return i;
        }
        let i = self.entries.len();
        let local = e.local.clone();
        self.entries.push(e);
        self.index.insert(key, i);
        if let Some(entry) = self.entries.get_mut(i) {
            entry.local = None;
        }
        self.set_local(i, local);
        i
    }

    fn set_local(&mut self, i: usize, local: Option<String>) {
        let Some(e) = self.entries.get(i) else { return };
        let c = e.collection.clone();
        if let Some(old) = e.local.clone() {
            if self.by_local.get(&(c.clone(), old.clone())) == Some(&i) {
                self.by_local.remove(&(c.clone(), old));
            }
        }
        if let Some(l) = &local {
            // another entry that had this local id loses it
            if let Some(&j) = self.by_local.get(&(c.clone(), l.clone())) {
                if j != i {
                    if let Some(o) = self.entries.get_mut(j) {
                        o.local = None;
                    }
                }
            }
            self.by_local.insert((c, l.clone()), i);
        }
        if let Some(e) = self.entries.get_mut(i) {
            e.local = local;
        }
    }

    fn bump(&mut self, i: usize, origin: &str) {
        self.seq += 1;
        let s = self.seq;
        if let Some(e) = self.entries.get_mut(i) {
            e.seq = s;
            e.origin = origin.to_string();
        }
    }

    fn new_id(&self, collection: &str, local: &str) -> String {
        let short = String::from_utf16_lossy(&local.encode_utf16().take(110).collect::<Vec<u16>>());
        let base = format!("{}.{short}", self.me);
        if self.entry(collection, &base).is_none() {
            return base;
        }
        let mut n = 2;
        while self.entry(collection, &format!("{base}~{n}")).is_some() {
            n += 1;
        }
        format!("{base}~{n}")
    }

    /// Brings the ledger up to date with what's on the phone now for `collection` (records by this phone's id).
    /// Returns the records' current data in sync form by sync id. `to_sync` turns app data into sync form.
    pub fn scan(
        &mut self,
        collection: &str,
        records: &[(String, Local)],
        now: i64,
        still_there: &[String],
        to_sync: &ToSync,
    ) -> BTreeMap<String, Map<String, Value>> {
        let mut out = BTreeMap::new();
        for (local, r) in records {
            let data = to_sync(self, &r.data);
            let hash = hash_of(&data);
            let i = match self
                .by_local
                .get(&(collection.to_string(), local.clone()))
                .copied()
            {
                Some(i) => i,
                None => {
                    let shared = r.shared_id.clone().filter(|s| !s.is_empty());
                    let known = shared.as_ref().and_then(|s| {
                        self.index
                            .get(&(collection.to_string(), s.clone()))
                            .copied()
                    });
                    match known {
                        Some(k) if self.entries.get(k).is_some_and(|e| e.local.is_none()) => {
                            self.set_local(k, Some(local.clone()));
                            k
                        }
                        _ => {
                            let id = shared
                                .filter(|s| self.entry(collection, s).is_none())
                                .unwrap_or_else(|| self.new_id(collection, local));
                            let fresh = Entry {
                                collection: collection.into(),
                                id: id.clone(),
                                local: Some(local.clone()),
                                hash,
                                changed: r.changed.unwrap_or(now),
                                deleted: false,
                                seq: 0,
                                origin: String::new(),
                            };
                            let i = self.push(fresh);
                            self.bump(i, "");
                            out.insert(id, data);
                            continue;
                        }
                    }
                }
            };
            let Some(e) = self.entries.get_mut(i) else {
                continue;
            };
            let id = e.id.clone();
            if e.hash != hash || e.deleted {
                // a change made here: later than what it replaced, so it wins over it everywhere
                e.changed = r.changed.unwrap_or(now).max(e.changed + 1);
                e.hash = hash;
                e.deleted = false;
                self.bump(i, "");
            }
            out.insert(id, data);
        }
        // gone from the phone: deleted here (a big delete waits)
        let here: std::collections::HashSet<&str> = records
            .iter()
            .map(|(l, _)| l.as_str())
            .chain(still_there.iter().map(String::as_str))
            .collect();
        let gone: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.collection == collection
                    && !e.deleted
                    && e.local.as_deref().is_some_and(|l| !here.contains(l))
            })
            .map(|(i, _)| i)
            .collect();
        let known = self
            .entries
            .iter()
            .filter(|e| e.collection == collection && !e.deleted && e.local.is_some())
            .count();
        if deletes_go(known, gone.len(), self.held.get(collection).copied(), now) {
            self.held.remove(collection);
            for i in gone {
                self.set_local(i, None);
                if let Some(e) = self.entries.get_mut(i) {
                    e.deleted = true;
                    e.hash = String::new();
                    e.changed = now.max(e.changed + 1);
                }
                self.bump(i, "");
            }
        } else {
            self.held.entry(collection.to_string()).or_insert(now);
        }
        out
    }

    /// What `item` means here (changes nothing: see [Ledger::record]).
    pub fn decide(&self, item: &Item) -> Decision {
        decide(self.entry(&item.collection, &item.id), item)
    }

    /// Notes that `item` was taken: the entry now says what the item says. `local` is its id here.
    pub fn record(&mut self, item: &Item, local: Option<String>, origin: &str) {
        let hash = item.hash();
        let local = if item.deleted { None } else { local };
        match self
            .index
            .get(&(item.collection.clone(), item.id.clone()))
            .copied()
        {
            None => {
                let i = self.push(Entry {
                    collection: item.collection.clone(),
                    id: item.id.clone(),
                    local: None,
                    hash,
                    changed: item.changed,
                    deleted: item.deleted,
                    seq: 0,
                    origin: origin.into(),
                });
                self.set_local(i, local);
                self.bump(i, origin);
            }
            Some(i) => {
                if let Some(e) = self.entries.get_mut(i) {
                    e.hash = hash;
                    e.changed = item.changed;
                    e.deleted = item.deleted;
                }
                self.set_local(i, local);
                self.bump(i, origin);
            }
        }
    }

    /// The same data, a later time: keep the later time so every phone agrees.
    pub fn touch(&mut self, item: &Item) {
        if let Some(&i) = self.index.get(&(item.collection.clone(), item.id.clone())) {
            if let Some(e) = self.entries.get_mut(i) {
                if item.changed > e.changed {
                    e.changed = item.changed;
                }
            }
        }
    }

    fn item_of(e: &Entry, current: &Current) -> Option<Item> {
        if e.deleted {
            Some(Item {
                collection: e.collection.clone(),
                id: e.id.clone(),
                changed: e.changed,
                deleted: true,
                data: None,
            })
        } else {
            current(&e.collection, &e.id).map(|d| Item {
                collection: e.collection.clone(),
                id: e.id.clone(),
                changed: e.changed,
                deleted: false,
                data: Some(d),
            })
        }
    }

    /// What changed since `peer` last had everything, other than what came from it, and the count to remember.
    pub fn outgoing(
        &self,
        peer: &str,
        collections: &[String],
        current: &Current,
    ) -> (Vec<Item>, i64) {
        let since = self.sent_to.get(peer).copied().unwrap_or(0);
        let items = self
            .entries
            .iter()
            .filter(|e| e.seq > since && e.origin != peer && collections.contains(&e.collection))
            .filter_map(|e| Self::item_of(e, current))
            .collect();
        (items, self.seq)
    }

    /// Everything here (for this phone's folder file).
    pub fn snapshot(&self, collections: &[String], current: &Current) -> Vec<Item> {
        self.entries
            .iter()
            .filter(|e| collections.contains(&e.collection))
            .filter_map(|e| Self::item_of(e, current))
            .collect()
    }

    /// Forgets deletes older than `before`.
    pub fn prune(&mut self, before: i64) {
        let keep: Vec<Entry> = self
            .entries
            .drain(..)
            .filter(|e| !(e.deleted && e.changed < before))
            .collect();
        self.index.clear();
        self.by_local.clear();
        for e in keep {
            self.push(e);
        }
    }

    /// Forgets a phone or folder file: next time it gets everything.
    pub fn forget(&mut self, peer: &str) {
        self.sent_to.remove(peer);
    }

    /// As the Kotlin ledger saves it.
    pub fn to_json(&self) -> Value {
        let e: Vec<Value> = self
            .entries
            .iter()
            .map(|e| {
                let mut o = Map::new();
                o.insert("c".into(), json!(e.collection));
                o.insert("i".into(), json!(e.id));
                if let Some(l) = &e.local {
                    o.insert("l".into(), json!(l));
                }
                o.insert("h".into(), json!(e.hash));
                o.insert("t".into(), json!(e.changed));
                if e.deleted {
                    o.insert("d".into(), json!(true));
                }
                o.insert("s".into(), json!(e.seq));
                if !e.origin.is_empty() {
                    o.insert("o".into(), json!(e.origin));
                }
                Value::Object(o)
            })
            .collect();
        json!({ "v": 1, "me": self.me, "seq": self.seq, "held": self.held, "sent": self.sent_to, "e": e })
    }

    /// From what [Ledger::to_json] (or the Kotlin ledger) saved; `None` if it isn't one.
    pub fn from_json(o: &Value) -> Option<Ledger> {
        let mut l = Ledger::new(o.get("me")?.as_str()?);
        l.seq = o.get("seq").and_then(Value::as_i64).unwrap_or(0);
        let nums = |k: &str| -> BTreeMap<String, i64> {
            o.get(k)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_i64()?)))
                        .collect()
                })
                .unwrap_or_default()
        };
        l.held = nums("held");
        l.sent_to = nums("sent");
        for e in o.get("e").and_then(Value::as_array).into_iter().flatten() {
            let s = |k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
            let (Some(c), Some(i)) = (s("c"), s("i")) else {
                continue;
            };
            l.push(Entry {
                collection: c,
                id: i,
                local: s("l"),
                hash: s("h").unwrap_or_default(),
                changed: e.get("t").and_then(Value::as_i64).unwrap_or(0),
                deleted: e.get("d").and_then(Value::as_bool) == Some(true),
                seq: e.get("s").and_then(Value::as_i64).unwrap_or(0),
                origin: s("o").unwrap_or_default(),
            });
        }
        Some(l)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }
    fn local(v: Value) -> Local {
        Local {
            data: obj(v),
            changed: None,
            shared_id: None,
        }
    }
    fn same(_: &Ledger, d: &Map<String, Value>) -> Map<String, Value> {
        d.clone()
    }

    #[test]
    fn hashes_ignore_key_order() {
        assert_eq!(
            hash_of(&obj(json!({ "a": 1, "b": [1, { "y": 2, "x": "é" }] }))),
            hash_of(&obj(json!({ "b": [1, { "x": "é", "y": 2 }], "a": 1 })))
        );
        assert_eq!(
            canonical(&json!({ "b": 1, "a": "x\n" })),
            r#"{"a":"x\n","b":1}"#
        );
    }

    #[test]
    fn scan_new_changed_and_deleted() {
        let mut l = Ledger::new("phoneA01");
        let out = l.scan(
            "notes",
            &[("1".into(), local(json!({ "t": "a" })))],
            100,
            &[],
            &same,
        );
        assert!(out.contains_key("phoneA01.1"));
        let e = l.entry("notes", "phoneA01.1").unwrap().clone();
        assert_eq!((e.changed, e.seq, e.local.as_deref()), (100, 1, Some("1")));
        // the same again: nothing changes
        l.scan(
            "notes",
            &[("1".into(), local(json!({ "t": "a" })))],
            200,
            &[],
            &same,
        );
        assert_eq!(l.seq, 1);
        // changed: later than before
        l.scan(
            "notes",
            &[("1".into(), local(json!({ "t": "b" })))],
            50,
            &[],
            &same,
        );
        assert_eq!(l.entry("notes", "phoneA01.1").unwrap().changed, 101);
        // gone
        l.scan("notes", &[], 300, &[], &same);
        let e = l.entry("notes", "phoneA01.1").unwrap();
        assert!(e.deleted && e.local.is_none() && e.hash.is_empty());
        let back = Ledger::from_json(&l.to_json()).unwrap();
        assert_eq!(back.to_json(), l.to_json());
    }

    #[test]
    fn a_big_delete_waits_an_hour() {
        let mut l = Ledger::new("me000001");
        let many: Vec<(String, Local)> = (0..30)
            .map(|i| (i.to_string(), local(json!({ "i": i }))))
            .collect();
        l.scan("c", &many, 0, &[], &same);
        l.scan("c", &[], 10, &[], &same);
        assert!(l.all().iter().all(|e| !e.deleted), "held");
        l.scan("c", &[], 10 + CONFIRM_MS, &[], &same);
        assert!(l.all().iter().all(|e| e.deleted));
    }

    #[test]
    fn the_clash_rule() {
        let mut l = Ledger::new("me000001");
        l.scan(
            "c",
            &[("1".into(), local(json!({ "v": 1 })))],
            100,
            &[],
            &same,
        );
        let id = "me000001.1".to_string();
        let item = |ch: i64, v: i64| Item {
            collection: "c".into(),
            id: id.clone(),
            changed: ch,
            deleted: false,
            data: Some(obj(json!({ "v": v }))),
        };
        assert_eq!(l.decide(&item(100, 1)), Decision::Same);
        assert_eq!(l.decide(&item(99, 2)), Decision::Keep);
        assert_eq!(l.decide(&item(101, 2)), Decision::Update);
        let del = Item {
            collection: "c".into(),
            id: id.clone(),
            changed: 200,
            deleted: true,
            data: None,
        };
        assert_eq!(l.decide(&del), Decision::Delete);
        l.record(&del, None, "p:x");
        assert_eq!(
            l.decide(&item(300, 3)),
            Decision::Create,
            "a newer edit brings it back"
        );
        assert_eq!(decide(None, &del), Decision::Tombstone);
        // what came from a phone isn't sent back to it
        let (out, _) = l.outgoing("p:x", &["c".into()], &|_, _| None);
        assert!(out.is_empty());
        let (out, _) = l.outgoing("p:y", &["c".into()], &|_, _| None);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn items_are_checked() {
        assert!(
            Item::from_json(&json!({ "c": "notes", "id": "x", "ch": 1 })).is_none(),
            "no data and not a delete"
        );
        assert!(Item::from_json(&json!({ "c": "", "id": "x", "ch": 1, "d": true })).is_none());
        let i = Item::from_json(
            &json!({ "c": "notes", "id": "x", "ch": 5, "d": true, "data": { "a": 1 } }),
        )
        .unwrap();
        assert!(i.data.is_none());
        assert_eq!(Item::from_json(&i.to_json()).unwrap(), i);
    }
}
