//! Files sent through Plenty Connect (Plenty Files' `Parcel.kt`): sealed on the sending phone so only the
//! recipient's phones can open them; the server keeps only the sealed bytes and their size.
//!
//! - A new random file key seals the file and its name. It's wrapped for each of the recipient's phones:
//!   length (2) | one-off P-256 key (SPKI) | AES-256-GCM(iv | ciphertext | tag) with key = HKDF-SHA256(ECDH,
//!   salt = one-off SPKI | recipient SPKI, `plenty-parcel-v1 key`), associated data `key`.
//! - The name: the same seal with associated data `name`, base64url.
//! - The file: `PLP1`, then pieces of length (4) | iv (12) | ciphertext | tag, at most 64 KiB of plain text each,
//!   associated data = piece number (8) | 1 if it's the last. A file always ends with a last piece.
//!
//! The inbox key's private half is the phone's own (kept wrapped by the Keystore, `plenty-shell`).
//!
//! ```
//! use plenty_crypto::{keys, parcel};
//! let inbox = keys::new_secret();
//! let spki = keys::spki(&inbox.public_key());
//! let file_key = parcel::new_file_key();
//! let wrapped = parcel::wrap(&file_key, &spki).unwrap();
//! assert_eq!(parcel::unwrap(&wrapped, &inbox, &spki).unwrap().bytes(), file_key.bytes());
//! ```

use std::io::{Read, Write};

use p256::SecretKey;
use sha2::{Digest, Sha256};

use crate::encoding::{b64u, unb64u};
use crate::keys::{
    ecdh, gcm_open, gcm_seal, hkdf32, new_secret, public_from_spki, random_bytes, spki, Key,
};
use crate::CryptoError;

/// Plain text in one piece.
pub const PIECE: usize = 64 * 1024;
/// The longest name a parcel is saved under.
pub const MAX_NAME: usize = 120;
const MAGIC: &[u8] = b"PLP1";
const INFO_KEY: &[u8] = b"plenty-parcel-v1 key";

/// A new random file key.
///
/// ```
/// assert_ne!(plenty_crypto::parcel::new_file_key().bytes(), plenty_crypto::parcel::new_file_key().bytes());
/// ```
pub fn new_file_key() -> Key {
    Key::from_slice(&random_bytes(32)).unwrap_or_else(|_| new_file_key())
}

fn seal_iv_first(key: &Key, plain: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let iv = random_bytes(12);
    Ok([iv.clone(), gcm_seal(key, &iv, plain, aad)?].concat())
}

fn open_iv_first(key: &Key, blob: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if blob.len() < 28 {
        return Err(CryptoError::DoesNotOpen);
    }
    gcm_open(
        key,
        blob.get(..12).unwrap_or(&[]),
        blob.get(12..).unwrap_or(&[]),
        aad,
    )
}

/// Wraps the file key for the phone whose inbox key (SPKI) is `recipient`, with a new one-off key.
pub fn wrap(file_key: &Key, recipient: &[u8]) -> Result<String, CryptoError> {
    wrap_with(&new_secret(), file_key, recipient)
}

/// The same with a given one-off key (for tests).
///
/// ```
/// assert!(plenty_crypto::parcel::wrap_with(&plenty_crypto::keys::new_secret(), &plenty_crypto::parcel::new_file_key(), b"bad").is_err());
/// ```
pub fn wrap_with(
    one_off: &SecretKey,
    file_key: &Key,
    recipient: &[u8],
) -> Result<String, CryptoError> {
    let theirs = public_from_spki(recipient)?;
    let mine = spki(&one_off.public_key());
    let k = hkdf32(
        &ecdh(one_off, &theirs)[..],
        &[&mine[..], recipient].concat(),
        INFO_KEY,
    );
    let sealed = seal_iv_first(&k, file_key.bytes(), b"key")?;
    let n = u16::try_from(mine.len()).map_err(|_| CryptoError::BadKey)?;
    Ok(b64u(&[&n.to_be_bytes()[..], &mine, &sealed].concat()))
}

/// Opens a file key wrapped for this phone (`mine` its inbox key, `my_spki` its public half).
///
/// ```
/// let k = plenty_crypto::keys::new_secret();
/// assert!(plenty_crypto::parcel::unwrap("AAA", &k, &[]).is_err());
/// ```
pub fn unwrap(wrapped: &str, mine: &SecretKey, my_spki: &[u8]) -> Result<Key, CryptoError> {
    let b = unb64u(wrapped)?;
    let n = usize::from(u16::from_be_bytes([
        *b.first().ok_or(CryptoError::DoesNotOpen)?,
        *b.get(1).ok_or(CryptoError::DoesNotOpen)?,
    ]));
    if n == 0 || n > 512 {
        return Err(CryptoError::DoesNotOpen);
    }
    let eph = b.get(2..2 + n).ok_or(CryptoError::DoesNotOpen)?;
    let k = hkdf32(
        &ecdh(mine, &public_from_spki(eph)?)[..],
        &[eph, my_spki].concat(),
        INFO_KEY,
    );
    Key::from_slice(&open_iv_first(&k, b.get(2 + n..).unwrap_or(&[]), b"key")?)
}

