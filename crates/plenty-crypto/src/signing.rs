//! How phones sign requests (protocol.md "Signing"; `plenty-connect/src/auth.mjs`; the Kotlin `ConnectProtocol`).
//! ECDSA P-256 with SHA-256, DER, base64url. Version 2 signs the box header too, so the answer's key can't be
//! swapped on the way. The phone's private key never comes here: [`DeviceKey`] signs, done by `plenty-shell`.
//!
//! ```
//! use plenty_crypto::signing::signing_string_v2;
//! let s = signing_string_v2("get", "/api/v1/hello", "1797052555000", "nonceAAAAAAAAAAAAAAAA", b"", None, None);
//! assert!(s.starts_with("plenty-connect-v2\nGET\n"));
//! assert!(s.ends_with("\n-"));
//! ```

use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};

use crate::encoding::{b64u, sha256};
use crate::keys::public_from_spki;
use crate::CryptoError;

/// The phone's own key, kept in the Android Keystore or iPhone Keychain. Implemented by `plenty-shell`.
pub trait DeviceKey: Send + Sync {
    /// The public key, SPKI DER.
    fn public_spki(&self) -> Vec<u8>;
    /// ECDSA P-256 / SHA-256 signature over `message`, DER encoded.
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, CryptoError>;
    /// Forgets the key (leaving a server). The shell deletes it from the Keystore or Keychain.
    fn forget(&self) {}
}

/// base64url(sha256(body)): what a signature covers for the body.
///
/// ```
/// assert_eq!(plenty_crypto::signing::body_hash(b""), "47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU");
/// ```
pub fn body_hash(body: &[u8]) -> String {
    b64u(&sha256(body))
}

/// The text signed with version 1 (still taken from phones that never sent version 2). `hash`: a streamed
/// upload's `X-Content-SHA256` value instead of the body's hash.
///
/// ```
/// let s = plenty_crypto::signing::signing_string_v1("POST", "/x", "1", "n", b"", None);
/// assert_eq!(s.lines().count(), 6);
/// ```
pub fn signing_string_v1(
    method: &str,
    path: &str,
    t: &str,
    n: &str,
    body: &[u8],
    hash: Option<&str>,
) -> String {
    let h = hash.map(str::to_string).unwrap_or_else(|| body_hash(body));
    format!(
        "plenty-connect-v1\n{}\n{path}\n{t}\n{n}\n{h}",
        method.to_uppercase()
    )
}

/// The text signed with version 2: version 1's lines with "v2", then the `X-Plenty-Box` header exactly as sent
/// (spaces around it trimmed), or `-` when there's none.
///
/// ```
/// let s = plenty_crypto::signing::signing_string_v2("GET", "/x", "1", "n", b"", None, Some("  v1 key  "));
/// assert!(s.ends_with("\nv1 key"));
/// ```
pub fn signing_string_v2(
    method: &str,
    path: &str,
    t: &str,
    n: &str,
    body: &[u8],
    hash: Option<&str>,
    box_header: Option<&str>,
) -> String {
    let h = hash.map(str::to_string).unwrap_or_else(|| body_hash(body));
    let b = box_header
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .unwrap_or("-");
    format!(
        "plenty-connect-v2\n{}\n{path}\n{t}\n{n}\n{h}\n{b}",
        method.to_uppercase()
    )
}

/// The `Authorization` header for a version 2 signature.
///
/// ```
/// let a = plenty_crypto::signing::authorization_v2("dev_aaaaaaaaaaaa", "1", "n", &[1, 2]);
/// assert_eq!(a, "PlentyConnect1 d=dev_aaaaaaaaaaaa, t=1, n=n, s=AQI, v=2");
/// ```
pub fn authorization_v2(device: &str, t: &str, n: &str, signature: &[u8]) -> String {
    format!(
        "PlentyConnect1 d={device}, t={t}, n={n}, s={}, v=2",
        b64u(signature)
    )
}

