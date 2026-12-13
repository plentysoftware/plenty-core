//! Password-locked files (the Kotlin `PlentyProtect` and `PlentyChunks`): every Plenty export can be locked, and
//! automatic backups are, with the backup password. Key = PBKDF2-HMAC-SHA256(password, salt, rounds); AES-256-GCM
//! with the header as associated data. Nothing about the password is kept.
//!
//! - `PLNTYLK1` | rounds (4, big-endian) | salt (16) | iv (12) | ciphertext | tag (16): whole, for smaller files.
//! - `PLNTYLK2` | rounds (4) | salt (16) | prefix (7), then pieces of up to 1 MiB, each ciphertext | tag; a piece's
//!   nonce is prefix | piece number (4, big-endian) | 1 if it's the last; a file always ends with a last piece.
//!
//! ```
//! use plenty_crypto::locked::{lock, unlock};
//! let file = lock("bin night kettle reef", b"a note", 10_000).unwrap();
//! assert_eq!(unlock(&file, "bin night kettle reef").unwrap(), b"a note");
//! assert!(unlock(&file, "wrong").is_err());
//! ```

use std::io::{Read, Write};

use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::keys::{gcm_open, gcm_seal, random_bytes, Key};
use crate::CryptoError;

/// The rounds new files are locked with.
pub const ROUNDS: u32 = 600_000;
/// Fewest and most rounds a file may say it has (fewer is weak; more could tie a phone up).
pub const MIN_ROUNDS: u32 = 10_000;
/// See [`MIN_ROUNDS`].
pub const MAX_ROUNDS: u32 = 5_000_000;
/// How much plain text goes in one piece of a `PLNTYLK2` file.
pub const PIECE: usize = 1 << 20;
const MAGIC1: &[u8] = b"PLNTYLK1";
const MAGIC2: &[u8] = b"PLNTYLK2";
const TAG: usize = 16;

/// PBKDF2-HMAC-SHA256 for 32 bytes (also how folder-sync and Mail's keys are made).
///
/// ```
/// assert_eq!(plenty_crypto::locked::password_key("x", &[0; 16], 1).bytes().len(), 32);
/// ```
pub fn password_key(password: &str, salt: &[u8], rounds: u32) -> Key {
    let mut out = Zeroizing::new([0u8; 32]);
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, rounds, &mut out[..]);
    Key::from_array(out)
}

fn header1(rounds: u32, salt: &[u8], iv: &[u8]) -> Vec<u8> {
    [MAGIC1, &rounds.to_be_bytes()[..], salt, iv].concat()
}

/// Locks a file whole (`PLNTYLK1`) with a given salt, IV and rounds (for vectors; use [`lock`] otherwise).
///
/// ```
/// let f = plenty_crypto::locked::lock_with("p", &[1; 16], &[2; 12], 10_000, b"x").unwrap();
/// assert_eq!(&f[..8], b"PLNTYLK1");
/// ```
pub fn lock_with(
    password: &str,
    salt: &[u8],
    iv: &[u8],
    rounds: u32,
    plain: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if salt.len() != 16 || iv.len() != 12 {
        return Err(CryptoError::BadEncoding);
    }
    let header = header1(rounds, salt, iv);
    let sealed = gcm_seal(&password_key(password, salt, rounds), iv, plain, &header)?;
    Ok([header, sealed].concat())
}

/// Locks a file whole with a new salt and IV.
///
/// ```
/// assert!(plenty_crypto::locked::lock("p", b"x", 10_000).is_ok());
/// ```
pub fn lock(password: &str, plain: &[u8], rounds: u32) -> Result<Vec<u8>, CryptoError> {
    lock_with(
        password,
        &random_bytes(16),
        &random_bytes(12),
        rounds,
        plain,
    )
}

fn rounds_ok(r: u32) -> bool {
    (MIN_ROUNDS..=MAX_ROUNDS).contains(&r)
}

fn read_full(input: &mut impl Read, buf: &mut [u8]) -> Result<usize, CryptoError> {
    let mut got = 0;
    while got < buf.len() {
        let Some(rest) = buf.get_mut(got..) else {
            break;
        };
        match input.read(rest) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(CryptoError::DoesNotOpen),
        }
    }
    Ok(got)
}

fn piece_nonce(prefix: &[u8], i: u32, last: bool) -> Vec<u8> {
    [prefix, &i.to_be_bytes()[..], &[u8::from(last)][..]].concat()
}

