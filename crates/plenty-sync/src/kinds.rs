//! The data-kind contract (Plenty Core 0.34.0, plan 1.1): each collection an app syncs declares one [`Kind`], and the
//! kind decides how it comes back after a reinstall or on a new phone, when it may be sent, and how conflicts end.
//!
//! | Kind | Restore | Push | Conflicts |
//! |---|---|---|---|
//! | [`Kind::Things`] | moved from removed installs onto this one | waiting changes, after the restore | last change wins per thing |
//! | [`Kind::Single`] | a plain pull | never before this install's first finished pull | the app's `merge`, else the server's copy on the first pull, then last change wins |
//! | [`Kind::Merged`] | a plain pull, merged by item id | never before the first pull; the merged set | union by item id, deletes as tombstones |
//! | [`Kind::Local`] | — | never | — |
//!
//! ```
//! use plenty_sync::kinds::{merge_sets, Collection, Kind};
//! use serde_json::json;
//! let notes = Collection::things("notes");
//! assert!(notes.kind.pushes_before_first_pull());
//! assert!(!Collection::single("settings").kind.pushes_before_first_pull());
//! // two lists of places merge by id; a delete survives as a tombstone
//! let mine = json!({"items": [{"id": "a"}, {"id": "b", "deleted": true}]});
//! let theirs = json!({"items": [{"id": "b"}, {"id": "c"}]});
//! let both = merge_sets(&mine, &theirs, "id");
//! let ids: Vec<&str> = both["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
//! assert_eq!(ids, ["b", "c", "a"]);
//! assert_eq!(both["items"][0]["deleted"], true);
//! ```

use serde_json::{Map, Value};

/// A merge of this phone's copy (`mine`) and the server's (`theirs`), for a [`Kind::Single`] record.
pub type Merge = fn(&Value, &Value) -> Value;

/// How a collection syncs. (Not comparable: a merge is a function, and Rust can't promise two functions compare
/// equal; ask with [`Kind::pushes_before_first_pull`], [`Kind::syncs`], [`Kind::restores`] or `matches!`.)
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// One record per thing; ids carry the install's prefix (notes, events, alarms, places from 0.23.0).
    Things,
    /// One record for the person (a settings copy, a watch list).
    Single {
        /// The app's merge of its copy and the server's on the first pull; `None`: the server's copy wins then.
        merge: Option<Merge>,
    },
    /// A set kept as one record by older versions (0.22.0 Weather's places, Recipes' meal plan): merged by item id,
    /// never replaced whole. A bridge while an app moves the data to [`Kind::Things`].
    Merged {
        /// The field that names an item inside the set.
        item_id: &'static str,
    },
    /// Stays on this phone: never sent, never fetched.
    Local,
}

impl Kind {
    /// Whether its waiting changes may go up before this install's first pull has finished.
    pub fn pushes_before_first_pull(self) -> bool {
        matches!(self, Kind::Things)
    }

    /// Whether it goes to the server at all.
    pub fn syncs(self) -> bool {
        !matches!(self, Kind::Local)
    }

    /// Whether it comes back through `Client::restore` (moved from removed installs).
    pub fn restores(self) -> bool {
        matches!(self, Kind::Things)
    }
}

/// One collection an app syncs, with its kind.
#[derive(Debug, Clone, Copy)]
pub struct Collection {
    /// Its name on the server (`notes`).
    pub name: &'static str,
    /// How it syncs.
    pub kind: Kind,
    /// The collections its records point into (an event's `calendars`): restored first.
    pub parents: &'static [&'static str],
}

impl Collection {
    /// A [`Kind::Things`] collection.
    pub const fn things(name: &'static str) -> Collection {
        Collection {
            name,
            kind: Kind::Things,
            parents: &[],
        }
    }

    /// A [`Kind::Single`] collection, the server's copy winning on the first pull.
    pub const fn single(name: &'static str) -> Collection {
        Collection {
            name,
            kind: Kind::Single { merge: None },
            parents: &[],
        }
    }

    /// A [`Kind::Merged`] collection whose items are named by `item_id`.
    pub const fn merged(name: &'static str, item_id: &'static str) -> Collection {
        Collection {
            name,
            kind: Kind::Merged { item_id },
            parents: &[],
        }
    }

    /// A [`Kind::Local`] collection.
    pub const fn local(name: &'static str) -> Collection {
        Collection {
            name,
            kind: Kind::Local,
            parents: &[],
        }
    }

    /// The same, with the collections its records point into.
    pub const fn with_parents(mut self, parents: &'static [&'static str]) -> Collection {
        self.parents = parents;
        self
    }
}

