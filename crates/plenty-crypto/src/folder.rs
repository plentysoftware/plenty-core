//! Folder-sync files (the Kotlin `SyncFolderFile`): each phone writes its own `<app>-<phone>.plentysync` in a
//! shared folder and reads the others'.
//!
//! - Locked (the default): `PLSF` | 1 | 1 | rounds (4) | salt (16) | nonce (12) | AES-256-GCM(gzip(JSON)) | tag,
//!   the 26-byte header as associated data; key = PBKDF2-HMAC-SHA256(password, salt, rounds).
//! - Not locked (only if the person turns locking off): `PLSF` | 1 | 0 | gzip(JSON).
//!
//! The gzip bytes differ between libraries, so files are compared by the JSON inside, not byte for byte.
//!
//! ```
//! use plenty_crypto::folder::{encode, decode, Lock};
//! let key = plenty_crypto::locked::password_key("p", &[1; 16], 10_000);
//! let file = encode(br#"{"v":1}"#, Some(Lock { key: &key, salt: &[1; 16], rounds: 10_000 })).unwrap();
//! assert_eq!(decode(&file, |_, _| Some(key.clone()), false).unwrap(), br#"{"v":1}"#);
//! ```

use std::io::{Read, Write};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

use crate::keys::{gcm_open, gcm_seal, random_bytes, Key};
use crate::CryptoError;

/// The end of every folder-sync file's name.
pub const SUFFIX: &str = ".plentysync";
/// The biggest file read.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// The most rounds a file may ask for.
pub const MAX_ROUNDS: u32 = 5_000_000;
/// The biggest JSON inside, once unpacked.
const MAX_PLAIN: u64 = 256 * 1024 * 1024;
const MAGIC: &[u8] = b"PLSF";
const VERSION: u8 = 1;

/// How a file is locked: the key, its salt and rounds.
#[derive(Clone, Copy)]
pub struct Lock<'a> {
    /// The key from the password.
    pub key: &'a Key,
    /// The salt it was made with (16 bytes).
    pub salt: &'a [u8],
    /// The rounds it was made with.
    pub rounds: u32,
}

/// `<app>-<phone>.plentysync`.
///
/// ```
/// assert_eq!(plenty_crypto::folder::file_name("notes", "TestPhone001"), "notes-TestPhone001.plentysync");
/// ```
pub fn file_name(app: &str, phone: &str) -> String {
    format!("{app}-{phone}{SUFFIX}")
}

/// The phone a file name is for, if it's this app's: the phone part must be 8 to 40 of A-Z a-z 0-9 _ -.
///
/// ```
/// assert_eq!(plenty_crypto::folder::phone_of("notes", "notes-TestPhone001.plentysync"), Some("TestPhone001"));
/// assert_eq!(plenty_crypto::folder::phone_of("notes", "todo-TestPhone001.plentysync"), None);
/// ```
pub fn phone_of<'a>(app: &str, name: &'a str) -> Option<&'a str> {
    let phone = name
        .strip_prefix(app)?
        .strip_prefix('-')?
        .strip_suffix(SUFFIX)?;
    let ok = (8..=40).contains(&phone.len())
        && phone
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    ok.then_some(phone)
}

fn gzip(bytes: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(bytes).map_err(|_| CryptoError::TooBig)?;
    e.finish().map_err(|_| CryptoError::TooBig)
}

/// Unpacks gzip, refusing anything that unpacks to more than `max` bytes.
pub(crate) fn gunzip(bytes: &[u8], max: u64) -> Result<Vec<u8>, CryptoError> {
    let mut out = Vec::new();
    GzDecoder::new(bytes)
        .take(max + 1)
        .read_to_end(&mut out)
        .map_err(|_| CryptoError::DoesNotOpen)?;
    if out.len() as u64 > max {
        return Err(CryptoError::TooBig);
    }
    Ok(out)
}

/// Writes a folder-sync file around the JSON: locked with `lock`, or not locked with `None`.
///
/// ```
/// let file = plenty_crypto::folder::encode(b"{}", None).unwrap();
/// assert_eq!(&file[..6], b"PLSF\x01\x00");
/// ```
pub fn encode(json: &[u8], lock: Option<Lock<'_>>) -> Result<Vec<u8>, CryptoError> {
    let packed = gzip(json)?;
    let Some(l) = lock else {
        return Ok([MAGIC, &[VERSION, 0][..], &packed].concat());
    };
    if l.salt.len() != 16 {
        return Err(CryptoError::BadEncoding);
    }
    let header = [
        MAGIC,
        &[VERSION, 1][..],
        &l.rounds.to_be_bytes()[..],
        l.salt,
    ]
    .concat();
    let nonce = random_bytes(12);
    let sealed = gcm_seal(l.key, &nonce, &packed, &header)?;
    Ok([header, nonce, sealed].concat())
}