/// Seals a stream in 1 MiB pieces (the Kotlin `PlentyChunks`): each piece AES-256-GCM with the nonce `prefix` (7)
/// | piece number (4) | 1 if it's the last, and `aad` as associated data. Used by `PLNTYLK2` and folder-sync files.
pub fn seal_pieces(
    key: &Key,
    prefix: &[u8],
    aad: &[u8],
    input: &mut impl Read,
    out: &mut impl Write,
) -> Result<(), CryptoError> {
    let mut buf = vec![0u8; PIECE];
    let mut next = vec![0u8; PIECE];
    let mut n = read_full(input, &mut buf)?;
    let mut i: u32 = 0;
    loop {
        // read the next piece first: that's how the last one is known
        let m = if n < PIECE {
            0
        } else {
            read_full(input, &mut next)?
        };
        let last = m == 0;
        let sealed = gcm_seal(
            key,
            &piece_nonce(prefix, i, last),
            buf.get(..n).unwrap_or(&[]),
            aad,
        )?;
        out.write_all(&sealed).map_err(|_| CryptoError::TooBig)?;
        if last {
            return Ok(());
        }
        std::mem::swap(&mut buf, &mut next);
        n = m;
        i = i.checked_add(1).ok_or(CryptoError::TooBig)?;
    }
}

/// Opens what [seal_pieces] made. Anything changed, reordered or cut off doesn't open.
pub fn open_pieces(
    key: &Key,
    prefix: &[u8],
    aad: &[u8],
    input: &mut impl Read,
    out: &mut impl Write,
) -> Result<(), CryptoError> {
    let mut buf = vec![0u8; PIECE + TAG];
    let mut next = vec![0u8; PIECE + TAG];
    let mut n = read_full(input, &mut buf)?;
    let mut i: u32 = 0;
    loop {
        if n < TAG {
            return Err(CryptoError::DoesNotOpen);
        }
        let m = if n < PIECE + TAG {
            0
        } else {
            read_full(input, &mut next)?
        };
        let last = m == 0;
        let plain = gcm_open(
            key,
            &piece_nonce(prefix, i, last),
            buf.get(..n).unwrap_or(&[]),
            aad,
        )?;
        out.write_all(&plain).map_err(|_| CryptoError::TooBig)?;
        if last {
            return Ok(());
        }
        std::mem::swap(&mut buf, &mut next);
        n = m;
        i = i.checked_add(1).ok_or(CryptoError::TooBig)?;
    }
}

/// Locks a stream a piece at a time (`PLNTYLK2`), for files of any size, with a given salt and nonce prefix.
///
/// ```
/// let mut out = Vec::new();
/// plenty_crypto::locked::lock_stream_with("p", &[1; 16], &[2; 7], 10_000, &mut &b"x"[..], &mut out).unwrap();
/// assert_eq!(plenty_crypto::locked::unlock(&out, "p").unwrap(), b"x");
/// ```
pub fn lock_stream_with(
    password: &str,
    salt: &[u8],
    prefix: &[u8],
    rounds: u32,
    input: &mut impl Read,
    out: &mut impl Write,
) -> Result<(), CryptoError> {
    if salt.len() != 16 || prefix.len() != 7 {
        return Err(CryptoError::BadEncoding);
    }
    let header = [MAGIC2, &rounds.to_be_bytes()[..], salt, prefix].concat();
    let key = password_key(password, salt, rounds);
    out.write_all(&header).map_err(|_| CryptoError::TooBig)?;
    seal_pieces(&key, prefix, &header, input, out)
}

/// Opens a locked file of either kind from a stream into `out`.
///
/// ```
/// let f = plenty_crypto::locked::lock("p", b"x", 10_000).unwrap();
/// let mut out = Vec::new();
/// plenty_crypto::locked::unlock_stream(&mut &f[..], "p", &mut out).unwrap();
/// assert_eq!(out, b"x");
/// ```
pub fn unlock_stream(
    input: &mut impl Read,
    password: &str,
    out: &mut impl Write,
) -> Result<(), CryptoError> {
    let mut magic = [0u8; 8];
    if read_full(input, &mut magic)? < 8 {
        return Err(CryptoError::NotThisFormat);
    }
    if magic == MAGIC1 {
        let mut rest = Vec::new();
        input
            .read_to_end(&mut rest)
            .map_err(|_| CryptoError::DoesNotOpen)?;
        let plain = unlock(&[&magic[..], &rest].concat(), password)?;
        return out.write_all(&plain).map_err(|_| CryptoError::TooBig);
    }
    if magic != MAGIC2 {
        return Err(CryptoError::NotThisFormat);
    }
    let mut rest = [0u8; 4 + 16 + 7];
    if read_full(input, &mut rest)? < rest.len() {
        return Err(CryptoError::DoesNotOpen);
    }
    let rounds = u32::from_be_bytes(
        rest.get(..4)
            .and_then(|b| b.try_into().ok())
            .ok_or(CryptoError::DoesNotOpen)?,
    );
    if !rounds_ok(rounds) {
        return Err(CryptoError::DoesNotOpen);
    }
    let (salt, prefix) = (
        rest.get(4..20).ok_or(CryptoError::DoesNotOpen)?,
        rest.get(20..27).ok_or(CryptoError::DoesNotOpen)?,
    );
    let header = [&magic[..], &rest[..]].concat();
    let key = password_key(password, salt, rounds);
    open_pieces(&key, prefix, &header, input, out)
}

