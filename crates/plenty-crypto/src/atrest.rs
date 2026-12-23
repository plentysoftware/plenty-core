//! What the Plenty Connect server keeps sealed at rest under its data key (`plenty-connect/src/store.mjs` `seal`,
//! `open`, `sealText`, `openText`; `plenty-connect` `server/docs/DATA.md` "Sealing"): AES-256-GCM,
//! `iv (12) | tag (16) | ciphertext`, with a **label** as the additional data that ties a blob to where it belongs
//! (`notes/<id>` for a record, `person-name` for a name, `meta/<k>` for a setting). The same blob under another label
//! doesn't open. Server only: phones never hold the data key.
//!
//! ```
//! use plenty_crypto::{atrest, keys::Key};
//! let k = Key::from_slice(&[7; 32]).unwrap();
//! let blob = atrest::seal(&k, b"milk", "notes/n1").unwrap();
//! assert_eq!(atrest::open(&k, &blob, "notes/n1").unwrap(), b"milk");
//! assert!(atrest::open(&k, &blob, "notes/n2").is_err());
//! ```

use crate::encoding::{b64u, unb64u};
use crate::keys::{gcm_open, gcm_seal, random_bytes, Key};
use crate::CryptoError;

/// What starts a sealed value in a text column: `"s1:" + base64url(blob)`.
pub const SEALED_TEXT: &str = "s1:";

/// Seals with a given IV (for rebuilding vectors; use [`seal`] otherwise).
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// assert_eq!(plenty_crypto::atrest::seal_with_iv(&k, &[0; 12], b"x", "log").unwrap().len(), 29);
/// ```
pub fn seal_with_iv(
    key: &Key,
    iv: &[u8],
    plain: &[u8],
    label: &str,
) -> Result<Vec<u8>, CryptoError> {
    let sealed = gcm_seal(key, iv, plain, label.as_bytes())?;
    let (ct, tag) = sealed.split_at(sealed.len().saturating_sub(16));
    let mut out = Vec::with_capacity(sealed.len() + 12);
    out.extend_from_slice(iv);
    out.extend_from_slice(tag);
    out.extend_from_slice(ct);
    Ok(out)
}

/// Seals with a new random IV, tied to `label`. A seal that fails is an error, never empty bytes (Plenty Core 0.34.2).
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// let (a, b) = (plenty_crypto::atrest::seal(&k, b"x", "log"), plenty_crypto::atrest::seal(&k, b"x", "log"));
/// assert_ne!(a.unwrap(), b.unwrap());
/// ```
pub fn seal(key: &Key, plain: &[u8], label: &str) -> Result<Vec<u8>, CryptoError> {
    seal_with_iv(key, &random_bytes(12), plain, label)
}

/// Opens `iv | tag | ciphertext` sealed under `label`. Anything changed, cut short, under another label or another
/// key doesn't open.
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// assert!(plenty_crypto::atrest::open(&k, b"short", "log").is_err());
/// ```
pub fn open(key: &Key, blob: &[u8], label: &str) -> Result<Vec<u8>, CryptoError> {
    let iv = blob.get(..12).ok_or(CryptoError::DoesNotOpen)?;
    let tag = blob.get(12..28).ok_or(CryptoError::DoesNotOpen)?;
    let ct = blob.get(28..).ok_or(CryptoError::DoesNotOpen)?;
    let mut joined = Vec::with_capacity(ct.len() + 16);
    joined.extend_from_slice(ct);
    joined.extend_from_slice(tag);
    gcm_open(key, iv, &joined, label.as_bytes())
}

/// Seals text for a column: `"s1:" + base64url(blob)`. A seal that fails is an error, never a bare `"s1:"`.
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// assert!(plenty_crypto::atrest::seal_text(&k, "Alice", "person-name").unwrap().starts_with("s1:"));
/// ```
pub fn seal_text(key: &Key, text: &str, label: &str) -> Result<String, CryptoError> {
    let blob = seal(key, text.as_bytes(), label)?;
    Ok(format!("{SEALED_TEXT}{}", b64u(&blob)))
}

