//! Is this app genuine? (always there, in About): the app's signing certificate against the Plenty app key's, the
//! same check the Plenty Apps F-Droid repo makes before publishing (`plenty-fdroid`'s `repo.yml`). The shell gives the
//! SHA-256 of each certificate the app is signed with (`signer::digests`); this decides.
//!
//! ```
//! use plenty_privacy::genuine::{verdict, Genuine, PLENTY_APP_KEY};
//! assert_eq!(verdict(&[PLENTY_APP_KEY]), Genuine::Yes);
//! assert_eq!(verdict(&[[7; 32]]), Genuine::NotOurs);
//! assert_eq!(verdict(&[]), Genuine::Unknown);
//! ```

/// The SHA-256 of the Plenty app key's certificate (`1A:5E:…:D8:3B`).
pub const PLENTY_APP_KEY: [u8; 32] = [
    0x1a, 0x5e, 0x1a, 0x45, 0xd5, 0xa3, 0x11, 0xf2, 0x80, 0x6e, 0x65, 0xd2, 0x73, 0xce, 0xd9, 0x68,
    0xae, 0xa7, 0x37, 0xf7, 0xd7, 0x0c, 0x9c, 0x5c, 0x8e, 0xb4, 0xbf, 0xe6, 0x2a, 0x45, 0xd8, 0x3b,
];

/// What About says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genuine {
    /// Signed with the Plenty app key alone: this is Plenty Software's own build.
    Yes,
    /// Signed with another key (a test build, someone else's build, or a changed copy).
    NotOurs,
    /// The phone didn't say how it's signed.
    Unknown,
}

/// The answer for the certificates' digests: Yes only when the Plenty app key is the one and only signer.
pub fn verdict(digests: &[[u8; 32]]) -> Genuine {
    match digests {
        [] => Genuine::Unknown,
        [one] if *one == PLENTY_APP_KEY => Genuine::Yes,
        _ => Genuine::NotOurs,
    }
}

/// A digest as people see it in F-Droid and `apksigner`: upper-case pairs joined by colons.
///
/// ```
/// let s = plenty_privacy::genuine::colons(&plenty_privacy::genuine::PLENTY_APP_KEY);
/// assert!(s.starts_with("1A:5E:1A:45") && s.ends_with("D8:3B"));
/// ```
pub fn colons(digest: &[u8]) -> String {
    digest
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// The SHA-256 of a certificate's bytes (for a shell that gives the certificate rather than its digest).
pub fn digest_of(certificate: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(certificate).into()
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_key_matches_the_fdroid_repos_check() {
        let hex: String = PLENTY_APP_KEY.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b"
        );
    }

    #[test]
    fn a_second_signer_isnt_ours() {
        assert_eq!(verdict(&[PLENTY_APP_KEY, [1; 32]]), Genuine::NotOurs);
    }
}