/// Whether `bytes` are a locked file (either form), so an app asks for its password before opening it.
///
/// ```
/// let file = plenty_crypto::locked::lock("bin night kettle reef", b"a note", 10_000).unwrap();
/// assert!(plenty_crypto::locked::is_locked(&file));
/// assert!(!plenty_crypto::locked::is_locked(b"PK\x03\x04"));
/// ```
pub fn is_locked(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC1) || bytes.starts_with(MAGIC2)
}

/// Opens a locked file of either kind held in memory.
///
/// ```
/// assert!(plenty_crypto::locked::unlock(b"PLNTYLK1", "p").is_err());
/// ```
pub fn unlock(bytes: &[u8], password: &str) -> Result<Vec<u8>, CryptoError> {
    if bytes.starts_with(MAGIC2) {
        let mut out = Vec::new();
        unlock_stream(&mut &bytes[..], password, &mut out)?;
        return Ok(out);
    }
    if !bytes.starts_with(MAGIC1) {
        return Err(CryptoError::NotThisFormat);
    }
    let rounds = u32::from_be_bytes(
        bytes
            .get(8..12)
            .and_then(|b| b.try_into().ok())
            .ok_or(CryptoError::DoesNotOpen)?,
    );
    if !rounds_ok(rounds) {
        return Err(CryptoError::DoesNotOpen);
    }
    let (salt, iv) = (
        bytes.get(12..28).ok_or(CryptoError::DoesNotOpen)?,
        bytes.get(28..40).ok_or(CryptoError::DoesNotOpen)?,
    );
    let header = bytes.get(..40).ok_or(CryptoError::DoesNotOpen)?;
    gcm_open(
        &password_key(password, salt, rounds),
        iv,
        bytes.get(40..).unwrap_or(&[]),
        header,
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::encoding::{b64u, unb64u};
    use plenty_testkit::{load, vectors_dir, Writer};

    fn bytes_from(n: usize, start: usize) -> Vec<u8> {
        (0..n).map(|i| ((i + start) % 251) as u8).collect()
    }

    #[test]
    fn the_kotlin_locked_files_open_and_rebuild_exactly() {
        let v = load("sealing", Writer::Kotlin).unwrap().json;
        for f in v["locked_files"].as_array().unwrap() {
            let pw = f["password"].as_str().unwrap();
            let file = match f["file_path"].as_str() {
                Some(p) => std::fs::read(vectors_dir().join("sealing").join(p)).unwrap(),
                None => unb64u(f["file"].as_str().unwrap()).unwrap(),
            };
            let want = match f["plain"].as_str() {
                Some(p) => unb64u(p).unwrap(),
                None => bytes_from(1_200_000, 7),
            };
            assert_eq!(unlock(&file, pw).unwrap(), want, "{}", f["name"]);
            assert!(unlock(&file, "not the password").is_err());
            // with the file's own salt and IV (or prefix), Rust writes exactly the same bytes
            let rounds = u32::from_be_bytes(file[8..12].try_into().unwrap());
            let again = if f["format"] == "PLNTYLK1" {
                lock_with(pw, &file[12..28], &file[28..40], rounds, &want).unwrap()
            } else {
                let mut out = Vec::new();
                lock_stream_with(
                    pw,
                    &file[12..28],
                    &file[28..35],
                    rounds,
                    &mut &want[..],
                    &mut out,
                )
                .unwrap();
                out
            };
            assert_eq!(again, file, "rebuild {}", f["name"]);
        }
        for k in v["password_keys"].as_array().unwrap() {
            let key = password_key(
                k["password"].as_str().unwrap(),
                &unb64u(k["salt"].as_str().unwrap()).unwrap(),
                k["rounds"].as_u64().unwrap() as u32,
            );
            assert_eq!(b64u(key.bytes()), k["key"].as_str().unwrap());
        }
    }

    #[test]
    fn cut_short_or_changed_pieces_do_not_open() {
        let mut out = Vec::new();
        lock_stream_with(
            "p",
            &[1; 16],
            &[2; 7],
            10_000,
            &mut &bytes_from(PIECE + 10, 0)[..],
            &mut out,
        )
        .unwrap();
        assert!(unlock(&out[..out.len() - 5], "p").is_err());
        assert!(
            unlock(&out[..35 + PIECE + TAG], "p").is_err(),
            "the first piece alone isn't the last"
        );
        let mut changed = out.clone();
        changed[100] ^= 1;
        assert!(unlock(&changed, "p").is_err());
        let mut weak = lock("p", b"x", 10_000).unwrap();
        weak[8..12].copy_from_slice(&5u32.to_be_bytes());
        assert!(unlock(&weak, "p").is_err(), "too few rounds is refused");
    }
}
