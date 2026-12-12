//! base64url without padding, SHA-256, and comparing secrets in constant time.
//!
//! ```
//! use plenty_crypto::encoding::{b64u, unb64u};
//! assert_eq!(unb64u(&b64u(b"plenty")).unwrap(), b"plenty");
//! ```

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};

use crate::CryptoError;

/// base64url, no padding (every Plenty format).
///
/// ```
/// assert_eq!(plenty_crypto::encoding::b64u(&[0xff, 0xfe]), "__4");
/// ```
pub fn b64u(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Reads base64url, with or without padding.
///
/// ```
/// assert!(plenty_crypto::encoding::unb64u("not base64!").is_err());
/// ```
pub fn unb64u(text: &str) -> Result<Vec<u8>, CryptoError> {
    URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .map_err(|_| CryptoError::BadEncoding)
}

/// SHA-256 of some bytes.
///
/// ```
/// assert_eq!(plenty_crypto::encoding::sha256(b"").len(), 32);
/// ```
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Whether two secrets are the same, taking the same time whatever they hold.
///
/// ```
/// assert!(plenty_crypto::encoding::same(b"abc", b"abc"));
/// ```
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
