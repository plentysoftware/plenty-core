//! The encrypted link between phones and the server, version 1 (protocol.md "The encrypted link";
//! `plenty-connect/src/box.mjs`; the Kotlin `ConnectBox`).
//!
//! For each request the phone makes a new P-256 key; both sides work out the same secret (ECDH), and HKDF-SHA256
//! (salt = phone key SPKI | server key SPKI) makes one AES-256-GCM key for the request and one for the answer.
//! Header `X-Plenty-Box: v1 <phone key, SPKI, base64url>`; bodies are `iv (12) | tag (16) | ciphertext`.
//!
//! ```
//! use plenty_crypto::{boxv1, keys};
//! let server = keys::new_secret();
//! let server_spki = keys::spki(&server.public_key());
//! let phone = boxv1::PhoneBox::new(&server_spki).unwrap();
//! let sent = boxv1::seal(&phone.keys.request, b"{}").unwrap();
//! let phone_key = boxv1::parse_box_header(Some(&phone.header)).unwrap().unwrap();
//! let at_server = boxv1::server_keys(&server, &server_spki, &phone_key).unwrap();
//! assert_eq!(boxv1::open(&at_server.request, &sent).unwrap(), b"{}");
//! ```

use p256::SecretKey;

use crate::encoding::{b64u, sha256, unb64u};
use crate::keys::{
    ecdh, gcm_open, gcm_seal, hkdf32, new_secret, public_from_spki, random_bytes, spki, Key,
};
use crate::CryptoError;

/// The header's name.
pub const HEADER: &str = "X-Plenty-Box";
const INFO_REQUEST: &[u8] = b"plenty-connect-box-v1 request";
const INFO_ANSWER: &[u8] = b"plenty-connect-box-v1 answer";

/// The two keys for one request.
#[derive(Clone)]
pub struct BoxKeys {
    /// Seals the request (phone) and opens it (server).
    pub request: Key,
    /// Seals the answer (server) and opens it (phone).
    pub answer: Key,
}

fn derive(secret: &[u8], phone_spki: &[u8], server_spki: &[u8]) -> BoxKeys {
    let mut salt = Vec::with_capacity(phone_spki.len() + server_spki.len());
    salt.extend_from_slice(phone_spki);
    salt.extend_from_slice(server_spki);
    BoxKeys {
        request: hkdf32(secret, &salt, INFO_REQUEST),
        answer: hkdf32(secret, &salt, INFO_ANSWER),
    }
}

/// What a QR code carries as `k`: base64url(sha256(server key SPKI)).
///
/// ```
/// assert_eq!(plenty_crypto::boxv1::fingerprint(b"").len(), 43);
/// ```
pub fn fingerprint(server_spki: &[u8]) -> String {
    b64u(&sha256(server_spki))
}

/// The phone's side of one request: its header, and the keys.
pub struct PhoneBox {
    /// `v1 <the one-off key>`, to send as the `X-Plenty-Box` header (and sign, signing version 2).
    pub header: String,
    /// The keys for this request and its answer.
    pub keys: BoxKeys,
}

impl PhoneBox {
    /// A box for one request to the server whose key (SPKI) is `server_spki`, with a new one-off key.
    ///
    /// ```
    /// assert!(plenty_crypto::boxv1::PhoneBox::new(b"not a key").is_err());
    /// ```
    pub fn new(server_spki: &[u8]) -> Result<PhoneBox, CryptoError> {
        PhoneBox::with_key(&new_secret(), server_spki)
    }

    /// The same with a given one-off key (for tests and vectors).
    ///
    /// ```
    /// let k = plenty_crypto::keys::new_secret();
    /// assert!(plenty_crypto::boxv1::PhoneBox::with_key(&k, &[]).is_err());
    /// ```
    pub fn with_key(one_off: &SecretKey, server_spki: &[u8]) -> Result<PhoneBox, CryptoError> {
        let server = public_from_spki(server_spki)?;
        let mine = spki(&one_off.public_key());
        let secret = ecdh(one_off, &server);
        Ok(PhoneBox {
            header: format!("v1 {}", b64u(&mine)),
            keys: derive(&secret[..], &mine, server_spki),
        })
    }
}

