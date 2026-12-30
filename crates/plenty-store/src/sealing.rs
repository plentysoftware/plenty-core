//! Lock the data on this phone, the whole of it (Plenty Core 0.35.2; feature C4, outside review SEC-05): the
//! database file encrypted whole with SQLCipher under the app's data key, and the files kept by hash and their
//! thumbnails sealed under the same key. Records' data has been sealed one by one since 0.35.0; this hides the
//! rest: record names, dates, sync records, the files.
//!
//! - **The database:** a plain file is copied into an encrypted one (`sqlcipher_export`), and back when the lock goes
//!   off. The copy is made beside the old file and swapped in only when it's whole, so a phone that stops part-way
//!   keeps the old file and starts again next time ([`settle`]). The old file is overwritten with zeros before it's
//!   removed. On flash storage that can't promise every old block is gone; Android's own file encryption covers
//!   those.
//! - **Files:** `PSF1`, an 8-byte random prefix, then the file in 64 KiB pieces, each AES-256-GCM with its number and
//!   whether it's the last in the additional data, so a piece moved, dropped or cut off doesn't open.
//! - **Thumbnails:** `PST1` and one [`plenty_crypto::atrest`] blob tied to the thumbnail's name.
//!
//! ```
//! use plenty_crypto::keys::Key;
//! use plenty_store::sealing::{seal_stream, SealedReader};
//! use std::io::Read;
//! let k = Key::from_slice(&[5; 32]).unwrap();
//! let mut sealed = Vec::new();
//! seal_stream(&k, "photo-1", &mut &b"Grandma's garden"[..], &mut sealed).unwrap();
//! assert!(!sealed.windows(7).any(|w| w == b"Grandma"));
//! let mut back = String::new();
//! SealedReader::new(&sealed[..], k, "photo-1").unwrap().read_to_string(&mut back).unwrap();
//! assert_eq!(back, "Grandma's garden");
//! ```

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use plenty_crypto::atrest;
use plenty_crypto::keys::{gcm_open, gcm_seal, random_bytes, Key};

/// The first bytes of a plain SQLite file.
const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";
/// The first bytes of a sealed kept file.
pub const FILE_MAGIC: &[u8; 4] = b"PSF1";
/// The first bytes of a sealed thumbnail.
pub const THUMB_MAGIC: &[u8; 4] = b"PST1";
/// How much of a file each sealed piece holds.
pub const PIECE: usize = 64 * 1024;
const TAG: usize = 16;
const PREFIX: usize = 8;

/// Whether the database file at `path` is encrypted: it's there, it isn't empty, and it doesn't start as a plain
/// SQLite file does. A missing or empty file is a new, plain one.
pub fn db_sealed(path: &Path) -> bool {
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 16];
    let mut got = 0;
    while got < head.len() {
        match f.read(head.get_mut(got..).unwrap_or(&mut [])) {
            Ok(0) | Err(_) => break,
            Ok(n) => got += n,
        }
    }
    got > 0 && (got < head.len() || &head != SQLITE_HEADER)
}

/// The key as SQLCipher takes a raw key: `x'…'`, 64 hex digits (no password stretching: the key is already random).
pub fn key_spec(key: &Key) -> String {
    let mut s = String::with_capacity(67);
    s.push_str("x'");
    for b in key.bytes() {
        s.push_str(&format!("{b:02x}"));
    }
    s.push('\'');
    s
}

/// Overwrites a file with zeros, makes sure that reached the storage, then removes it. A missing file is fine.
pub fn shred(path: &Path) -> io::Result<()> {
    let Ok(meta) = fs::metadata(path) else {
        return Ok(());
    };
    if meta.is_file() && meta.len() > 0 {
        let mut f = fs::OpenOptions::new().write(true).open(path)?;
        let zeros = vec![0u8; PIECE];
        let mut left = meta.len();
        while left > 0 {
            let n = usize::try_from(left.min(PIECE as u64)).unwrap_or(PIECE);
            f.write_all(zeros.get(..n).unwrap_or(&zeros))?;
            left -= n as u64;
        }
        f.sync_all()?;
    }
    fs::remove_file(path)
}

/// The new file a swap makes beside `db` (`store.db.next`).
pub fn next_path(db: &Path) -> PathBuf {
    with_suffix(db, ".next")
}

