//! App lock's PIN and pattern (the Kotlin apps: Fossify's lock with Plenty's `PlentyHash`): what's typed becomes SHA-1
//! lowercase hex (a PIN's digits; a pattern's dots as row × 3 + column, joined), and that is kept stretched as
//! `p2:<salt>:<PBKDF2-HMAC-SHA256, 210,000 rounds, 32 bytes>` (the salt's hex text is its bytes). A lock set before
//! `PlentyHash` is the plain SHA-1 hex, matched as it is and kept as `p2` the next time it's set. Nothing typed is
//! kept or logged.
//!
//! ```
//! use plenty_crypto::applock::{entered, matches, pattern_text};
//! let kept = plenty_crypto::applock::keep(&entered("1234"));
//! assert!(matches(&entered("1234"), &kept));
//! assert!(!matches(&entered("1235"), &kept));
//! assert_eq!(pattern_text(&[0, 1, 2, 5, 8]), "01258");
//! ```

use sha1::{Digest, Sha1};

const PREFIX: &str = "p2:";
/// PlentyHash's rounds.
pub const ROUNDS: u32 = 210_000;
/// The shortest PIN (Fossify's `MINIMUM_PIN_LENGTH`).
pub const MIN_PIN: usize = 4;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What's typed (a PIN's digits, or [`pattern_text`]) as the Kotlin apps first hash it: SHA-1, lowercase hex.
pub fn entered(secret: &str) -> String {
    hex(&Sha1::digest(secret.as_bytes()))
}

/// A pattern's dots (each row × 3 + column, 0 to 8) as the text that's hashed (PatternLockView's `patternToString`).
pub fn pattern_text(dots: &[u8]) -> String {
    dots.iter().map(|d| d.to_string()).collect()
}

fn stretch(entered: &str, salt: &str) -> String {
    let mut out = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(entered.as_bytes(), salt.as_bytes(), ROUNDS, &mut out);
    hex(&out)
}

fn same(a: &str, b: &str) -> bool {
    // the same length, then every byte compared (no early way out)
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Whether [`entered`] opens the lock `stored` (a `p2` hash, or an old plain SHA-1 one).
pub fn matches(entered: &str, stored: &str) -> bool {
    if entered.is_empty() || stored.is_empty() {
        return false;
    }
    match stored.strip_prefix(PREFIX) {
        Some(rest) => match rest.split_once(':') {
            Some((salt, want)) => same(&stretch(entered, salt), want),
            None => false,
        },
        None => same(entered, stored),
    }
}

/// [`entered`] as it's kept for a new lock: `p2` with a new random salt.
pub fn keep(entered: &str) -> String {
    let salt = hex(&crate::keys::random_bytes(16));
    format!("{PREFIX}{salt}:{}", stretch(entered, &salt))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    #[test]
    fn todays_locks_open() {
        let v = load("applock", Writer::Kotlin).unwrap().json;
        let cases = v["cases"].as_array().unwrap();
        assert!(cases.len() >= 6);
        for c in cases {
            let secret = c["secret"].as_str().unwrap();
            let sha1 = c["sha1"].as_str().unwrap();
            assert_eq!(entered(secret), sha1, "{secret}");
            let stored = c["stored"].as_str().unwrap();
            let salt = c["salt"].as_str().unwrap();
            assert_eq!(format!("p2:{salt}:{}", stretch(sha1, salt)), stored);
            assert!(matches(sha1, stored));
            // an old Fossify lock is the SHA-1 itself
            assert!(matches(sha1, sha1));
            assert!(!matches(&entered("not it"), stored));
        }
    }

    #[test]
    fn rubbish_never_opens() {
        assert!(!matches("", ""));
        assert!(!matches(&entered("1234"), "p2:nocolon"));
        assert!(!matches(&entered("1234"), "p2:aa:"));
    }
}
