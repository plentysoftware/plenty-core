//! Sealed parcels through Plenty Connect, the calls every app that sends them shares (Plenty Gallery's and Plenty
//! Files' `ParcelClient.kt`, protocol v1, unchanged on the wire). The sealing itself is `plenty_crypto::parcel`.
//!
//! - `GET    /api/v1/people`            → `{ people: [ { id, name, devices: [ { id, key, app } ] } ] }`
//! - `PUT    /api/v1/inbox-key`         `{ key, app }`
//! - `POST   /api/v1/parcels`           `{ to, keys: { deviceId: wrapped }, name, size, sha256 }` → `{ id, expires }`
//! - `PUT    /api/v1/parcels/{id}/body` the sealed bytes, streamed (signed by their SHA-256)
//! - `GET    /api/v1/parcels`           → `{ parcels: [ { id, from, fromName, size, sent, expires, key, name } ] }`
//! - `GET    /api/v1/parcels/{id}/body` the sealed bytes, streamed down
//! - `DELETE /api/v1/parcels/{id}`
//!
//! The shapes are read here, checked (a parcel's id is never put in a path unless it looks like one), and tested on
//! the computer; the calls go through [`Client`].

use std::collections::BTreeMap;
use std::io::{Read, Write};

use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

/// The server feature that says it takes parcels.
pub const FEATURE: &str = "parcels";

/// Someone on the server, with the inbox keys of their phones that run the app (empty: none can take a parcel).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// Their id.
    pub id: String,
    /// Their name (at most 100 letters).
    pub name: String,
    /// (device id, inbox key as base64url SPKI) for each phone of theirs with the app.
    pub keys: Vec<(String, String)>,
}

/// A parcel waiting for this phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// Its id (`pcl_` and 16 more).
    pub id: String,
    /// Who sent it (their id).
    pub from: String,
    /// Their name.
    pub from_name: String,
    /// The sealed size in bytes.
    pub size: u64,
    /// When it was sent (ms).
    pub sent: i64,
    /// When the server lets it go (ms).
    pub expires: i64,
    /// The file key wrapped for this phone.
    pub key: String,
    /// The sealed name.
    pub name: String,
}