/// Whether a file is locked, with its salt and rounds; `None` if it isn't a folder-sync file.
///
/// ```
/// assert_eq!(plenty_crypto::folder::header(b"nope"), None);
/// ```
pub fn header(bytes: &[u8]) -> Option<(bool, Vec<u8>, u32)> {
    if bytes.get(..4)? != MAGIC || *bytes.get(4)? != VERSION {
        return None;
    }
    match bytes.get(5)? {
        0 => Some((false, Vec::new(), 0)),
        1 => {
            if bytes.len() < 4 + 2 + 4 + 16 + 28 {
                return None;
            }
            let rounds = u32::from_be_bytes(bytes.get(6..10)?.try_into().ok()?);
            (1..=MAX_ROUNDS)
                .contains(&rounds)
                .then(|| Some((true, bytes.get(10..26)?.to_vec(), rounds)))
                .flatten()
        }
        _ => None,
    }
}

/// Reads a folder-sync file: the JSON inside. `key_for(salt, rounds)` makes the key for a locked file (or `None`
/// if there's no password); `allow_plain` says whether an unlocked file is taken.
///
/// ```
/// assert!(plenty_crypto::folder::decode(b"PLSF\x01\x00", |_, _| None, false).is_err());
/// ```
pub fn decode(
    bytes: &[u8],
    key_for: impl Fn(&[u8], u32) -> Option<Key>,
    allow_plain: bool,
) -> Result<Vec<u8>, CryptoError> {
    if bytes.len() > MAX_BYTES {
        return Err(CryptoError::TooBig);
    }
    let (locked, salt, rounds) = header(bytes).ok_or(CryptoError::NotThisFormat)?;
    if !locked {
        if !allow_plain {
            return Err(CryptoError::DoesNotOpen);
        }
        return gunzip(bytes.get(6..).unwrap_or(&[]), MAX_PLAIN);
    }
    let key = key_for(&salt, rounds).ok_or(CryptoError::DoesNotOpen)?;
    let head = bytes.get(..26).ok_or(CryptoError::DoesNotOpen)?;
    let nonce = bytes.get(26..38).ok_or(CryptoError::DoesNotOpen)?;
    let packed = gcm_open(&key, nonce, bytes.get(38..).unwrap_or(&[]), head)?;
    gunzip(&packed, MAX_PLAIN)
}

/// The folder the records' files go in, next to the sync files: `<app>-files`.
pub fn files_folder(app: &str) -> String {
    format!("{app}-files")
}

/// The end of a file's name in the files folder.
pub const FILE_SUFFIX: &str = ".plentyfile";

/// A file's name in the files folder.
pub fn blob_name(hash: &str) -> String {
    format!("{hash}{FILE_SUFFIX}")
}