/// The names of `all` that sync, parents before what points into them (the order restore and the first pull use).
pub fn in_order(all: &[Collection]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    fn add(c: &Collection, all: &[Collection], out: &mut Vec<String>, depth: usize) {
        if !c.kind.syncs() || out.iter().any(|n| n == c.name) || depth > all.len() {
            return;
        }
        for p in c.parents {
            if let Some(parent) = all.iter().find(|x| x.name == *p) {
                add(parent, all, out, depth + 1);
            }
        }
        if !out.iter().any(|n| n == c.name) {
            out.push(c.name.to_string());
        }
    }
    for c in all {
        add(c, all, &mut out, 0);
    }
    out
}

/// The list inside a set record: the first array among its fields (`items`, `places`…), with its field's name.
fn the_list(v: &Value) -> Option<(&str, &Vec<Value>)> {
    v.as_object()?
        .iter()
        .find_map(|(k, x)| x.as_array().map(|a| (k.as_str(), a)))
}

/// Two copies of a set merged by item id ([`Kind::Merged`]): every item from both, the server's first in its order,
/// then this phone's new ones. An item in both takes this phone's copy (its change is the newer one here); a
/// tombstone (`"deleted": true`) on either side wins, so a delete is never undone by the other copy. The set's other
/// fields are the server's, with this phone's where the server has none. A record that isn't a set is left as the
/// server's.
pub fn merge_sets(mine: &Value, theirs: &Value, item_id: &str) -> Value {
    let (Some((field, their_items)), Some((_, my_items))) = (the_list(theirs), the_list(mine))
    else {
        return if theirs.is_null() {
            mine.clone()
        } else {
            theirs.clone()
        };
    };
    let id_of = |v: &Value| v.get(item_id).map(|i| i.to_string());
    let gone = |v: &Value| v.get("deleted").and_then(Value::as_bool) == Some(true);
    let mut items: Vec<Value> = Vec::new();
    for t in their_items {
        let mine_too = id_of(t).and_then(|id| {
            my_items
                .iter()
                .find(|m| id_of(m).as_deref() == Some(id.as_str()))
        });
        let pick = match mine_too {
            Some(m) if gone(t) && !gone(m) => t.clone(),
            Some(m) => m.clone(),
            None => t.clone(),
        };
        items.push(pick);
    }
    for m in my_items {
        let id = id_of(m);
        let known = id.is_some() && their_items.iter().any(|t| id_of(t) == id);
        if !known {
            items.push(m.clone());
        }
    }
    let mut out: Map<String, Value> = theirs.as_object().cloned().unwrap_or_default();
    if let Some(mine) = mine.as_object() {
        for (k, v) in mine {
            out.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    out.insert(field.to_string(), Value::Array(items));
    Value::Object(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parents_come_first() {
        let all = [
            Collection::things("events").with_parents(&["calendars"]),
            Collection::local("sounds"),
            Collection::things("calendars"),
            Collection::single("settings"),
        ];
        assert_eq!(in_order(&all), ["calendars", "events", "settings"]);
    }

    #[test]
    fn which_kinds_wait_for_the_first_pull() {
        assert!(Kind::Things.pushes_before_first_pull());
        assert!(!Kind::Single { merge: None }.pushes_before_first_pull());
        assert!(!Kind::Merged { item_id: "id" }.pushes_before_first_pull());
        assert!(!Kind::Local.syncs());
        assert!(Kind::Things.restores() && !Kind::Merged { item_id: "id" }.restores());
    }

    #[test]
    fn a_one_place_list_never_replaces_the_saved_list() {
        // Weather's case (SYNC-02): a new phone adds Darwin before its first pull; the server has three places
        let server = json!({"places": [{"id": "syd"}, {"id": "mel"}, {"id": "bne"}], "v": 1});
        let phone = json!({"places": [{"id": "drw"}]});
        let both = merge_sets(&phone, &server, "id");
        assert_eq!(both["places"].as_array().unwrap().len(), 4);
        assert_eq!(both["v"], 1);
        // a deletion on the server stays deleted, whatever this phone has
        let server = json!({"places": [{"id": "syd", "deleted": true}]});
        let phone = json!({"places": [{"id": "syd", "name": "Sydney"}]});
        assert_eq!(
            merge_sets(&phone, &server, "id")["places"][0]["deleted"],
            true
        );
        // not a set: the server's copy
        assert_eq!(
            merge_sets(&json!({"a": 1}), &json!({"b": 2}), "id"),
            json!({"b": 2})
        );
        assert_eq!(
            merge_sets(&json!({"a": 1}), &Value::Null, "id"),
            json!({"a": 1})
        );
    }
}
