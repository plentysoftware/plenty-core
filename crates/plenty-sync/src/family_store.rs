//! A family store reached across apps on one phone (Plenty Core 0.34.3; Talk's TALK-05). Talk, Phone, Messages and
//! Contacts are four Android packages with four private folders: one of them (the home) keeps the store, and the
//! others read and write it through Core's family door, which answers only the apps the home names as members.
//!
//! - The home's [`crate::round::SyncApp::family_store`] gives a [`Shared`]: its store and its members (app ids).
//! - Core's door ([`crate::family::answer`]) answers `store_hello`, `store_get`, `store_put` and `store_all` from
//!   those members only, and only for family store collections (`…-extras`).
//! - Another app asks with a [`Remote`] (`plenty_shell::family::family_store(phone, package)` makes one, or `None`
//!   when that package holds no store).
//!
//! ```
//! use plenty_model::extras::{Extra, FamilyStore};
//! use plenty_sync::family_store::{answer, Remote, Shared};
//! struct One(std::sync::Mutex<Vec<Extra>>);
//! impl FamilyStore for One {
//!     fn get(&self, _c: &str, k: &str) -> Option<Extra> { self.0.lock().unwrap().iter().find(|e| e.key == k).cloned() }
//!     fn put(&self, _c: &str, k: &str, v: serde_json::Value, at: i64) -> bool {
//!         self.0.lock().unwrap().push(Extra { key: k.into(), value: v, changed: at }); true
//!     }
//!     fn all(&self, _c: &str) -> Vec<Extra> { self.0.lock().unwrap().clone() }
//! }
//! let home = One(std::sync::Mutex::new(Vec::new()));
//! let shared = Shared { store: &home, members: &["org.plentysoftware.talk", "org.plentysoftware.phone"] };
//! let phone = Remote::new(|m, b| answer(Some(&shared), m, b, "org.plentysoftware.phone.debug"));
//! assert!(phone.put("talk-extras", "colour:1", serde_json::json!("#1D4ED8"), 5));
//! assert_eq!(phone.get("talk-extras", "colour:1").unwrap().changed, 5);
//! let stranger = Remote::new(|m, b| answer(Some(&shared), m, b, "org.plentysoftware.notes"));
//! assert!(stranger.get("talk-extras", "colour:1").is_none());
//! ```

use plenty_model::extras::{is_extras, Extra, FamilyStore};
use serde_json::{json, Value as Json};

use crate::family::{app_id, Bundle, Value};

/// The most extras in one `store_all` answer (an Android Binder call carries about 1 MB).
pub const PAGE: usize = 200;

/// A home app's store, shared with the apps it names.
pub struct Shared<'a> {
    /// The store.
    pub store: &'a dyn FamilyStore,
    /// The app ids allowed to use it, the home's own included (`org.plentysoftware.talk`; a debug build's
    /// `.debug` is left off).
    pub members: &'a [&'a str],
}

fn text(b: &Bundle, k: &str) -> Option<String> {
    match b.get(k) {
        Some(Value::Text(s)) => Some(s.clone()),
        _ => None,
    }
}

fn long(b: &Bundle, k: &str) -> Option<i64> {
    match b.get(k) {
        Some(Value::Long(n)) => Some(*n),
        Some(Value::Int(n)) => Some(i64::from(*n)),
        _ => None,
    }
}

fn problem(p: &str) -> Bundle {
    let mut b = Bundle::new();
    b.insert("problem".into(), Value::Text(p.into()));
    b
}

fn ok() -> Bundle {
    let mut b = Bundle::new();
    b.insert("ok".into(), Value::Bool(true));
    b
}

fn extra_json(e: &Extra) -> Json {
    json!({"key": e.key, "value": e.value, "changed": e.changed})
}

fn extra_from(v: &Json) -> Option<Extra> {
    Some(Extra {
        key: v.get("key")?.as_str()?.to_string(),
        value: v.get("value").cloned().unwrap_or(Json::Null),
        changed: v.get("changed").and_then(Json::as_i64).unwrap_or(0),
    })
}

