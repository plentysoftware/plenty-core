//! The family store (Plenty Core 0.34.3; Talk's TALK-05): an app's own extras (Talk's colours and call notes), kept
//! by collection and key, each a JSON value with the time it was last changed. The newest change wins, on one phone
//! and between a person's devices. A value of `null` remembers that it was taken away, so the removal travels too.
//!
//! The app that holds the store implements [`FamilyStore`] with `plenty_store::extras::Extras`; the other apps of
//! its family on the phone reach it through Core's family door (`plenty_sync::family_store::Remote`).
//!
//! ```
//! use plenty_model::extras::{newer, Extra};
//! let here = Extra { key: "colour:0412345678".into(), value: serde_json::json!("#1D4ED8"), changed: 10 };
//! assert!(newer(Some(&here), 11));
//! assert!(!newer(Some(&here), 10));
//! assert!(newer(None, 0));
//! ```

use serde_json::Value;

/// The end of every family store collection's name (Talk's `talk-extras`).
pub const SUFFIX: &str = "-extras";

/// Whether `collection` is a family store's (`talk-extras`).
///
/// ```
/// assert!(plenty_model::extras::is_extras("talk-extras"));
/// assert!(!plenty_model::extras::is_extras("-extras"));
/// assert!(!plenty_model::extras::is_extras("contacts"));
/// ```
pub fn is_extras(collection: &str) -> bool {
    collection.len() > SUFFIX.len() && collection.ends_with(SUFFIX)
}

/// One extra: its key, its value (`null`: taken away) and when it last changed (ms).
#[derive(Debug, Clone, PartialEq)]
pub struct Extra {
    /// The app's own key (`colour:0412345678`, `note:412345678:1766400000000`).
    pub key: String,
    /// What it holds; `null` when it was taken away.
    pub value: Value,
    /// When it last changed (ms since 1970).
    pub changed: i64,
}

impl Extra {
    /// Whether it was taken away (a `null` value kept so the removal travels).
    pub fn is_gone(&self) -> bool {
        self.value.is_null()
    }
}

/// Whether a change made at `changed` wins over `here` (the copy already kept): only a newer one does.
pub fn newer(here: Option<&Extra>, changed: i64) -> bool {
    here.is_none_or(|h| changed > h.changed)
}

/// A family store: an app's extras by collection and key.
pub trait FamilyStore: Send + Sync {
    /// The extra kept under `key` in `collection`, taken-away ones included (their value is `null`).
    fn get(&self, collection: &str, key: &str) -> Option<Extra>;
    /// Keeps `value` under `key`, changed at `changed` (ms); `null` takes it away. Only a newer change than the one
    /// kept wins: returns whether it was kept.
    fn put(&self, collection: &str, key: &str, value: Value, changed: i64) -> bool;
    /// Every extra in `collection`, taken-away ones included, by key.
    fn all(&self, collection: &str) -> Vec<Extra>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_newer_change_wins() {
        let e = Extra {
            key: "k".into(),
            value: json!(1),
            changed: 5,
        };
        assert!(!newer(Some(&e), 4));
        assert!(!newer(Some(&e), 5));
        assert!(newer(Some(&e), 6));
        assert!(!e.is_gone());
        assert!(Extra {
            value: Value::Null,
            ..e
        }
        .is_gone());
    }
}