/// Whether `id` is a parcel's id as the server gives them ("pcl_" and 16 letters, digits, `-` or `_`).
pub fn is_parcel_id(id: &str) -> bool {
    id.len() == 20
        && id.starts_with("pcl_")
        && id.get(4..).is_some_and(|r| {
            r.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}

fn short(s: Option<String>) -> String {
    s.map(|n| n.chars().take(100).collect())
        .unwrap_or_else(|| "?".into())
}

/// Everyone in `GET /api/v1/people`'s answer but `me`, each with only the keys of phones running `app`, by name.
pub fn read_people(answer: &Value, me: Option<&str>, app: &str) -> Vec<Person> {
    let mut out: Vec<Person> = answer
        .get("people")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|p| {
                    let id = text(p, "id")?;
                    if Some(id.as_str()) == me {
                        return None;
                    }
                    let keys = p
                        .get("devices")
                        .and_then(Value::as_array)
                        .map(|ds| {
                            ds.iter()
                                .filter_map(|d| {
                                    if text(d, "app").is_some_and(|a| a != app) {
                                        return None;
                                    }
                                    Some((text(d, "id")?, text(d, "key")?))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(Person {
                        id,
                        name: short(text(p, "name")),
                        keys,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// The parcels in `GET /api/v1/parcels`' answer (anything without a proper id or key left out).
pub fn read_waiting(answer: &Value) -> Vec<Waiting> {
    answer
        .get("parcels")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|p| {
                    let id = text(p, "id").filter(|i| is_parcel_id(i))?;
                    Some(Waiting {
                        id,
                        from: text(p, "from").unwrap_or_default(),
                        from_name: short(text(p, "fromName")),
                        size: p.get("size").and_then(Value::as_u64).unwrap_or(0),
                        sent: p.get("sent").and_then(Value::as_i64).unwrap_or(0),
                        expires: p.get("expires").and_then(Value::as_i64).unwrap_or(0),
                        key: text(p, "key")?,
                        name: text(p, "name").unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The body of `POST /api/v1/parcels`.
pub fn parcel_body(
    to: &str,
    keys: &BTreeMap<String, String>,
    sealed_name: &str,
    size: u64,
    sha256: &str,
) -> Value {
    json!({ "to": to, "keys": keys, "name": sealed_name, "size": size, "sha256": sha256 })
}

/// The new parcel's (id, expires) from `POST /api/v1/parcels`' answer.
pub fn read_created(answer: &Value) -> Option<(String, i64)> {
    let id = text(answer, "id").filter(|i| is_parcel_id(i))?;
    Some((
        id,
        answer.get("expires").and_then(Value::as_i64).unwrap_or(0),
    ))
}

fn bad_id() -> SyncError {
    SyncError::new("parcel", "That parcel isn't one this phone can ask for.")
}

impl Client {
    /// Tells the server this phone's inbox key for `app` (base64url SPKI).
    pub fn publish_inbox_key(&self, key: &str, app: &str) -> Result<(), SyncError> {
        self.call(
            "PUT",
            "/api/v1/inbox-key",
            Some(&json!({ "key": key, "app": app })),
        )
        .map(|_| ())
    }

    /// Everyone else on the server, with the inbox keys of their phones running `app`.
    pub fn parcel_people(&self, app: &str) -> Result<Vec<Person>, SyncError> {
        let me = self.person_id();
        let answer = self.call("GET", "/api/v1/people", None)?;
        Ok(read_people(&answer, me.as_deref(), app))
    }

    /// Makes a parcel for `to` and streams its sealed body up; the parcel's id. If the body can't go up, the parcel
    /// is taken off the server again.
    pub fn send_parcel(
        &self,
        to: &str,
        keys: &BTreeMap<String, String>,
        sealed_name: &str,
        body: &mut (dyn Read + Send),
        size: u64,
        sha256: &str,
    ) -> Result<String, SyncError> {
        let made = self.call(
            "POST",
            "/api/v1/parcels",
            Some(&parcel_body(to, keys, sealed_name, size, sha256)),
        )?;
        let (id, _) = read_created(&made).ok_or_else(SyncError::unreadable)?;
        let path = format!("/api/v1/parcels/{id}/body");
        if let Err(e) = self.upload_stream(&path, body, size, sha256, "application/octet-stream") {
            let _ = self.call("DELETE", &format!("/api/v1/parcels/{id}"), None);
            return Err(e);
        }
        Ok(id)
    }

    /// The parcels waiting for this phone.
    pub fn waiting_parcels(&self) -> Result<Vec<Waiting>, SyncError> {
        let answer = self.call("GET", "/api/v1/parcels", None)?;
        Ok(read_waiting(&answer))
    }

    /// A parcel's sealed body, streamed into `out`; its size.
    pub fn parcel_body(&self, id: &str, out: &mut dyn Write) -> Result<u64, SyncError> {
        if !is_parcel_id(id) {
            return Err(bad_id());
        }
        self.download_stream(&format!("/api/v1/parcels/{id}/body"), out, None)
    }

    /// Takes a parcel off the server (saved, or turned down).
    pub fn finish_parcel(&self, id: &str) -> Result<(), SyncError> {
        if !is_parcel_id(id) {
            return Err(bad_id());
        }
        self.call("DELETE", &format!("/api/v1/parcels/{id}"), None)
            .map(|_| ())
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        assert!(is_parcel_id("pcl_abcdefghijklmnop"));
        assert!(is_parcel_id("pcl_ABCD-efgh_1234XY"));
        assert!(!is_parcel_id("pcl_abc"));
        assert!(!is_parcel_id("pcl_abcdefghijklmn/p"));
        assert!(!is_parcel_id("../abcdefghijklmnopq"));
        assert!(!is_parcel_id("pcl_abcdefghijklmnopq"));
    }

    #[test]
    fn people_with_their_keys() {
        let a = json!({"people": [
            {"id": "p1", "name": "emily", "devices": [{"id": "d1", "key": "K1", "app": "gallery"}, {"id": "d2", "key": "K2", "app": "files"}, {"id": "d3", "key": "K3"}]},
            {"id": "me", "name": "Declan", "devices": []},
            {"id": "p2", "name": "Mum"},
            {"name": "no id"}
        ]});
        let p = read_people(&a, Some("me"), "gallery");
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].name, "emily");
        assert_eq!(
            p[0].keys,
            vec![("d1".into(), "K1".into()), ("d3".into(), "K3".into())]
        );
        assert_eq!(p[1].name, "Mum");
        assert!(p[1].keys.is_empty());
        assert!(read_people(&json!({}), None, "gallery").is_empty());
    }

    #[test]
    fn waiting_parcels_are_checked() {
        let a = json!({"parcels": [
            {"id": "pcl_abcdefghijklmnop", "from": "p1", "fromName": "Emily", "size": 1200, "sent": 5, "expires": 9, "key": "W", "name": "N"},
            {"id": "../../etc", "key": "W"},
            {"id": "pcl_bbcdefghijklmnop"}
        ]});
        let w = read_waiting(&a);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].from_name, "Emily");
        assert_eq!(w[0].size, 1200);
        assert_eq!(
            read_created(&json!({"id": "pcl_abcdefghijklmnop", "expires": 7})),
            Some(("pcl_abcdefghijklmnop".into(), 7))
        );
        assert_eq!(read_created(&json!({"id": "x"})), None);
        let mut keys = BTreeMap::new();
        keys.insert("d1".to_string(), "W1".to_string());
        assert_eq!(
            parcel_body("p1", &keys, "SN", 10, "H"),
            json!({"to": "p1", "keys": {"d1": "W1"}, "name": "SN", "size": 10, "sha256": "H"})
        );
    }
}
