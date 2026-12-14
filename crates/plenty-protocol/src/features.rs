//! What a server can do, as named features in `hello.features`. Phones ask by name; **a version number is never
//! compared** (`docs/PLENTY-CORE.md` §9).
//!
//! ```
//! use plenty_protocol::features::Features;
//! let f = Features::from_hello(&serde_json::json!({ "features": ["parcels", "mine"] }));
//! assert!(f.has("parcels"));
//! assert!(!f.has("settings-copy"));
//! ```

use serde_json::Value;

/// Every feature today's Node server lists (`plenty-connect/src/api.mjs` `FEATURES`).
pub const KNOWN: &[&str] = &[
    "weather",
    "mailsettings",
    "parcels",
    "ha-control",
    "music-accounts",
    "nowplaying",
    "links",
    "history-names",
    "call-notes",
    "keep-left-out",
    "feed-expiry",
    "container-delete",
    "budget",
    "parcel-limits",
    "parcel-share-body",
    "budget-receipt-photos",
    "pricetracker",
    "app-switches",
    "public-links",
    "settings-copy",
    "restock-join",
    "mine",
    "apps-first-sync",
];

/// The features one server said it has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Features(Vec<String>);

impl Features {
    /// From a `hello` answer (no `features`: none).
    pub fn from_hello(hello: &Value) -> Features {
        let list = hello
            .get("features")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Features(list)
    }

    /// Whether the server has this feature.
    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|f| f == name)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_list_matches_the_node_servers() {
        let src = std::fs::read_to_string(
            plenty_testkit::vectors_dir().join("../../plenty-connect/src/api.mjs"),
        );
        // only checked when plenty-connect is cloned beside plenty-core
        if let Ok(src) = src {
            let line = src
                .lines()
                .find(|l| l.starts_with("export const FEATURES"))
                .unwrap();
            for f in KNOWN {
                assert!(line.contains(&format!("'{f}'")), "{f}");
            }
            assert_eq!(line.matches('\'').count() / 2, KNOWN.len());
        }
    }

    #[test]
    fn rubbish_is_no_features() {
        assert!(
            !Features::from_hello(&serde_json::json!({ "features": "parcels" })).has("parcels")
        );
    }
}
