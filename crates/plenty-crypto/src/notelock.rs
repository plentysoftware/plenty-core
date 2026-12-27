//! Plenty Notes' locked notes, exactly as Plenty Notes 0.20.4 writes them (its `NoteLock`), so a note locked on an
//! old phone opens here and one locked here opens on an old phone.
//!
//! - **The note's file** keeps its name. Inside: a notice for anyone opening it elsewhere, an empty line, then
//!   `<!-- plenty-lock v1 <rounds> <salt> <iv> <sealed> -->` and a new line. Each part is base64url without padding;
//!   `sealed` is the UTF-8 text through AES-256-GCM (`ciphertext | tag`) with the associated data
//!   `plenty-notes-lock-v1`.
//! - **The key** is PBKDF2-HMAC-SHA256 of the password (as UTF-8, as Java's PBKDF2 takes a password's characters),
//!   with a 16-byte salt of the note's own: 600,000 rounds for new locks; 100,000 to 5,000,000 are accepted, so a
//!   note from someone else can't tie the phone up.
//! - **Photos and files in a locked note** are `PNLOCK1` | iv (12) | `ciphertext | tag`, sealed with the note's key
//!   and `PNLOCK1` as the associated data.
//!
//! Vectors: `vectors/notelock/kotlin.json`, written by 0.20.4's own `NoteLock.kt` (`tools/make-vectors/kotlin-notelock`).
//!
//! ```
//! use plenty_crypto::notelock::{key_with, key_for, seal, open, is_locked};
//! let key = key_with("correct horse", &[7; 16], 100_000);
//! let locked = seal("# Bank\nring them", &key, "Locked.").unwrap();
//! assert!(is_locked(&locked));
//! assert!(!locked.contains("Bank"));
//! let again = key_for(&locked, "correct horse").unwrap();
//! assert_eq!(open(&locked, &again).unwrap(), "# Bank\nring them");
//! assert!(key_for(&locked, "wrong horse").is_err());
//! ```

use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::encoding::{b64u, same, unb64u};
use crate::keys::{gcm_open, gcm_seal, random_bytes, Key};
use crate::CryptoError;

/// The rounds new locks take.
pub const ROUNDS: u32 = 600_000;
/// Fewest rounds a locked note may say it has.
pub const MIN_ROUNDS: u32 = 100_000;
/// Most rounds a locked note may say it has.
pub const MAX_ROUNDS: u32 = 5_000_000;
/// The shortest password a note can be newly locked with: 8, the family rule for any password that seals data
/// (Plenty Core 0.35.0; the Standard 5.0.1). A note locked earlier with a shorter one (the Kotlin apps took 6) still
/// opens with it.
pub const MIN_LENGTH: usize = 8;
/// The associated data of a note's sealed text.
pub const AAD: &[u8] = b"plenty-notes-lock-v1";
/// What a sealed photo or file starts with (and its associated data).
pub const FILE_MAGIC: &[u8] = b"PNLOCK1";

const START: &str = "<!-- plenty-lock v1 ";

/// A key made from a note's password and salt: kept (in memory only) while the note is open, so saving doesn't ask
/// again. Wipes itself when dropped.
#[derive(Clone)]
pub struct NoteKey {
    salt: Vec<u8>,
    rounds: u32,
    key: Key,
}

impl std::fmt::Debug for NoteKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NoteKey(…)")
    }
}

impl NoteKey {
    /// The note's salt.
    pub fn salt(&self) -> &[u8] {
        &self.salt
    }

    /// The rounds it was made with.
    pub fn rounds(&self) -> u32 {
        self.rounds
    }
}

fn derive(password: &str, salt: &[u8], rounds: u32) -> Key {
    let mut out = Zeroizing::new([0u8; 32]);
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, rounds, &mut out[..]);
    Key::from_array(out)
}