/// Seals a file's name.
///
/// ```
/// let k = plenty_crypto::parcel::new_file_key();
/// let s = plenty_crypto::parcel::seal_name(&k, "Holiday photo.jpg").unwrap();
/// assert_eq!(plenty_crypto::parcel::open_name(&k, &s).unwrap(), "Holiday photo.jpg");
/// ```
pub fn seal_name(file_key: &Key, name: &str) -> Result<String, CryptoError> {
    Ok(b64u(&seal_iv_first(file_key, name.as_bytes(), b"name")?))
}

/// Opens a file's name, made safe to save under ([`safe_name`]).
pub fn open_name(file_key: &Key, sealed: &str) -> Result<String, CryptoError> {
    let plain = open_iv_first(file_key, &unb64u(sealed)?, b"name")?;
    Ok(safe_name(&String::from_utf8_lossy(&plain), "File"))
}

/// A name that's safe to save under, whatever the sender's phone said: no folder parts, no control characters,
/// not starting with a dot, not too long (keeping a short ending like `.pdf`). Lengths are counted in UTF-16
/// units, as the Kotlin code counts them.
///
/// ```
/// assert_eq!(plenty_crypto::parcel::safe_name("../../etc/passwd", "File"), "_.._etc_passwd");
/// assert_eq!(plenty_crypto::parcel::safe_name("   ", "File"), "File");
/// ```
pub fn safe_name(name: &str, fallback: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || (c as u32) < 0x20 || c as u32 == 0x7f {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = kotlin_trim(kotlin_trim(&mapped).trim_start_matches('.'));
    if clean.is_empty() {
        return fallback.to_string();
    }
    let units: Vec<u16> = clean.encode_utf16().collect();
    if units.len() <= MAX_NAME {
        return clean.to_string();
    }
    let ext = clean
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| !e.is_empty() && e.encode_utf16().count() <= 10 && *e != clean)
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let keep = MAX_NAME.saturating_sub(ext.encode_utf16().count());
    let head = String::from_utf16_lossy(units.get(..keep).unwrap_or(&units));
    format!("{}{ext}", head.trim_end_matches(kotlin_space))
}

fn kotlin_space(c: char) -> bool {
    c.is_whitespace()
}

fn kotlin_trim(s: &str) -> &str {
    s.trim_matches(kotlin_space)
}

/// How big the sealed file will be, for a file of `size` bytes.
///
/// ```
/// assert_eq!(plenty_crypto::parcel::sealed_size(0), 36);
/// ```
pub fn sealed_size(size: u64) -> u64 {
    let piece = PIECE as u64;
    let pieces = if size == 0 { 1 } else { size.div_ceil(piece) };
    4 + pieces * (4 + 12 + 16) + size
}