/// The server's side: the keys for a request whose header carried `phone_key_b64u`. Refuses anything but P-256.
///
/// ```
/// let s = plenty_crypto::keys::new_secret();
/// let spki = plenty_crypto::keys::spki(&s.public_key());
/// assert!(plenty_crypto::boxv1::server_keys(&s, &spki, "AAAA").is_err());
/// ```
pub fn server_keys(
    server: &SecretKey,
    server_spki: &[u8],
    phone_key_b64u: &str,
) -> Result<BoxKeys, CryptoError> {
    let phone_spki = unb64u(phone_key_b64u)?;
    let phone = public_from_spki(&phone_spki)?;
    let secret = ecdh(server, &phone);
    Ok(derive(&secret[..], &phone_spki, server_spki))
}

/// Reads the `X-Plenty-Box` header: the phone's key, or `None` when the request isn't boxed (no header, or an empty
/// one). Anything else that isn't `v1 <60 to 200 base64url characters>` is refused, as the server does.
///
/// ```
/// use plenty_crypto::boxv1::parse_box_header;
/// assert_eq!(parse_box_header(None).unwrap(), None);
/// assert!(parse_box_header(Some("v1 abc")).is_err());
/// ```
pub fn parse_box_header(value: Option<&str>) -> Result<Option<String>, CryptoError> {
    let Some(v) = value else { return Ok(None) };
    if v.is_empty() {
        return Ok(None);
    }
    let key = v
        .trim()
        .strip_prefix("v1 ")
        .ok_or(CryptoError::NotThisFormat)?;
    let ok = (60..=200).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if ok {
        Ok(Some(key.to_string()))
    } else {
        Err(CryptoError::NotThisFormat)
    }
}

/// Seals a body with a given IV: `iv | tag | ciphertext`. (For rebuilding vectors; use [`seal`] otherwise.)
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// assert_eq!(plenty_crypto::boxv1::seal_with_iv(&k, &[0; 12], b"x").unwrap().len(), 29);
/// ```
pub fn seal_with_iv(key: &Key, iv: &[u8], plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let sealed = gcm_seal(key, iv, plain, b"")?;
    let (ct, tag) = sealed.split_at(sealed.len().saturating_sub(16));
    let mut out = Vec::with_capacity(sealed.len() + 12);
    out.extend_from_slice(iv);
    out.extend_from_slice(tag);
    out.extend_from_slice(ct);
    Ok(out)
}

/// Seals a body with a new random IV. A seal that fails is an error, never empty bytes (Plenty Core 0.34.2).
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// let (a, b) = (plenty_crypto::boxv1::seal(&k, b"x"), plenty_crypto::boxv1::seal(&k, b"x"));
/// assert_ne!(a.unwrap(), b.unwrap());
/// ```
pub fn seal(key: &Key, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
    seal_with_iv(key, &random_bytes(12), plain)
}