/// The hash a file in the files folder is for, or `None`.
///
/// ```
/// let h = "A".repeat(43);
/// assert_eq!(plenty_crypto::folder::hash_of(&plenty_crypto::folder::blob_name(&h)), Some(h.as_str()));
/// ```
pub fn hash_of(name: &str) -> Option<&str> {
    name.strip_suffix(FILE_SUFFIX).filter(|h| {
        h.len() == 43
            && h.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

/// One file into the files folder, a piece at a time: `PLSF` | 1 | 2 | rounds (4) | salt (16) | nonce start (7) |
/// pieces, with the header and the file's hash as associated data. Not locked: `PLSF` | 1 | 3 | the file.
pub fn seal_blob(
    input: &mut impl std::io::Read,
    out: &mut impl std::io::Write,
    hash: &str,
    lock: Option<Lock<'_>>,
) -> Result<(), CryptoError> {
    let Some(lock) = lock else {
        out.write_all(&[MAGIC, &[VERSION, 3][..]].concat())
            .map_err(|_| CryptoError::TooBig)?;
        std::io::copy(input, out).map_err(|_| CryptoError::TooBig)?;
        return Ok(());
    };
    if lock.salt.len() != 16 {
        return Err(CryptoError::BadEncoding);
    }
    let prefix = crate::keys::random_bytes(7);
    let header = [
        MAGIC,
        &[VERSION, 2][..],
        &lock.rounds.to_be_bytes()[..],
        lock.salt,
        &prefix,
    ]
    .concat();
    out.write_all(&header).map_err(|_| CryptoError::TooBig)?;
    crate::locked::seal_pieces(
        lock.key,
        &prefix,
        &[&header[..], hash.as_bytes()].concat(),
        input,
        out,
    )
}

/// Opens a file from the files folder into `out` (at most `max` bytes). `NotThisFormat` if it isn't one;
/// `DoesNotOpen` if the password is wrong, it's damaged, or it isn't locked and `allow_plain` is false.
pub fn open_blob(
    input: &mut impl std::io::Read,
    out: &mut impl std::io::Write,
    hash: &str,
    key_for: impl Fn(&[u8], u32) -> Option<Key>,
    allow_plain: bool,
    max: u64,
) -> Result<(), CryptoError> {
    let mut head = [0u8; 6];
    input
        .read_exact(&mut head)
        .map_err(|_| CryptoError::NotThisFormat)?;
    if head.get(..4) != Some(MAGIC) || head.get(4) != Some(&VERSION) {
        return Err(CryptoError::NotThisFormat);
    }
    let mut limited = Limited { out, left: max };
    match head.get(5) {
        Some(3) => {
            if !allow_plain {
                return Err(CryptoError::DoesNotOpen);
            }
            std::io::copy(input, &mut limited).map_err(|_| CryptoError::TooBig)?;
            Ok(())
        }
        Some(2) => {
            let mut rest = [0u8; 4 + 16 + 7];
            input
                .read_exact(&mut rest)
                .map_err(|_| CryptoError::NotThisFormat)?;
            let rounds = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]);
            if !(1..=MAX_ROUNDS).contains(&rounds) {
                return Err(CryptoError::NotThisFormat);
            }
            let (salt, prefix) = (
                rest.get(4..20).unwrap_or(&[]),
                rest.get(20..).unwrap_or(&[]),
            );
            let key = key_for(salt, rounds).ok_or(CryptoError::DoesNotOpen)?;
            let aad = [&head[..], &rest[..], hash.as_bytes()].concat();
            crate::locked::open_pieces(&key, prefix, &aad, input, &mut limited)
        }
        _ => Err(CryptoError::NotThisFormat),
    }
}

struct Limited<'a, W: std::io::Write> {
    out: &'a mut W,
    left: u64,
}

impl<W: std::io::Write> std::io::Write for Limited<'_, W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.len() as u64 > self.left {
            return Err(std::io::Error::other("That file is too big."));
        }
        self.left -= b.len() as u64;
        self.out.write_all(b)?;
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::encoding::{b64u, unb64u};
    use crate::locked::password_key;
    use plenty_testkit::{load, Writer};

    #[test]
    fn the_kotlin_folder_files_open_to_the_same_json() {
        let v = load("sealing", Writer::Kotlin).unwrap().json;
        let f = &v["folder_file"];
        let pw = f["password"].as_str().unwrap().to_string();
        let key = password_key(
            &pw,
            &unb64u(f["salt"].as_str().unwrap()).unwrap(),
            f["rounds"].as_u64().unwrap() as u32,
        );
        assert_eq!(b64u(key.bytes()), f["key"].as_str().unwrap());
        let want = f["json"].clone();
        let locked = unb64u(f["locked_file"].as_str().unwrap()).unwrap();
        let opened = decode(
            &locked,
            |salt, rounds| Some(password_key(&pw, salt, rounds)),
            false,
        )
        .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&opened).unwrap(),
            want
        );
        assert!(decode(
            &locked,
            |salt, rounds| Some(password_key("wrong", salt, rounds)),
            false
        )
        .is_err());
        let plain = unb64u(f["plain_file"].as_str().unwrap()).unwrap();
        assert!(
            decode(&plain, |_, _| None, false).is_err(),
            "unlocked files only when allowed"
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(
                &decode(&plain, |_, _| None, true).unwrap()
            )
            .unwrap(),
            want
        );
        // what Rust writes, the Kotlin rules read back (header, then the same JSON)
        let mine = encode(
            &serde_json::to_vec(&want).unwrap(),
            Some(Lock {
                key: &key,
                salt: &unb64u(f["salt"].as_str().unwrap()).unwrap(),
                rounds: f["rounds"].as_u64().unwrap() as u32,
            }),
        )
        .unwrap();
        assert_eq!(&mine[..26], &locked[..26]);
        for n in f["file_names"].as_array().unwrap() {
            assert_eq!(
                phone_of("notes", n["name"].as_str().unwrap()),
                n["phone_for_notes"].as_str(),
                "{}",
                n["name"]
            );
        }
        assert_eq!(
            file_name("notes", "TestPhone001"),
            f["file_name"].as_str().unwrap()
        );
    }

    #[test]
    fn a_gzip_bomb_is_refused() {
        let huge = gzip(&vec![0u8; 1 << 20]).unwrap();
        assert!(gunzip(&huge, 1000).is_err());
    }
}