fn aad(index: u64, last: bool) -> [u8; 9] {
    let mut a = [0u8; 9];
    a[..8].copy_from_slice(&index.to_be_bytes());
    a[8] = u8::from(last);
    a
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

/// Seals a file a piece at a time into `out`; returns the sealed bytes' SHA-256, base64url (what the server checks
/// the upload against).
///
/// ```
/// let k = plenty_crypto::parcel::new_file_key();
/// let mut sealed = Vec::new();
/// plenty_crypto::parcel::seal_body(&k, &mut &b"hello"[..], &mut sealed).unwrap();
/// let mut back = Vec::new();
/// plenty_crypto::parcel::open_body(&k, &mut &sealed[..], &mut back).unwrap();
/// assert_eq!(back, b"hello");
/// ```
pub fn seal_body(
    file_key: &Key,
    input: &mut impl Read,
    out: &mut impl Write,
) -> Result<String, CryptoError> {
    let mut sha = Sha256::new();
    let mut put = |b: &[u8], out: &mut dyn Write| -> Result<(), CryptoError> {
        sha.update(b);
        out.write_all(b).map_err(|_| CryptoError::TooBig)
    };
    put(MAGIC, out)?;
    let mut buf = vec![0u8; PIECE];
    let mut next = vec![0u8; PIECE];
    let mut have = read_full(input, &mut buf)?;
    let mut index: u64 = 0;
    loop {
        let next_have = if have == PIECE {
            read_full(input, &mut next)?
        } else {
            0
        };
        let last = next_have == 0;
        let sealed = seal_iv_first(file_key, buf.get(..have).unwrap_or(&[]), &aad(index, last))?;
        put(
            &u32::try_from(sealed.len())
                .map_err(|_| CryptoError::TooBig)?
                .to_be_bytes(),
            out,
        )?;
        put(&sealed, out)?;
        if last {
            break;
        }
        std::mem::swap(&mut buf, &mut next);
        have = next_have;
        index += 1;
    }
    Ok(b64u(&sha.finalize()))
}

/// Opens a sealed file into `out`. Anything changed, reordered or cut off doesn't open.
pub fn open_body(
    file_key: &Key,
    input: &mut impl Read,
    out: &mut impl Write,
) -> Result<(), CryptoError> {
    let mut magic = [0u8; 4];
    if read_full(input, &mut magic)? < 4 || magic != MAGIC {
        return Err(CryptoError::NotThisFormat);
    }
    let mut index: u64 = 0;
    loop {
        let mut len = [0u8; 4];
        if read_full(input, &mut len)? < 4 {
            return Err(CryptoError::DoesNotOpen);
        }
        let n = u32::from_be_bytes(len) as usize;
        if !(28..=PIECE + 28).contains(&n) {
            return Err(CryptoError::DoesNotOpen);
        }
        let mut piece = vec![0u8; n];
        if read_full(input, &mut piece)? < n {
            return Err(CryptoError::DoesNotOpen);
        }
        // a piece opens only at its own place, and the "last" mark can't be moved
        if let Ok(plain) = open_iv_first(file_key, &piece, &aad(index, false)) {
            out.write_all(&plain).map_err(|_| CryptoError::TooBig)?;
            index += 1;
            continue;
        }
        let plain = open_iv_first(file_key, &piece, &aad(index, true))?;
        out.write_all(&plain).map_err(|_| CryptoError::TooBig)?;
        let mut more = [0u8; 1];
        if read_full(input, &mut more)? != 0 {
            return Err(CryptoError::DoesNotOpen);
        }
        return Ok(());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::keys::secret_from_pkcs8;
    use plenty_testkit::{load, vectors_dir, Writer};

    #[test]
    fn plenty_files_parcels() {
        let v = load("parcels", Writer::Kotlin).unwrap().json;
        let file_key = Key::from_slice(&unb64u(v["file_key"].as_str().unwrap()).unwrap()).unwrap();
        for w in v["wrapped"].as_array().unwrap() {
            let mine =
                secret_from_pkcs8(&unb64u(w["inbox_pkcs8"].as_str().unwrap()).unwrap()).unwrap();
            let got = unwrap(
                w["wrapped"].as_str().unwrap(),
                &mine,
                &unb64u(w["inbox_spki"].as_str().unwrap()).unwrap(),
            )
            .unwrap();
            assert_eq!(got.bytes(), file_key.bytes());
        }
        for nm in v["names"].as_array().unwrap() {
            assert_eq!(
                open_name(&file_key, nm["sealed"].as_str().unwrap()).unwrap(),
                nm["opens_as"].as_str().unwrap(),
                "{}",
                nm["name"]
            );
        }
        for body in v["bodies"].as_array().unwrap() {
            let sealed = std::fs::read(
                vectors_dir()
                    .join("parcels")
                    .join(body["file_path"].as_str().unwrap()),
            )
            .unwrap();
            let size = body["size"].as_u64().unwrap() as usize;
            let start: usize = body["plain_is"]
                .as_str()
                .unwrap()
                .split("start ")
                .nth(1)
                .unwrap()
                .split(')')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let want: Vec<u8> = (0..size).map(|i| ((i + start) % 251) as u8).collect();
            let mut back = Vec::new();
            open_body(&file_key, &mut &sealed[..], &mut back).unwrap();
            assert_eq!(back, want, "body of {size}");
            assert_eq!(
                sealed_size(size as u64),
                body["sealed_size"].as_u64().unwrap()
            );
            assert_eq!(
                b64u(&crate::encoding::sha256(&sealed)),
                body["sha256"].as_str().unwrap()
            );
            let mut mine = Vec::new();
            let sha = seal_body(&file_key, &mut &want[..], &mut mine).unwrap();
            assert_eq!(mine.len(), sealed.len());
            assert_eq!(sha, b64u(&crate::encoding::sha256(&mine)));
        }
        for s in v["safe_names"].as_array().unwrap() {
            assert_eq!(
                safe_name(s["name"].as_str().unwrap(), "File"),
                s["safe"].as_str().unwrap(),
                "{:?}",
                s["name"]
            );
        }
    }

    #[test]
    fn a_moved_last_mark_or_extra_bytes_do_not_open() {
        let k = new_file_key();
        let mut sealed = Vec::new();
        seal_body(&k, &mut &vec![9u8; PIECE + 5][..], &mut sealed).unwrap();
        let first_piece_end = 4 + 4 + 12 + PIECE + 16;
        assert!(
            open_body(&k, &mut &sealed[..first_piece_end], &mut Vec::new()).is_err(),
            "cut after the first piece"
        );
        let mut extra = sealed.clone();
        extra.push(0);
        assert!(open_body(&k, &mut &extra[..], &mut Vec::new()).is_err());
    }
}