/// Reads an `Authorization` header's fields (`d`, `t`, `n`, `s`, `v`), or `None` if it isn't ours. A field named
/// twice keeps its last value, as the server reads it.
///
/// ```
/// let f = plenty_crypto::signing::parse_authorization("PlentyConnect1 d=x, s=a=b").unwrap();
/// assert_eq!(f, vec![("d".to_string(), "x".to_string()), ("s".to_string(), "a=b".to_string())]);
/// ```
pub fn parse_authorization(header: &str) -> Option<Vec<(String, String)>> {
    let h = header.trim();
    let rest = h.strip_prefix("PlentyConnect1")?;
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    let body = rest.trim_start();
    if body.is_empty() || body.contains('\n') {
        return None;
    }
    let mut fields: Vec<(String, String)> = Vec::new();
    for part in body.split(',') {
        let Some(i) = part.find('=') else { continue };
        if i == 0 {
            continue;
        }
        let (k, v) = (
            part.get(..i).unwrap_or("").trim(),
            part.get(i + 1..).unwrap_or("").trim(),
        );
        match fields.iter_mut().find(|(key, _)| key == k) {
            Some(f) => f.1 = v.to_string(),
            None => fields.push((k.to_string(), v.to_string())),
        }
    }
    Some(fields)
}

/// Checks a signature (DER) over `message` with a phone's public key (SPKI). Anything malformed is simply false.
///
/// ```
/// assert!(!plenty_crypto::signing::verify(&[1], b"m", &[2]));
/// ```
pub fn verify(spki: &[u8], message: &[u8], der_signature: &[u8]) -> bool {
    let (Ok(public), Ok(sig)) = (public_from_spki(spki), Signature::from_der(der_signature)) else {
        return false;
    };
    VerifyingKey::from(&public).verify(message, &sig).is_ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::encoding::unb64u;
    use plenty_testkit::{load, Writer};

    fn s(v: &serde_json::Value) -> &str {
        v.as_str().unwrap()
    }

    fn check(writer: Writer) -> usize {
        let v = load("signing", writer).unwrap().json;
        let spki = unb64u(s(&v["device_spki"])).unwrap();
        let mut n = 0;
        for c in v["cases"].as_array().unwrap() {
            let body = s(&c["body"]).as_bytes();
            let (hash, boxh) = (c["body_hash"].as_str(), c["box_header"].as_str());
            assert_eq!(
                signing_string_v1(
                    s(&c["method"]),
                    s(&c["path"]),
                    s(&c["t"]),
                    s(&c["n"]),
                    body,
                    hash
                ),
                s(&c["signing_v1"]),
                "v1 {}",
                c["name"]
            );
            assert_eq!(
                signing_string_v2(
                    s(&c["method"]),
                    s(&c["path"]),
                    s(&c["t"]),
                    s(&c["n"]),
                    body,
                    hash,
                    boxh
                ),
                s(&c["signing_v2"]),
                "v2 {}",
                c["name"]
            );
            let sig = unb64u(s(&c["signature_v2"])).unwrap();
            assert!(
                verify(&spki, s(&c["signing_v2"]).as_bytes(), &sig),
                "signature {}",
                c["name"]
            );
            assert!(!verify(&spki, b"something else", &sig));
            assert_eq!(
                authorization_v2(s(&v["device_id"]), s(&c["t"]), s(&c["n"]), &sig),
                s(&c["authorization_v2"])
            );
            n += 1;
        }
        n
    }

    #[test]
    fn the_node_servers_signing_vectors() {
        assert!(check(Writer::Node) >= 10);
        let v = load("signing", Writer::Node).unwrap().json;
        for h in v["authorization_headers"].as_array().unwrap() {
            let got = parse_authorization(s(&h["header"]));
            match h["fields"].as_object() {
                None => assert!(got.is_none(), "{:?}", h["header"]),
                Some(want) => {
                    let got = got.unwrap();
                    assert_eq!(got.len(), want.len(), "{:?}", h["header"]);
                    for (k, val) in want {
                        assert_eq!(
                            got.iter()
                                .find(|(gk, _)| gk == k)
                                .map(|(_, gv)| gv.as_str()),
                            val.as_str(),
                            "{k} in {:?}",
                            h["header"]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_kotlin_shared_codes_signing_vectors() {
        assert!(check(Writer::Kotlin) >= 10);
    }
}
