//! The household's people photos from Plenty Connect (Plenty Core 0.33.0; the server's feature `people-photos`,
//! Plenty Connect 0.34.0): each person's own small photo, shown instead of their initials (Plenty Find's people, and
//! anywhere else a household member is shown). The phone lists whose photo changed when ([`list`]), fetches only the
//! ones it doesn't have ([`to_fetch`], [`get`]), and sets or clears its own person's ([`set`], [`remove`]).
//!
//! A photo is a JPEG, PNG or WebP of at most [`MAX_BYTES`]: make it small first (`plenty_ui::picture`: `fitted(256)`
//! then `to_jpeg(80)`).
//!
//! ```
//! use plenty_sync::people_photos::{read_list, to_fetch};
//! let list = read_list(&serde_json::json!({"photos": [
//!     {"person": "per_aaaaaaaa", "hash": "h1", "updated": 5},
//!     {"person": "per_bbbbbbbb", "hash": "h2", "updated": 6},
//! ]}));
//! let have = [("per_aaaaaaaa".to_string(), "h1".to_string())].into_iter().collect();
//! assert_eq!(to_fetch(&have, &list), vec!["per_bbbbbbbb".to_string()]);
//! ```

use std::collections::HashMap;

use serde_json::Value;

use crate::client::Client;
use crate::error::SyncError;

/// The server's feature for people photos.
pub const FEATURE: &str = "people-photos";
/// The list: whose photo changed when (signed).
pub const PATH_LIST: &str = "/api/v1/people/photos";
/// This person's photo: PUT a picture, DELETE for initials (signed).
pub const PATH_OWN: &str = "/api/v1/people/photo";
/// The biggest photo the server keeps.
pub const MAX_BYTES: usize = 64 * 1024;

/// Whether the server lists `people-photos` in `hello.features`.
pub fn has_photos(hello: &Value) -> bool {
    hello
        .get("features")
        .and_then(Value::as_array)
        .is_some_and(|f| f.iter().any(|x| x.as_str() == Some(FEATURE)))
}

/// One person's photo, as the list gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    /// Their person id (`per_…`).
    pub person: String,
    /// The photo's hash: a new one means a new photo.
    pub hash: String,
    /// When it changed (ms).
    pub updated: i64,
}

/// Reads the server's list (anything odd is left out).
pub fn read_list(v: &Value) -> Vec<Stamp> {
    v.get("photos")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let person = p.get("person")?.as_str()?.to_string();
                    let hash = p.get("hash")?.as_str()?.to_string();
                    if !safe_id(&person) || hash.is_empty() {
                        return None;
                    }
                    Some(Stamp {
                        person,
                        hash,
                        updated: p.get("updated").and_then(Value::as_i64).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A person id fit for a path (`per_` and letters, digits, `-` or `_`).
fn safe_id(id: &str) -> bool {
    id.starts_with("per_")
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The people whose photo to fetch: new, or changed since the hash kept (`have`: person → hash).
pub fn to_fetch(have: &HashMap<String, String>, list: &[Stamp]) -> Vec<String> {
    list.iter()
        .filter(|s| have.get(&s.person) != Some(&s.hash))
        .map(|s| s.person.clone())
        .collect()
}

/// The people whose kept photo should go (they cleared it, or left): kept but not in the list.
pub fn to_forget(have: &HashMap<String, String>, list: &[Stamp]) -> Vec<String> {
    let mut out: Vec<String> = have
        .keys()
        .filter(|p| !list.iter().any(|s| &s.person == *p))
        .cloned()
        .collect();
    out.sort();
    out
}

/// A picture's type from its first bytes: JPEG, PNG or WebP, as the server takes; None for anything else.
///
/// ```
/// use plenty_sync::people_photos::kind_of;
/// assert_eq!(kind_of(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
/// assert_eq!(kind_of(b"<svg>"), None);
/// ```
pub fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

/// Whose photo changed when.
pub fn list(client: &Client) -> Result<Vec<Stamp>, SyncError> {
    Ok(read_list(&client.call("GET", PATH_LIST, None)?))
}

/// One person's photo.
pub fn get(client: &Client, person: &str) -> Result<Vec<u8>, SyncError> {
    if !safe_id(person) {
        return Err(SyncError::new("not-found", "No photo for them."));
    }
    client.download(&format!("/api/v1/people/{person}/photo"))
}

/// Sets this person's own photo; gives its hash. Too big or not a picture is refused here, before sending.
pub fn set(client: &Client, picture: &[u8]) -> Result<String, SyncError> {
    if picture.len() > MAX_BYTES {
        return Err(SyncError::new(
            "too-big",
            "That photo is too big. Pick it again and the app makes it smaller.",
        ));
    }
    let Some(kind) = kind_of(picture) else {
        return Err(SyncError::new(
            "type",
            "A photo must be a JPEG, PNG or WebP picture.",
        ));
    };
    let v = client.upload(PATH_OWN, picture, kind)?;
    Ok(v.get("hash")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string())
}

/// Back to initials.
pub fn remove(client: &Client) -> Result<(), SyncError> {
    client.call("DELETE", PATH_OWN, None).map(|_| ())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_list_and_what_to_do() {
        let list = read_list(&json!({"photos": [
            {"person": "per_aaaaaaaa", "hash": "h1", "updated": 5},
            {"person": "../etc", "hash": "x"},
            {"person": "per_cccccccc", "hash": ""},
            {"person": "per_bbbbbbbb", "hash": "h2"},
        ]}));
        assert_eq!(list.len(), 2, "odd ones left out");
        assert_eq!(list[1].updated, 0);
        let have: HashMap<String, String> = [
            ("per_aaaaaaaa".to_string(), "old".to_string()),
            ("per_gone0000".to_string(), "h9".to_string()),
        ]
        .into_iter()
        .collect();
        assert_eq!(to_fetch(&have, &list), vec!["per_aaaaaaaa", "per_bbbbbbbb"]);
        assert_eq!(to_forget(&have, &list), vec!["per_gone0000"]);
        assert!(read_list(&json!({})).is_empty());
        assert!(has_photos(&json!({"features": ["people-photos"]})));
        assert!(!has_photos(&json!({"features": []})));
        assert_eq!(kind_of(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(kind_of(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
    }
}