/// A new key for locking a note: a fresh 16-byte salt and 600,000 rounds. Slow on purpose (about a second on a
/// phone): call it off the screen's thread.
pub fn new_key(password: &str) -> NoteKey {
    key_with(password, &random_bytes(16), ROUNDS)
}

/// The key from a password, salt and rounds (tests, and a note whose salt is known).
pub fn key_with(password: &str, salt: &[u8], rounds: u32) -> NoteKey {
    NoteKey {
        salt: salt.to_vec(),
        rounds,
        key: derive(password, salt, rounds),
    }
}

/// The four parts of a locked note's line.
struct Parts {
    rounds: u32,
    salt: Vec<u8>,
    iv: Vec<u8>,
    sealed: Vec<u8>,
}

fn is_b64u(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Reads a lock line starting right after `START` in `rest`: `\d{1,8} [b64]{16,64} [b64]{16} [b64]+ -->`, as 0.20.4's
/// pattern. The parts as text.
fn fields(rest: &str) -> Option<[&str; 4]> {
    let mut it = rest.splitn(5, ' ');
    let rounds = it.next()?;
    let salt = it.next()?;
    let iv = it.next()?;
    let sealed = it.next()?;
    let end = it.next()?;
    let ok = (1..=8).contains(&rounds.len())
        && rounds.chars().all(|c| c.is_ascii_digit())
        && (16..=64).contains(&salt.len())
        && salt.chars().all(is_b64u)
        && iv.len() == 16
        && iv.chars().all(is_b64u)
        && !sealed.is_empty()
        && sealed.chars().all(is_b64u)
        && end.starts_with("-->");
    ok.then_some([rounds, salt, iv, sealed])
}

/// The first lock line in the text, as text.
fn find(text: &str) -> Option<[&str; 4]> {
    let mut from = 0;
    while let Some(at) = text.get(from..).and_then(|t| t.find(START)) {
        let begin = from + at + START.len();
        if let Some(f) = text.get(begin..).and_then(fields) {
            return Some(f);
        }
        from = begin;
    }
    None
}

fn parts(text: &str) -> Result<Parts, CryptoError> {
    let [rounds, salt, iv, sealed] = find(text).ok_or(CryptoError::NotThisFormat)?;
    Ok(Parts {
        rounds: rounds.parse().map_err(|_| CryptoError::NotThisFormat)?,
        salt: unb64u(salt)?,
        iv: unb64u(iv)?,
        sealed: unb64u(sealed)?,
    })
}

/// Whether a note's text is locked (it holds a lock line anywhere, as 0.20.4 asks).
pub fn is_locked(text: &str) -> bool {
    find(text).is_some()
}

/// The rounds a locked note says it has (None when it isn't locked).
pub fn rounds_of(text: &str) -> Option<u32> {
    find(text).and_then(|[r, ..]| r.parse().ok())
}

/// The key that opens a locked note, from its password. Slow on purpose: off the screen's thread.
///
/// Errors: [`CryptoError::NotThisFormat`] when it isn't locked; [`CryptoError::DoesNotOpen`] for the wrong password,
/// a changed note, or rounds outside 100,000 to 5,000,000.
pub fn key_for(locked: &str, password: &str) -> Result<NoteKey, CryptoError> {
    let p = parts(locked)?;
    if !(MIN_ROUNDS..=MAX_ROUNDS).contains(&p.rounds) {
        return Err(CryptoError::DoesNotOpen);
    }
    let key = key_with(password, &p.salt, p.rounds);
    open(locked, &key)?;
    Ok(key)
}

/// The note's text sealed with the key: the notice (trimmed), an empty line, the lock line and a new line. Each
/// seal has a new IV, so saving the same text twice looks different.
pub fn seal(text: &str, key: &NoteKey, notice: &str) -> Result<String, CryptoError> {
    seal_with_iv(text, key, notice, &random_bytes(12))
}

/// [`seal`] with a given IV (tests only need this; a real seal always takes a fresh one).
pub fn seal_with_iv(
    text: &str,
    key: &NoteKey,
    notice: &str,
    iv: &[u8],
) -> Result<String, CryptoError> {
    let sealed = gcm_seal(&key.key, iv, text.as_bytes(), AAD)?;
    Ok(format!(
        "{}\n\n{START}{} {} {} {} -->\n",
        notice.trim(),
        key.rounds,
        b64u(&key.salt),
        b64u(iv),
        b64u(&sealed)
    ))
}

/// The note's text, opened with its key. [`CryptoError::DoesNotOpen`] when the key doesn't fit (another salt, the
/// wrong password) or the note was changed. Text that isn't UTF-8 is read as Java reads it (bad bytes become �).
pub fn open(locked: &str, key: &NoteKey) -> Result<String, CryptoError> {
    let p = parts(locked)?;
    if !same(&p.salt, &key.salt) {
        return Err(CryptoError::DoesNotOpen);
    }
    let plain = gcm_open(&key.key, &p.iv, &p.sealed, AAD)?;
    Ok(String::from_utf8_lossy(&plain).into_owned())
}

/// A photo or file in a locked note, sealed with the note's key.
pub fn seal_bytes(bytes: &[u8], key: &NoteKey) -> Result<Vec<u8>, CryptoError> {
    let iv = random_bytes(12);
    let sealed = gcm_seal(&key.key, &iv, bytes, FILE_MAGIC)?;
    let mut out = Vec::with_capacity(FILE_MAGIC.len() + 12 + sealed.len());
    out.extend_from_slice(FILE_MAGIC);
    out.extend_from_slice(&iv);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Whether a file is sealed: `PNLOCK1` at the start and longer than its header and tag (0.20.4's rule: so an empty
/// file sealed, exactly 35 bytes, isn't taken as sealed, and reads back as those bytes).
pub fn is_sealed_bytes(bytes: &[u8]) -> bool {
    bytes.len() > FILE_MAGIC.len() + 12 + 16 && bytes.starts_with(FILE_MAGIC)
}

/// A photo or file opened with the note's key; one that isn't sealed comes back as it is.
pub fn open_bytes(bytes: &[u8], key: &NoteKey) -> Result<Vec<u8>, CryptoError> {
    if !is_sealed_bytes(bytes) {
        return Ok(bytes.to_vec());
    }
    let iv = bytes
        .get(FILE_MAGIC.len()..FILE_MAGIC.len() + 12)
        .ok_or(CryptoError::DoesNotOpen)?;
    let sealed = bytes
        .get(FILE_MAGIC.len() + 12..)
        .ok_or(CryptoError::DoesNotOpen)?;
    gcm_open(&key.key, iv, sealed, FILE_MAGIC)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_testkit::{load, Writer};

    fn s(v: &serde_json::Value, k: &str) -> String {
        v[k].as_str().unwrap().to_string()
    }

    #[test]
    fn notes_locked_by_0_20_4_open_here() {
        let f = load("notelock", Writer::Kotlin).unwrap();
        let notes = f.json["notes"].as_array().unwrap();
        assert_eq!(notes.len(), 5);
        let notice = s(&f.json, "notice");
        for n in notes {
            let (password, text, locked) = (s(n, "password"), s(n, "text"), s(n, "locked"));
            assert!(is_locked(&locked));
            assert!(locked.starts_with(&notice));
            assert_eq!(rounds_of(&locked), n["rounds"].as_u64().map(|r| r as u32));
            let key = key_for(&locked, &password).unwrap();
            assert_eq!(key.salt(), unb64u(&s(n, "salt")).unwrap());
            assert_eq!(open(&locked, &key).unwrap(), text);
            assert_eq!(
                key_for(&locked, &format!("{password}x")).unwrap_err(),
                CryptoError::DoesNotOpen
            );
            // sealed here with the same key, the line reads as 0.20.4's pattern and opens again
            let mine = seal(&text, &key, &notice).unwrap();
            assert!(mine.starts_with(&format!("{notice}\n\n<!-- plenty-lock v1 ")));
            assert!(mine.ends_with(" -->\n"));
            assert_eq!(
                open(&mine, &key_for(&mine, &password).unwrap()).unwrap(),
                text
            );
        }
    }

    #[test]
    fn the_same_iv_and_key_seal_exactly_as_0_20_4() {
        // GCM with a given key and IV is fixed: taking 0.20.4's IV, our line must be the same, byte for byte
        let f = load("notelock", Writer::Kotlin).unwrap();
        let n = &f.json["notes"][0];
        let locked = s(n, "locked");
        let key = key_for(&locked, &s(n, "password")).unwrap();
        let [_, _, iv, _] = find(&locked).unwrap();
        let again = seal_with_iv(
            &s(n, "text"),
            &key,
            &s(&f.json, "notice"),
            &unb64u(iv).unwrap(),
        )
        .unwrap();
        assert_eq!(again, locked);
    }

    #[test]
    fn files_sealed_by_0_20_4_open_here() {
        let f = load("notelock", Writer::Kotlin).unwrap();
        let key = key_with(
            "correct horse",
            &unb64u(&s(&f.json, "file_salt")).unwrap(),
            100_000,
        );
        for c in f.json["files"].as_array().unwrap() {
            let sealed = unb64u(&s(c, "sealed")).unwrap();
            assert_eq!(is_sealed_bytes(&sealed), c["is_sealed"].as_bool().unwrap());
            assert_eq!(
                open_bytes(&sealed, &key).unwrap(),
                unb64u(&s(c, "opens_to")).unwrap()
            );
            let bytes = unb64u(&s(c, "bytes")).unwrap();
            if !bytes.is_empty() {
                let mine = seal_bytes(&bytes, &key).unwrap();
                assert!(mine.starts_with(FILE_MAGIC));
                assert_eq!(open_bytes(&mine, &key).unwrap(), bytes);
            }
            // a file that isn't sealed comes back as it is
            assert_eq!(open_bytes(&bytes, &key).unwrap(), bytes);
        }
    }

    #[test]
    fn what_looks_locked_is_what_0_20_4_says() {
        let f = load("notelock", Writer::Kotlin).unwrap();
        for c in f.json["looks_locked"].as_array().unwrap() {
            assert_eq!(
                is_locked(&s(c, "text")),
                c["locked"].as_bool().unwrap(),
                "{}",
                s(c, "text")
            );
        }
    }

    #[test]
    fn a_changed_note_or_a_silly_number_of_rounds_is_refused() {
        let key = key_with("password1", &[1; 16], 100_000);
        let locked = seal("secret", &key, "Locked").unwrap();
        let [_, _, _, sealed] = find(&locked).unwrap();
        let mut flipped: Vec<char> = sealed.chars().collect();
        flipped[3] = if flipped[3] == 'A' { 'B' } else { 'A' };
        let changed = locked.replace(sealed, &flipped.into_iter().collect::<String>());
        assert_eq!(open(&changed, &key).unwrap_err(), CryptoError::DoesNotOpen);
        let silly = locked.replace("v1 100000", "v1 99999999");
        assert_eq!(
            key_for(&silly, "password1").unwrap_err(),
            CryptoError::DoesNotOpen
        );
        let few = locked.replace("v1 100000", "v1 99999");
        assert_eq!(
            key_for(&few, "password1").unwrap_err(),
            CryptoError::DoesNotOpen
        );
        assert_eq!(
            key_for("plain", "password1").unwrap_err(),
            CryptoError::NotThisFormat
        );
        // another note's key (another salt) never opens it
        let other = key_with("password1", &[2; 16], 100_000);
        assert_eq!(open(&locked, &other).unwrap_err(), CryptoError::DoesNotOpen);
        // each seal looks different but opens the same
        assert_ne!(
            seal("same", &key, "L").unwrap(),
            seal("same", &key, "L").unwrap()
        );
    }
}
