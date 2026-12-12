//! Changes a phone sends and records as the server returns them (protocol.md "What's in a record"). Fields this
//! version doesn't know are kept and sent on untouched; an explicit `null` clears a field, a missing one is left.
//!
//! ```
//! use plenty_model::record::Change;
//! let c: Change = serde_json::from_str(r#"{"c":"notes","id":"n_1","data":{"title":"Shopping"},"later":1}"#).unwrap();
//! assert_eq!(c.c, "notes");
//! assert_eq!(serde_json::to_value(&c).unwrap()["later"], 1);
//! ```

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One change a phone sends in POST /api/v1/sync.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// The collection.
    pub c: String,
    /// The record's id.
    pub id: String,
    /// The rev this change was made on (0 or missing: new).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<i64>,
    /// The share to set, if it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<String>,
    /// Whether it's deleted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// The record's data (missing when deleting).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    /// `household` for an admin making the household's own record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Anything else, kept as it came.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// A record as the server sends it in GET /api/v1/sync.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// The collection.
    pub c: String,
    /// The record's id.
    pub id: String,
    /// The server-wide change number.
    pub rev: i64,
    /// Whose it is (a person id, or `household`).
    pub owner: String,
    /// Who it's shared with.
    pub share: String,
    /// Whether it's deleted.
    #[serde(default)]
    pub deleted: bool,
    /// When it last changed (ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<i64>,
    /// Its data (null when deleted).
    #[serde(default)]
    pub data: Value,
    /// Why it went, when it was taken away rather than deleted (`unshared`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<String>,
    /// Anything else, kept as it came.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_record_from_the_server_reads_and_keeps_what_it_does_not_know() {
        let r: Record = serde_json::from_str(r#"{"c":"notes","id":"n_1","rev":3,"owner":"per_aaaaaaaa","share":"private","deleted":false,"updated":1,"data":{"title":"x","new":true},"extra":"kept"}"#).unwrap();
        assert_eq!(r.rev, 3);
        assert_eq!(r.data["new"], true);
        assert_eq!(serde_json::to_value(&r).unwrap()["extra"], "kept");
    }

    #[test]
    fn rubbish_is_an_error_not_a_panic() {
        assert!(serde_json::from_str::<Record>("{").is_err());
        assert!(serde_json::from_str::<Change>(r#"{"c":1}"#).is_err());
    }
}