/// Opens `iv | tag | ciphertext`. Anything changed, cut short or not for this key doesn't open.
///
/// ```
/// let k = plenty_crypto::keys::Key::from_slice(&[1; 32]).unwrap();
/// assert!(plenty_crypto::boxv1::open(&k, b"short").is_err());
/// ```
pub fn open(key: &Key, blob: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let iv = blob.get(..12).ok_or(CryptoError::DoesNotOpen)?;
    let tag = blob.get(12..28).ok_or(CryptoError::DoesNotOpen)?;
    let ct = blob.get(28..).ok_or(CryptoError::DoesNotOpen)?;
    let mut joined = Vec::with_capacity(ct.len() + 16);
    joined.extend_from_slice(ct);
    joined.extend_from_slice(tag);
    gcm_open(key, iv, &joined, b"")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::keys::secret_from_pkcs8;
    use plenty_testkit::{load, Writer};

    fn bytes(v: &serde_json::Value) -> Vec<u8> {
        unb64u(v.as_str().unwrap()).unwrap()
    }

    fn check_file(writer: Writer) {
        let v = load("box", writer).unwrap().json;
        let server_spki = bytes(&v["server_box_spki"]);
        let server = secret_from_pkcs8(&bytes(&v["server_box_pkcs8"])).unwrap();
        assert_eq!(
            fingerprint(&server_spki),
            v["fingerprint"].as_str().unwrap()
        );
        for c in v["cases"].as_array().unwrap() {
            let one_off = secret_from_pkcs8(&bytes(&c["phone_box_pkcs8"])).unwrap();
            let phone = PhoneBox::with_key(&one_off, &server_spki).unwrap();
            assert_eq!(phone.header, c["header"].as_str().unwrap());
            assert_eq!(
                b64u(phone.keys.request.bytes()),
                c["request_key"].as_str().unwrap()
            );
            assert_eq!(
                b64u(phone.keys.answer.bytes()),
                c["answer_key"].as_str().unwrap()
            );
            let key = parse_box_header(Some(&phone.header)).unwrap().unwrap();
            let at_server = server_keys(&server, &server_spki, &key).unwrap();
            assert_eq!(at_server.request.bytes(), phone.keys.request.bytes());
            for m in c["messages"].as_array().unwrap() {
                let plain = m["plain"].as_str().unwrap().as_bytes();
                for (field, k) in [
                    ("request_blob", &phone.keys.request),
                    ("answer_blob", &phone.keys.answer),
                ] {
                    let blob = bytes(&m[field]);
                    assert_eq!(open(k, &blob).unwrap(), plain, "{field} {}", m["name"]);
                    // the same IV gives exactly the same bytes
                    assert_eq!(
                        seal_with_iv(k, &blob[..12], plain).unwrap(),
                        blob,
                        "rebuild {field}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_node_servers_box_vectors() {
        check_file(Writer::Node);
        let v = load("box", Writer::Node).unwrap().json;
        for h in v["headers"].as_array().unwrap() {
            let got = parse_box_header(h["header"].as_str());
            if h["ok"].as_bool().unwrap() {
                assert_eq!(
                    got.unwrap().as_deref(),
                    h["phone_key"].as_str(),
                    "{:?}",
                    h["header"]
                );
            } else {
                assert!(got.is_err(), "{:?}", h["header"]);
            }
        }
        let server_spki = bytes(&v["server_box_spki"]);
        let one_off = secret_from_pkcs8(&bytes(&v["cases"][0]["phone_box_pkcs8"])).unwrap();
        let keys = PhoneBox::with_key(&one_off, &server_spki).unwrap().keys;
        for b in v["bad_blobs"].as_array().unwrap() {
            let k = if b["key"] == "answer" {
                &keys.answer
            } else {
                &keys.request
            };
            assert!(open(k, &bytes(&b["blob"])).is_err(), "{}", b["name"]);
        }
        let server = secret_from_pkcs8(&bytes(&v["server_box_pkcs8"])).unwrap();
        assert!(server_keys(
            &server,
            &server_spki,
            v["p384_phone_key"]["spki"].as_str().unwrap()
        )
        .is_err());
    }

    #[test]
    fn the_kotlin_shared_codes_box_vectors() {
        check_file(Writer::Kotlin);
    }

    #[test]
    fn a_seal_that_fails_is_an_error() {
        let k = Key::from_slice(&[2; 32]).unwrap();
        // the failing path seal shares: an IV that isn't 12 bytes can't seal
        assert_eq!(
            seal_with_iv(&k, &[0; 13], b"x"),
            Err(CryptoError::BadEncoding)
        );
        let sealed = seal(&k, b"").unwrap();
        assert_eq!(sealed.len(), 28, "an empty body still has its IV and tag");
        assert_eq!(open(&k, &sealed).unwrap(), b"");
    }
}
