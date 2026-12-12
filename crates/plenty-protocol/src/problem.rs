//! Why the server didn't keep a record, in plain words (the Kotlin `ConnectProblem`; `vectors/errors/kotlin.json`).
//! The server's own words win whenever it sends some; otherwise these. A code a phone doesn't know yet (a newer
//! server's) gets general words, never the code itself.
//!
//! ```
//! use plenty_protocol::problem::{words_for, FALLBACK};
//! assert_eq!(words_for("a-code-from-a-newer-server"), FALLBACK);
//! ```

use serde_json::Value;

/// Words for a code this phone doesn't know.
pub const FALLBACK: &str = "Your Plenty Connect server didn't keep this.";

/// Plain words for a server code (exactly the Kotlin shared code's).
///
/// ```
/// assert_eq!(plenty_protocol::problem::words_for("view-only"), "You can see this, but not change it.");
/// ```
pub fn words_for(code: &str) -> &'static str {
    match code {
        "private-only" => "This can only be kept just for you, so it wasn't shared.",
        "too-big" => "This is too big to keep on your Plenty Connect server.",
        "full" => {
            "Your space on your Plenty Connect server is full. Make room, or ask an admin for more."
        }
        "taken" | "name-taken" => {
            "Something else on the server already has this name, so it wasn't kept."
        }
        "view-only" => "You can see this, but not change it.",
        "not-owner" => "Only the person it belongs to can change this.",
        "too-long" | "note-too-long" => "This is too long to keep on your Plenty Connect server.",
        "app-off" => {
            "This app is turned off on your Plenty Connect server. An admin can turn it on."
        }
        "bad" | "no-data" => "Your Plenty Connect server couldn't take this one.",
        _ => FALLBACK,
    }
}

/// One record the server didn't keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordProblem {
    /// The record's collection.
    pub collection: String,
    /// Its id on the server.
    pub id: String,
    /// The app's own id for it (the server id without this phone's part).
    pub local_id: String,
    /// The server's code (`unknown` if it gave none).
    pub code: String,
    /// The server's own words, if it sent some.
    pub message: Option<String>,
}

impl RecordProblem {
    /// Words for the person: the server's, or plain ones for the code.
    ///
    /// ```
    /// let p = plenty_protocol::problem::RecordProblem { collection: "notes".into(), id: "x".into(), local_id: "x".into(), code: "full".into(), message: Some("  ".into()) };
    /// assert!(p.words().starts_with("Your space"));
    /// ```
    pub fn words(&self) -> String {
        match &self.message {
            Some(m) if !m.trim().is_empty() => m.clone(),
            _ => words_for(&self.code).to_string(),
        }
    }

    /// The problem in one of the server's per-record answers to POST /api/v1/sync, or `None` when it was kept or is
    /// a conflict (sent again). `prefix`: this phone's part of record ids (`<device>.`).
    ///
    /// ```
    /// use plenty_protocol::problem::RecordProblem;
    /// let r = serde_json::json!({ "id": "x", "ok": true });
    /// assert!(RecordProblem::of(&r, "x", "notes", "dev.").is_none());
    /// ```
    pub fn of(
        result: &Value,
        sent_id: &str,
        collection: &str,
        prefix: &str,
    ) -> Option<RecordProblem> {
        let text = |k: &str| -> Option<String> {
            match result.get(k)? {
                Value::String(s) => Some(s.clone()),
                Value::Null => None,
                other => Some(other.to_string()),
            }
        };
        if text("ok").as_deref() == Some("true") || text("conflict").as_deref() == Some("true") {
            return None;
        }
        let code = text("error")
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| "unknown".to_string());
        let id = text("id").unwrap_or_else(|| sent_id.to_string());
        let local_id = id.strip_prefix(prefix).unwrap_or(&id).to_string();
        Some(RecordProblem {
            collection: text("c").unwrap_or_else(|| collection.to_string()),
            id,
            local_id,
            code,
            message: text("message"),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn the_same_words_as_the_kotlin_shared_code() {
        let v = load("errors", Writer::Kotlin).unwrap().json;
        for (code, words) in v["words"].as_object().unwrap() {
            assert_eq!(words_for(code), words.as_str().unwrap(), "{code}");
        }
        assert_eq!(FALLBACK, v["fallback"].as_str().unwrap());
        for c in v["of_cases"].as_array().unwrap() {
            let got = RecordProblem::of(
                &c["result"],
                c["sent_id"].as_str().unwrap(),
                c["collection"].as_str().unwrap(),
                c["prefix"].as_str().unwrap(),
            );
            match c["problem"].as_object() {
                None => assert!(got.is_none(), "{}", c["name"]),
                Some(want) => {
                    let p = got.unwrap();
                    assert_eq!(p.collection, want["collection"].as_str().unwrap());
                    assert_eq!(p.id, want["id"].as_str().unwrap());
                    assert_eq!(p.local_id, want["local_id"].as_str().unwrap());
                    assert_eq!(p.code, want["code"].as_str().unwrap());
                    assert_eq!(p.message.as_deref(), want["message"].as_str());
                    assert_eq!(p.words(), want["words"].as_str().unwrap(), "{}", c["name"]);
                }
            }
        }
    }

    #[test]
    fn every_code_the_server_writes_has_plain_words() {
        let v = load("errors", Writer::Node).unwrap().json;
        for code in v["written_codes"].as_array().unwrap() {
            let w = words_for(code.as_str().unwrap());
            assert!(w.contains(' ') && w != code.as_str().unwrap());
        }
    }
}