/// The old file a swap moves aside (`store.db.old`).
pub fn old_path(db: &Path) -> PathBuf {
    with_suffix(db, ".old")
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// Finishes or undoes a swap a phone stopped part-way through, before the database is opened. The new file only
/// takes the old one's place once it was written whole, so:
/// - the old file and a new one both there: the copy didn't finish; the new one goes;
/// - no file in place, but a new one and the old one aside: the swap finishes;
/// - the old one aside and the file in place: the old one is shredded.
pub fn settle(db: &Path) -> io::Result<()> {
    let next = next_path(db);
    let old = old_path(db);
    if db.exists() {
        shred(&next)?;
        shred(&old)?;
        return Ok(());
    }
    if next.exists() {
        fs::rename(&next, db)?;
        shred(&old)?;
    } else if old.exists() {
        // the old file was moved aside and nothing came: it goes back
        fs::rename(&old, db)?;
    }
    Ok(())
}

/// Swaps `next` in for the database at `db` once it's written whole (the connection to `db` must be closed):
/// the old file aside, the new one in place, its write-ahead files and the old file shredded.
pub fn swap_in(db: &Path) -> io::Result<()> {
    let next = next_path(db);
    let old = old_path(db);
    fs::File::open(&next)?.sync_all()?;
    if db.exists() {
        fs::rename(db, &old)?;
    }
    for side in ["-wal", "-shm"] {
        shred(&with_suffix(db, side))?;
    }
    fs::rename(&next, db)?;
    if let Some(dir) = db.parent() {
        // the renames reach the storage (a folder can be synced on Android and Linux)
        if let Ok(d) = fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    shred(&old)
}

fn piece_iv(prefix: &[u8], n: u32) -> [u8; 12] {
    let mut iv = [0u8; 12];
    for (i, b) in prefix.iter().take(PREFIX).enumerate() {
        if let Some(slot) = iv.get_mut(i) {
            *slot = *b;
        }
    }
    for (i, b) in n.to_be_bytes().iter().enumerate() {
        if let Some(slot) = iv.get_mut(PREFIX + i) {
            *slot = *b;
        }
    }
    iv
}

fn piece_aad(label: &str, n: u32, last: bool) -> Vec<u8> {
    let mut aad = Vec::with_capacity(label.len() + 6);
    aad.extend_from_slice(label.as_bytes());
    aad.push(0);
    aad.extend_from_slice(&n.to_be_bytes());
    aad.push(u8::from(last));
    aad
}

fn read_full(r: &mut dyn Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut got = 0;
    while got < buf.len() {
        let n = r.read(buf.get_mut(got..).unwrap_or(&mut []))?;
        if n == 0 {
            break;
        }
        got += n;
    }
    Ok(got)
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// Seals everything `from` gives into `to`, a piece at a time (never the whole file in memory), tied to `label`
/// (the file's hash). The last piece is always shorter than a whole one (empty when the file fills its pieces
/// exactly), so the end can't be cut off unseen.
pub fn seal_stream(
    key: &Key,
    label: &str,
    from: &mut dyn Read,
    to: &mut dyn Write,
) -> io::Result<u64> {
    let prefix = random_bytes(PREFIX);
    to.write_all(FILE_MAGIC)?;
    to.write_all(&prefix)?;
    let mut buf = vec![0u8; PIECE];
    let mut n: u32 = 0;
    let mut total = 0u64;
    loop {
        let got = read_full(from, &mut buf)?;
        let last = got < PIECE;
        let plain = buf.get(..got).unwrap_or(&[]);
        let sealed = gcm_seal(
            key,
            &piece_iv(&prefix, n),
            plain,
            &piece_aad(label, n, last),
        )
        .map_err(|_| bad("a piece couldn't be sealed"))?;
        to.write_all(&sealed)?;
        total += got as u64;
        if last {
            break;
        }
        n = n.checked_add(1).ok_or_else(|| bad("the file is too big"))?;
    }
    Ok(total)
}

/// Whether `head` (a file's first bytes) starts as a sealed kept file does.
pub fn is_sealed_file(head: &[u8]) -> bool {
    head.starts_with(FILE_MAGIC)
}

/// Whether the kept file at `path` is sealed.
pub fn file_is_sealed(path: &Path) -> bool {
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 4];
    read_full(&mut f, &mut head)
        .map(|n| n == 4)
        .unwrap_or(false)
        && is_sealed_file(&head)
}

/// A file's size before sealing, worked out from the sealed size (`None` if it can't be a sealed file).
pub fn plain_size(sealed: u64) -> Option<u64> {
    let body = sealed.checked_sub((FILE_MAGIC.len() + PREFIX) as u64)?;
    let whole = (PIECE + TAG) as u64;
    let full = body / whole;
    let rest = body % whole;
    if rest < TAG as u64 {
        return None;
    }
    Some(full * PIECE as u64 + (rest - TAG as u64))
}

/// Reads a sealed kept file back, a piece at a time. A piece that doesn't open (the wrong key, a changed byte, a
/// piece moved or the end cut off) is an error, never wrong bytes.
pub struct SealedReader<R: Read> {
    inner: R,
    key: Key,
    label: String,
    prefix: Vec<u8>,
    n: u32,
    plain: Vec<u8>,
    at: usize,
    done: bool,
}

impl<R: Read> SealedReader<R> {
    /// Starts reading `inner`, which must begin with [`FILE_MAGIC`].
    pub fn new(mut inner: R, key: Key, label: &str) -> io::Result<SealedReader<R>> {
        let mut head = [0u8; 4 + PREFIX];
        if read_full(&mut inner, &mut head)? != head.len() || !is_sealed_file(&head) {
            return Err(bad("this isn't a sealed file"));
        }
        Ok(SealedReader {
            inner,
            key,
            label: label.to_string(),
            prefix: head.get(4..).unwrap_or(&[]).to_vec(),
            n: 0,
            plain: Vec::new(),
            at: 0,
            done: false,
        })
    }

    fn next_piece(&mut self) -> io::Result<()> {
        let mut buf = vec![0u8; PIECE + TAG];
        let got = read_full(&mut self.inner, &mut buf)?;
        if got < TAG {
            return Err(bad("the sealed file was cut off"));
        }
        let last = got < PIECE + TAG;
        let sealed = buf.get(..got).unwrap_or(&[]);
        self.plain = gcm_open(
            &self.key,
            &piece_iv(&self.prefix, self.n),
            sealed,
            &piece_aad(&self.label, self.n, last),
        )
        .map_err(|_| bad("a piece of the sealed file doesn't open"))?;
        self.at = 0;
        self.done = last;
        self.n = self
            .n
            .checked_add(1)
            .ok_or_else(|| bad("the file is too big"))?;
        Ok(())
    }
}

impl<R: Read> Read for SealedReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.plain.len() {
            if self.done {
                return Ok(0);
            }
            self.next_piece()?;
        }
        let have = self.plain.get(self.at..).unwrap_or(&[]);
        let n = have.len().min(out.len());
        if let (Some(dst), Some(src)) = (out.get_mut(..n), have.get(..n)) {
            dst.copy_from_slice(src);
        }
        self.at += n;
        Ok(n)
    }
}

