//! An error answer from the server: JSON `{ ...extra, error: <code>, message: <words> }` (boxed like any answer
//! over the encrypted link). `vectors/errors/node.json` has real ones.
//!
//! ```
//! use plenty_protocol::answer::ErrorAnswer;
//! let a = ErrorAnswer::parse(404, br#"{"error":"not-found","message":"Nothing here."}"#).unwrap();
//! assert_eq!(a.code, "not-found");
//! assert_eq!(a.words(), "Nothing here.");
//! ```

use serde_json::{Map, Value};

use crate::problem::words_for;

/// What the server said went wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorAnswer {
    /// The HTTP status.
    pub status: u16,
    /// The server's code.
    pub code: String,
    /// The server's words.
    pub message: Option<String>,
    /// Anything else it sent with it (`offset` for an upload, and so on).
    pub extra: Map<String, Value>,
}

impl ErrorAnswer {
    /// Reads an error answer's body; `None` if it isn't one (not JSON, or no `error`).
    ///
    /// ```
    /// assert!(plenty_protocol::answer::ErrorAnswer::parse(500, b"<html>").is_none());
    /// ```
    pub fn parse(status: u16, body: &[u8]) -> Option<ErrorAnswer> {
        let Value::Object(mut map) = serde_json::from_slice::<Value>(body).ok()? else {
            return None;
        };
        let code = match map.remove("error")? {
            Value::String(s) => s,
            _ => return None,
        };
        let message = match map.remove("message") {
            Some(Value::String(s)) => Some(s),
            _ => None,
        };
        Some(ErrorAnswer {
            status,
            code,
            message,
            extra: map,
        })
    }

    /// Words for the person: the server's own, or plain ones for its code.
    pub fn words(&self) -> String {
        match &self.message {
            Some(m) if !m.trim().is_empty() => m.clone(),
            _ => words_for(&self.code).to_string(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn real_error_answers_from_the_node_server() {
        let v = load("errors", Writer::Node).unwrap().json;
        for a in v["answers"].as_array().unwrap() {
            let body = serde_json::to_vec(&a["body"]).unwrap();
            let got = ErrorAnswer::parse(a["status"].as_u64().unwrap() as u16, &body).unwrap();
            assert_eq!(got.code, a["body"]["error"].as_str().unwrap());
            assert_eq!(
                got.words(),
                a["body"]["message"].as_str().unwrap(),
                "{}",
                a["name"]
            );
        }
        let s = &v["server_error"];
        let got = ErrorAnswer::parse(
            500,
            &serde_json::to_vec(
                &serde_json::json!({ "error": s["error"], "message": s["message"] }),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(got.words(), s["message"].as_str().unwrap());
    }
}