/// Whether `method` is one of the family store's (`store_…`).
pub fn is_store_method(method: &str) -> bool {
    matches!(
        method,
        "store_hello" | "store_get" | "store_put" | "store_all"
    )
}

/// The door's answer to a family store question from `caller` (a trusted package): `None` when it isn't one; a
/// `problem` when this app holds no store, the caller isn't a member, or the collection isn't a family store's.
pub fn answer(
    shared: Option<&Shared<'_>>,
    method: &str,
    extras: &Bundle,
    caller: &str,
) -> Option<Bundle> {
    if !is_store_method(method) {
        return None;
    }
    let Some(shared) = shared else {
        return Some(problem("no-store"));
    };
    if !shared.members.contains(&app_id(caller)) {
        return Some(problem("not-a-member"));
    }
    if method == "store_hello" {
        return Some(ok());
    }
    let coll = text(extras, "coll").unwrap_or_default();
    if !is_extras(&coll) {
        return Some(problem("not-a-family-store"));
    }
    let key = text(extras, "key").unwrap_or_default();
    Some(match method {
        "store_get" => {
            let mut b = ok();
            if let Some(e) = shared.store.get(&coll, &key) {
                b.insert("extra".into(), Value::Text(extra_json(&e).to_string()));
            }
            b
        }
        "store_put" => {
            let value = text(extras, "value")
                .and_then(|v| serde_json::from_str::<Json>(&v).ok())
                .unwrap_or(Json::Null);
            let changed = long(extras, "changed").unwrap_or(0);
            if key.is_empty() {
                return Some(problem("no-key"));
            }
            let mut b = ok();
            b.insert(
                "kept".into(),
                Value::Bool(shared.store.put(&coll, &key, value, changed)),
            );
            b
        }
        _ => {
            // store_all: a page at a time, by key, after `key` ("" for the first page)
            let mut all = shared.store.all(&coll);
            all.sort_by(|a, b| a.key.cmp(&b.key));
            let rest: Vec<&Extra> = all
                .iter()
                .filter(|e| key.is_empty() || e.key > key)
                .collect();
            let page: Vec<Json> = rest.iter().take(PAGE).map(|e| extra_json(e)).collect();
            let mut b = ok();
            b.insert("more".into(), Value::Bool(rest.len() > PAGE));
            b.insert("items".into(), Value::Text(Json::Array(page).to_string()));
            b
        }
    })
}

/// How a [`Remote`] asks the home: the method and its extras in, the answer out (`None`: no answer).
pub type Ask<'a> = Box<dyn Fn(&str, &Bundle) -> Option<Bundle> + Send + Sync + 'a>;

/// A family store kept by another app on this phone, reached through its door. Every call asks the home (off the
/// screen's thread); an app that can't be asked gives nothing and keeps nothing.
pub struct Remote<'a> {
    ask: Ask<'a>,
}

impl<'a> Remote<'a> {
    /// A store reached by `ask` (`plenty_shell::family::family_store` makes one through the door).
    pub fn new(ask: impl Fn(&str, &Bundle) -> Option<Bundle> + Send + Sync + 'a) -> Remote<'a> {
        Remote { ask: Box::new(ask) }
    }

    /// Whether the home holds a store and lets this app use it.
    pub fn is_there(&self) -> bool {
        (self.ask)("store_hello", &Bundle::new())
            .is_some_and(|b| b.get("ok") == Some(&Value::Bool(true)))
    }

    fn question(coll: &str, key: &str) -> Bundle {
        let mut b = Bundle::new();
        b.insert("coll".into(), Value::Text(coll.into()));
        b.insert("key".into(), Value::Text(key.into()));
        b
    }
}

impl FamilyStore for Remote<'_> {
    fn get(&self, collection: &str, key: &str) -> Option<Extra> {
        let b = (self.ask)("store_get", &Remote::question(collection, key))?;
        let t = text(&b, "extra")?;
        extra_from(&serde_json::from_str(&t).ok()?)
    }