/// Seals a thumbnail's bytes, tied to its name.
pub fn seal_thumb(key: &Key, name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let blob = atrest::seal(key, bytes, &format!("thumb/{name}")).ok()?;
    let mut out = Vec::with_capacity(blob.len() + 4);
    out.extend_from_slice(THUMB_MAGIC);
    out.extend_from_slice(&blob);
    Some(out)
}

/// A thumbnail's bytes as kept, opened when sealed: `None` when it's sealed and there's no key or it doesn't open.
pub fn open_thumb(key: Option<&Key>, name: &str, kept: Vec<u8>) -> Option<Vec<u8>> {
    match kept.strip_prefix(THUMB_MAGIC.as_slice()) {
        Some(blob) => atrest::open(key?, blob, &format!("thumb/{name}")).ok(),
        None => Some(kept),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn key(b: u8) -> Key {
        Key::from_slice(&[b; 32]).unwrap()
    }

    fn sealed(k: &Key, label: &str, plain: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        assert_eq!(
            seal_stream(k, label, &mut &plain[..], &mut out).unwrap(),
            plain.len() as u64
        );
        out
    }

    fn opened(k: Key, label: &str, s: &[u8]) -> io::Result<Vec<u8>> {
        let mut v = Vec::new();
        SealedReader::new(s, k, label)?.read_to_end(&mut v)?;
        Ok(v)
    }

    #[test]
    fn every_size_round_trips_and_its_size_is_known() {
        let k = key(1);
        for len in [0, 1, PIECE - 1, PIECE, PIECE + 1, 2 * PIECE, 3 * PIECE + 77] {
            let plain: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            let s = sealed(&k, "h", &plain);
            assert_eq!(
                plain_size(s.len() as u64),
                Some(len as u64),
                "size of {len}"
            );
            assert_eq!(opened(k.clone(), "h", &s).unwrap(), plain, "length {len}");
        }
    }

    #[test]
    fn a_changed_moved_or_cut_file_never_opens() {
        let k = key(2);
        let plain = vec![7u8; 2 * PIECE + 10];
        let s = sealed(&k, "h", &plain);
        // the wrong key, or another file's name
        assert!(opened(key(3), "h", &s).is_err());
        assert!(opened(k.clone(), "other", &s).is_err());
        // one byte changed
        let mut changed = s.clone();
        changed[20] ^= 1;
        assert!(opened(k.clone(), "h", &changed).is_err());
        // the last piece cut off: the second whole piece is then read as the last, and doesn't open
        let cut = &s[..4 + PREFIX + 2 * (PIECE + TAG)];
        assert!(opened(k.clone(), "h", cut).is_err());
        // two whole pieces swapped
        let mut swapped = s.clone();
        let a = 4 + PREFIX;
        let b = a + PIECE + TAG;
        let first = s[a..b].to_vec();
        swapped[a..b].copy_from_slice(&s[b..b + PIECE + TAG]);
        swapped[b..b + PIECE + TAG].copy_from_slice(&first);
        assert!(opened(k, "h", &swapped).is_err());
    }

    #[test]
    fn plain_databases_are_told_from_encrypted_ones() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("store.db");
        assert!(!db_sealed(&p), "a missing file is a new, plain one");
        fs::write(&p, b"").unwrap();
        assert!(!db_sealed(&p));
        let mut plain = SQLITE_HEADER.to_vec();
        plain.extend([0u8; 100]);
        fs::write(&p, &plain).unwrap();
        assert!(!db_sealed(&p));
        fs::write(&p, random_bytes(4096)).unwrap();
        assert!(db_sealed(&p));
    }

    #[test]
    fn a_swap_stopped_anywhere_settles_without_losing_the_data() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("store.db");
        // the copy didn't finish: the old file stays, the half-made one goes
        fs::write(&db, b"old").unwrap();
        fs::write(next_path(&db), b"half").unwrap();
        settle(&db).unwrap();
        assert_eq!(fs::read(&db).unwrap(), b"old");
        assert!(!next_path(&db).exists());
        // stopped after moving the old one aside: the new one goes in, the old one is shredded
        fs::rename(&db, old_path(&db)).unwrap();
        fs::write(next_path(&db), b"new").unwrap();
        settle(&db).unwrap();
        assert_eq!(fs::read(&db).unwrap(), b"new");
        assert!(!old_path(&db).exists() && !next_path(&db).exists());
        // the old one aside and nothing new: it comes back
        fs::rename(&db, old_path(&db)).unwrap();
        settle(&db).unwrap();
        assert_eq!(fs::read(&db).unwrap(), b"new");
        // a whole swap
        fs::write(next_path(&db), b"newer").unwrap();
        fs::write(dir.path().join("store.db-wal"), b"wal").unwrap();
        swap_in(&db).unwrap();
        assert_eq!(fs::read(&db).unwrap(), b"newer");
        assert!(!dir.path().join("store.db-wal").exists());
        assert!(!old_path(&db).exists());
    }

    #[test]
    fn thumbnails_seal_and_plain_ones_still_read() {
        let k = key(4);
        let s = seal_thumb(&k, "h-360", b"jpeg bytes").unwrap();
        assert!(s.starts_with(THUMB_MAGIC));
        assert_eq!(
            open_thumb(Some(&k), "h-360", s.clone()).unwrap(),
            b"jpeg bytes"
        );
        assert!(open_thumb(None, "h-360", s.clone()).is_none());
        assert!(open_thumb(Some(&k), "h-720", s).is_none());
        assert_eq!(open_thumb(None, "h", b"plain".to_vec()).unwrap(), b"plain");
    }

    #[test]
    fn the_key_is_given_raw() {
        let s = key_spec(&key(0xab));
        assert_eq!(s.len(), 67);
        assert!(s.starts_with("x'abab") && s.ends_with("ab'"));
    }
}