/// Reads a text column as the server does: sealed text is opened; anything without `"s1:"` is read as it is (a
/// server from before 0.20.0 left it plain); sealed text that doesn't open is also given back as it is.
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// assert_eq!(plenty_crypto::atrest::open_text(&k, "Alice", "person-name"), "Alice");
/// ```
pub fn open_text(key: &Key, column: &str, label: &str) -> String {
    let Some(rest) = column.strip_prefix(SEALED_TEXT) else {
        return column.to_string();
    };
    unb64u(rest)
        .ok()
        .and_then(|blob| open(key, &blob, label).ok())
        .and_then(|plain| String::from_utf8(plain).ok())
        .unwrap_or_else(|| column.to_string())
}

/// Whether a text column holds sealed text.
///
/// ```
/// assert!(!plenty_crypto::atrest::is_sealed_text("Alice"));
/// ```
pub fn is_sealed_text(column: &str) -> bool {
    column.starts_with(SEALED_TEXT)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn the_node_servers_sealing_at_rest() {
        let v = load("atrest", Writer::Node).unwrap().json;
        let key = Key::from_slice(&unb64u(v["data_key"].as_str().unwrap()).unwrap()).unwrap();
        for c in v["cases"].as_array().unwrap() {
            let label = c["label"].as_str().unwrap();
            let blob = unb64u(c["blob"].as_str().unwrap()).unwrap();
            let plain = c["plain"].as_str().unwrap().as_bytes();
            assert_eq!(open(&key, &blob, label).unwrap(), plain, "{}", c["about"]);
            assert!(
                open(&key, &blob, &format!("{label}x")).is_err(),
                "{}",
                c["about"]
            );
            // the same bytes again from its IV
            assert_eq!(
                seal_with_iv(&key, &blob[..12], plain, label).unwrap(),
                blob,
                "{}",
                c["about"]
            );
        }
        for t in v["text"].as_array().unwrap() {
            let col = t["column"].as_str().unwrap();
            assert!(is_sealed_text(col));
            assert_eq!(
                open_text(&key, col, t["label"].as_str().unwrap()),
                t["plain"].as_str().unwrap()
            );
        }
        for m in v["meta"].as_array().unwrap() {
            let col: serde_json::Value =
                serde_json::from_str(m["column"].as_str().unwrap()).unwrap();
            let blob = unb64u(col["$sealed"].as_str().unwrap()).unwrap();
            let k = m["k"].as_str().unwrap();
            let plain: serde_json::Value =
                serde_json::from_slice(&open(&key, &blob, &format!("meta/{k}")).unwrap()).unwrap();
            assert_eq!(plain, m["value"]);
        }
        for p in v["plain_text"].as_array().unwrap() {
            assert_eq!(
                open_text(&key, p["column"].as_str().unwrap(), "person-name"),
                p["reads_as"].as_str().unwrap()
            );
        }
    }

    #[test]
    fn another_key_or_a_changed_blob_never_opens() {
        let k = Key::from_slice(&[3; 32]).unwrap();
        let other = Key::from_slice(&[4; 32]).unwrap();
        let mut blob = seal(&k, b"secret", "log").unwrap();
        assert!(open(&other, &blob, "log").is_err());
        if let Some(b) = blob.last_mut() {
            *b ^= 1;
        }
        assert!(open(&k, &blob, "log").is_err());
        assert_eq!(open_text(&k, "s1:not-base64!", "log"), "s1:not-base64!");
    }

    #[test]
    fn text_round_trips() {
        let k = Key::from_slice(&[5; 32]).unwrap();
        let col = seal_text(&k, "Zoë 🌏", "person-name").unwrap();
        assert_eq!(open_text(&k, &col, "person-name"), "Zoë 🌏");
        assert_eq!(
            open_text(&k, &col, "device-name"),
            col,
            "another label: given back as it is"
        );
    }

    #[test]
    fn a_seal_that_fails_is_an_error() {
        let k = Key::from_slice(&[6; 32]).unwrap();
        // the failing path seal and seal_text share: an IV that isn't 12 bytes can't seal
        assert_eq!(
            seal_with_iv(&k, &[0; 11], b"x", "log"),
            Err(CryptoError::BadEncoding)
        );
        assert!(!seal(&k, b"", "log").unwrap().is_empty());
        let col = seal_text(&k, "", "person-name").unwrap();
        assert_ne!(col, SEALED_TEXT, "never a bare s1:");
        assert_eq!(open_text(&k, &col, "person-name"), "");
    }
}