    fn put(&self, collection: &str, key: &str, value: Json, changed: i64) -> bool {
        let mut q = Remote::question(collection, key);
        q.insert("value".into(), Value::Text(value.to_string()));
        q.insert("changed".into(), Value::Long(changed));
        (self.ask)("store_put", &q).is_some_and(|b| b.get("kept") == Some(&Value::Bool(true)))
    }

    fn all(&self, collection: &str) -> Vec<Extra> {
        let mut out: Vec<Extra> = Vec::new();
        let mut after = String::new();
        // at most 500 pages (100,000 extras): a home that keeps answering "more" can't keep the asker forever
        for _ in 0..500 {
            let Some(b) = (self.ask)("store_all", &Remote::question(collection, &after)) else {
                break;
            };
            let items: Vec<Extra> = text(&b, "items")
                .and_then(|t| serde_json::from_str::<Json>(&t).ok())
                .and_then(|j| {
                    j.as_array()
                        .map(|a| a.iter().filter_map(extra_from).collect())
                })
                .unwrap_or_default();
            let Some(last) = items.last().map(|e| e.key.clone()) else {
                break;
            };
            out.extend(items);
            if b.get("more") != Some(&Value::Bool(true)) {
                break;
            }
            after = last;
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Mem(Mutex<Vec<Extra>>);

    impl FamilyStore for Mem {
        fn get(&self, _c: &str, key: &str) -> Option<Extra> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .find(|e| e.key == key)
                .cloned()
        }
        fn put(&self, _c: &str, key: &str, value: Json, changed: i64) -> bool {
            let mut v = self.0.lock().unwrap();
            if v.iter().any(|e| e.key == key && e.changed >= changed) {
                return false;
            }
            v.retain(|e| e.key != key);
            v.push(Extra {
                key: key.into(),
                value,
                changed,
            });
            true
        }
        fn all(&self, _c: &str) -> Vec<Extra> {
            self.0.lock().unwrap().clone()
        }
    }

    const MEMBERS: &[&str] = &["org.plentysoftware.talk", "org.plentysoftware.messages"];

    #[test]
    fn members_reach_the_store_page_by_page() {
        let home = Mem(Mutex::new(Vec::new()));
        for i in 0..450 {
            home.put("talk-extras", &format!("note:{i:04}"), json!(i), 1);
        }
        let shared = Shared {
            store: &home,
            members: MEMBERS,
        };
        let r = Remote::new(move |m, b| answer(Some(&shared), m, b, "org.plentysoftware.messages"));
        assert!(r.is_there());
        assert_eq!(r.all("talk-extras").len(), 450);
        assert!(!r.put("talk-extras", "note:0001", json!("older"), 0));
        assert!(r.put("talk-extras", "note:0001", Json::Null, 9));
        assert!(r.get("talk-extras", "note:0001").unwrap().is_gone());
    }

    #[test]
    fn strangers_other_collections_and_storeless_apps_are_refused() {
        let home = Mem(Mutex::new(Vec::new()));
        let shared = Shared {
            store: &home,
            members: MEMBERS,
        };
        let q = Remote::question("talk-extras", "k");
        let notes = answer(Some(&shared), "store_get", &q, "org.plentysoftware.notes").unwrap();
        assert_eq!(text(&notes, "problem").as_deref(), Some("not-a-member"));
        let contacts = Remote::question("contacts", "k");
        let other = answer(
            Some(&shared),
            "store_get",
            &contacts,
            "org.plentysoftware.talk",
        )
        .unwrap();
        assert_eq!(
            text(&other, "problem").as_deref(),
            Some("not-a-family-store")
        );
        let none = answer(
            None,
            "store_hello",
            &Bundle::new(),
            "org.plentysoftware.talk",
        )
        .unwrap();
        assert_eq!(text(&none, "problem").as_deref(), Some("no-store"));
        assert!(answer(
            Some(&shared),
            "status",
            &Bundle::new(),
            "org.plentysoftware.talk"
        )
        .is_none());
    }
}
