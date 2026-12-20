//! Files of any size (the Kotlin `ConnectClient.uploadFile`, `downloadFile`, `uploadStream`, `downloadStream` and
//! `ConnectPieces`). Files on the server go through the encrypted link: up to 8 MiB in one go, bigger in pieces of
//! 4 MiB that carry on where they stopped. A parcel's body or a map region (already sealed, or public) goes without
//! it, streamed, only to addresses safe to use in the open, with its SHA-256 signed in place of the body.

use std::io::{Read, Write};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::client::{Client, Outgoing};
use crate::error::SyncError;
use crate::http::Body;

/// Files up to this size go in one request.
pub const SMALL_FILE: u64 = 8 * 1024 * 1024;
/// How many times one piece is asked for again before giving up.
pub const RETRIES: u32 = 5;
const PIECE: u64 = 4 * 1024 * 1024;

/// Opens the file again from the start (each try, and each fresh start, reads it anew).
pub type Opener<'a> = dyn Fn() -> std::io::Result<Box<dyn Read + Send>> + 'a;

fn is_hash(h: &str) -> bool {
    h.len() == 43
        && h.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn check_hash(h: &str) -> Result<(), SyncError> {
    if is_hash(h) {
        Ok(())
    } else {
        Err(SyncError::new(
            "hash",
            "That file's details are damaged, so it wasn't fetched.",
        ))
    }
}

fn damaged() -> SyncError {
    SyncError::new("checksum", "The file came down damaged. Try again.")
}

fn retryable(e: &SyncError) -> bool {
    e.code == "unreachable" || e.status >= 500
}

fn read_error() -> SyncError {
    SyncError::new("file", "The file on this phone couldn't be read.")
}

fn skip(reader: &mut dyn Read, mut n: u64) -> Result<(), SyncError> {
    let mut buf = vec![0u8; 64 * 1024];
    while n > 0 {
        let want = usize::try_from(n.min(buf.len() as u64)).unwrap_or(buf.len());
        let got = reader
            .read(buf.get_mut(..want).unwrap_or(&mut []))
            .map_err(|_| read_error())?;
        if got == 0 {
            return Err(read_error());
        }
        n -= got as u64;
    }
    Ok(())
}

fn read_exact_or_less(reader: &mut dyn Read, len: usize) -> Result<Vec<u8>, SyncError> {
    let mut buf = vec![0u8; len];
    let mut got = 0;
    while got < len {
        let n = reader
            .read(buf.get_mut(got..).unwrap_or(&mut []))
            .map_err(|_| read_error())?;
        if n == 0 {
            break;
        }
        got += n;
    }
    buf.truncate(got);
    Ok(buf)
}

/// SHA-256 (base64url) of everything a reader gives.
pub fn sha256_of(reader: &mut dyn Read) -> std::io::Result<String> {
    let mut sha = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sha.update(buf.get(..n).unwrap_or(&[]));
    }
    Ok(URL_SAFE_NO_PAD.encode(sha.finalize()))
}

/// SHA-256 (base64url, 43 characters: the name Plenty Connect gives a file, a `FileHash`) of a file on the phone, read
/// a piece at a time so a big photo or pass never sits in memory whole (Wallet's photos and passes, as the Kotlin
/// `FileRef.hashOf`).
///
/// ```
/// let dir = std::env::temp_dir().join(format!("plenty-hash-doc-{}", std::process::id()));
/// std::fs::create_dir_all(&dir).unwrap();
/// let f = dir.join("abc");
/// std::fs::write(&f, b"abc").unwrap();
/// assert_eq!(plenty_sync::files::sha256_file(&f).unwrap(), "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0");
/// std::fs::remove_dir_all(&dir).unwrap();
/// ```
pub fn sha256_file(path: &std::path::Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    sha256_of(&mut f)
}

impl Client {
    /// A file up, of any size, through the encrypted link. Calling it again with the same file carries on where it
    /// stopped (the server remembers for a week). Returns the file's hash. `old-server` when the server is older than
    /// 0.12 and the file is over 8 MiB.
    pub fn upload_file(
        &self,
        open: &Opener<'_>,
        size: u64,
        content_type: &str,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<String, SyncError> {
        if !self.is_joined() {
            return Err(SyncError::not_joined());
        }
        if size <= SMALL_FILE {
            let bytes = read_exact_or_less(
                &mut *open().map_err(|_| read_error())?,
                usize::try_from(size).unwrap_or(0),
            )?;
            let o = self.upload("/api/v1/files", &bytes, content_type)?;
            progress(size, size);
            return o
                .get("hash")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| SyncError::new("server", "The server didn't say it got the file."));
        }
        let sha = sha256_of(&mut *open().map_err(|_| read_error())?).map_err(|_| read_error())?;
        let start = json!({ "size": size, "sha": sha, "type": content_type });
        let begin = || {
            match self.call("POST", "/api/v1/uploads", Some(&start)) {
            Err(e) if e.status == 404 || e.status == 405 => Err(SyncError::new("old-server", "This file is too big for your Plenty Connect server. Update it to 0.12 or later to send it.").with_status(e.status)),
            other => other,
        }
        };
        let num = |o: &Value, k: &str| o.get(k).and_then(Value::as_u64);
        let mut st = begin()?;
        if st.get("done").and_then(Value::as_bool) == Some(true) {
            progress(size, size);
            return Ok(sha);
        }
        let id_of = |o: &Value| {
            o.get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| {
                    SyncError::new("server", "The server didn't say where to send the file.")
                })
        };
        let mut id = id_of(&st)?;
        let mut offset = num(&st, "offset").unwrap_or(0);
        let piece = num(&st, "piece")
            .unwrap_or(PIECE)
            .clamp(64 * 1024, SMALL_FILE);
        let mut failures = 0u32;
        let mut reader = open().map_err(|_| read_error())?;
        let mut at = 0u64;
        while offset < size {
            progress(offset, size);
            if offset < at {
                reader = open().map_err(|_| read_error())?;
                at = 0;
            }
            skip(&mut *reader, offset - at)?;
            at = offset;
            let len = usize::try_from(piece.min(size - offset)).unwrap_or(0);
            let buf = read_exact_or_less(&mut *reader, len)?;
            at += buf.len() as u64;
            if buf.len() != len {
                return Err(read_error());
            }
            match self.upload(
                &format!("/api/v1/uploads/{id}?offset={offset}"),
                &buf,
                "application/octet-stream",
            ) {
                Ok(a) => {
                    failures = 0;
                    if a.get("done").and_then(Value::as_bool) == Some(true) {
                        progress(size, size);
                        return Ok(a
                            .get("hash")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or(sha));
                    }
                    offset = num(&a, "offset").unwrap_or(offset + len as u64);
                }
                Err(e) => {
                    failures += 1;
                    if failures > RETRIES {
                        return Err(e);
                    }
                    if e.status == 409 {
                        // the server has a different amount: carry on from there
                        offset = num(
                            &self.call("GET", &format!("/api/v1/uploads/{id}"), None)?,
                            "offset",
                        )
                        .unwrap_or(0);
                    } else if e.status == 404 || e.code == "checksum" {
                        // the upload went (a week without a piece, or it arrived damaged): start again
                        st = begin()?;
                        if st.get("done").and_then(Value::as_bool) == Some(true) {
                            return Ok(sha);
                        }
                        id = id_of(&st)?;
                        offset = num(&st, "offset").unwrap_or(0);
                    } else if retryable(&e) {
                        self.clock().sleep_ms(2_000 * u64::from(failures));
                        offset = num(
                            &self.call("GET", &format!("/api/v1/uploads/{id}"), None)?,
                            "offset",
                        )
                        .unwrap_or(offset);
                    } else {
                        return Err(e);
                    }
                }
            }
        }
        Ok(sha)
    }

    /// A file on the server into `out`, through the encrypted link, a piece at a time (whole from servers older than
    /// 0.12), checked against its hash. If it fails part of the way, throw away what was written. Returns the size.
    pub fn download_file(
        &self,
        hash: &str,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<u64, SyncError> {
        check_hash(hash)?;
        let info = match self.call("GET", &format!("/api/v1/files/{hash}/info"), None) {
            Ok(i) => Some(i),
            // 0.11 and older: no parts (a 404 from a newer server: the whole download says it isn't there)
            Err(e) if e.status == 404 || e.status == 405 => None,
            Err(e) => return Err(e),
        };
        let write = |out: &mut dyn Write, b: &[u8]| {
            out.write_all(b)
                .map_err(|_| SyncError::new("file", "The file couldn't be saved on this phone."))
        };
        let Some(info) = info else {
            let bytes = self.download(&format!("/api/v1/files/{hash}"))?;
            if URL_SAFE_NO_PAD.encode(Sha256::digest(&bytes)) != hash {
                return Err(damaged());
            }
            write(out, &bytes)?;
            progress(bytes.len() as u64, bytes.len() as u64);
            return Ok(bytes.len() as u64);
        };
        let size = info.get("size").and_then(Value::as_u64).unwrap_or(0);
        let piece = info
            .get("piece")
            .and_then(Value::as_u64)
            .unwrap_or(PIECE)
            .clamp(64 * 1024, SMALL_FILE);
        let mut sha = Sha256::new();
        let mut got = 0u64;
        while got < size {
            progress(got, size);
            let want = piece.min(size - got);
            let mut attempt = 0;
            let bytes = loop {
                match self.download(&format!("/api/v1/files/{hash}?offset={got}&length={want}")) {
                    Ok(b) => break b,
                    Err(e) => {
                        attempt += 1;
                        if attempt > RETRIES || !retryable(&e) {
                            return Err(e);
                        }
                        self.clock().sleep_ms(2_000 * u64::from(attempt));
                    }
                }
            };
            if bytes.is_empty() {
                return Err(SyncError::new(
                    "server",
                    "The server sent nothing for part of the file.",
                ));
            }
            if bytes.len() as u64 > want {
                return Err(SyncError::new(
                    "server",
                    "The server sent more than it said, so it was ignored.",
                ));
            }
            write(out, &bytes)?;
            sha.update(&bytes);
            got += bytes.len() as u64;
        }
        out.flush()
            .map_err(|_| SyncError::new("file", "The file couldn't be saved on this phone."))?;
        progress(size, size);
        if URL_SAFE_NO_PAD.encode(sha.finalize()) != hash {
            return Err(damaged());
        }
        Ok(got)
    }

    /// A big upload without the encrypted link (a parcel's sealed body, a map region), streamed: the signature covers
    /// its SHA-256 (`sha256`, base64url), which the server checks as it arrives. Only to safe addresses; one try.
    pub fn upload_stream(
        &self,
        path: &str,
        reader: &mut (dyn Read + Send),
        size: u64,
        sha256: &str,
        content_type: &str,
    ) -> Result<Value, SyncError> {
        if !self.is_joined() {
            return Err(SyncError::not_joined());
        }
        let order = self.open_addresses(path);
        if order.is_empty() {
            return Err(SyncError::new(
                "insecure",
                "Big files are only sent at home or over https. Try again at home.",
            ));
        }
        let out = Outgoing {
            method: "PUT",
            path,
            body: Body::Stream(reader, size),
            plain_for_signing: &[],
            content_type,
            signed: true,
            body_hash: Some(sha256),
        };
        let (_, bytes) = self.exchange(out, &order, None, None)?;
        Ok(serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})))
    }

    /// A big download without the encrypted link (a parcel's sealed body, a map region), streamed into `out`, checked
    /// against `sha256` when given. Only from safe addresses. Never for personal data that isn't sealed already.
    pub fn download_stream(
        &self,
        path: &str,
        out: &mut dyn Write,
        sha256: Option<&str>,
    ) -> Result<u64, SyncError> {
        if !self.is_joined() {
            return Err(SyncError::not_joined());
        }
        if let Some(h) = sha256 {
            check_hash(h)?;
        }
        if let Some(hash) = path.strip_prefix("/api/v1/files/").filter(|h| is_hash(h)) {
            if sha256.is_some_and(|s| s != hash) {
                return Err(SyncError::new(
                    "checksum",
                    "That file's details don't match, so it wasn't fetched.",
                ));
            }
            return self.download_file(hash, out, &mut |_, _| {});
        }
        let order = self.open_addresses(path);
        if order.is_empty() {
            return Err(SyncError::new(
                "insecure",
                "Big files are only fetched at home or over https. Try again at home.",
            ));
        }
        struct Hashing<'a> {
            out: &'a mut dyn Write,
            sha: Sha256,
        }
        impl Write for Hashing<'_> {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                let n = self.out.write(b)?;
                self.sha.update(b.get(..n).unwrap_or(&[]));
                Ok(n)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.out.flush()
            }
        }
        let mut sink = Hashing {
            out,
            sha: Sha256::new(),
        };
        let req = Outgoing {
            method: "GET",
            path,
            body: Body::Bytes(&[]),
            plain_for_signing: &[],
            content_type: "application/octet-stream",
            signed: true,
            body_hash: None,
        };
        let (resp, _) = self.exchange(req, &order, None, Some(&mut sink))?;
        if resp.length.is_some_and(|l| l != resp.streamed) {
            return Err(SyncError::new(
                "server",
                "The download stopped part of the way. Try again.",
            ));
        }
        if sha256.is_some_and(|h| URL_SAFE_NO_PAD.encode(sink.sha.finalize()) != h) {
            return Err(damaged());
        }
        Ok(resp.streamed)
    }
}

/// One backup copy kept on Plenty Connect ([`Client::backups`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerBackup {
    /// The server's id for it.
    pub id: String,
    /// The device that sent it, by its name on the server.
    pub device: String,
    /// When it was made (ms).
    pub when: i64,
    /// Its size in bytes.
    pub size: u64,
    /// It came from this install.
    pub this_device: bool,
}

/// A backup id is letters, digits, `_` and `-` only (never a path).
fn backup_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Client {
    /// Keeps one of this phone's backup files on the server (Settings › Backups' copy on Plenty Connect; the Kotlin
    /// `PlentyBackups`): with `any_size` (the server lists `backup-any-size`) it goes as a file of any size and is
    /// then named as a backup (`POST /api/v1/backups/file`); otherwise whole, up to 8 MB
    /// (`PUT /api/v1/backups?app=&name=`). `app` is the app's short name; `name` the backup's file name.
    pub fn send_backup(
        &self,
        app: &str,
        name: &str,
        bytes: &[u8],
        any_size: bool,
    ) -> Result<(), SyncError> {
        if !self.is_joined() {
            return Err(SyncError::not_joined());
        }
        let content_type = "application/octet-stream";
        if any_size {
            let open = || -> std::io::Result<Box<dyn Read + Send>> {
                Ok(Box::new(std::io::Cursor::new(bytes.to_vec())))
            };
            let hash = self.upload_file(
                &open,
                u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                content_type,
                &mut |_, _| {},
            )?;
            self.call(
                "POST",
                "/api/v1/backups/file",
                Some(&json!({ "app": app, "name": name, "hash": hash })),
            )?;
            return Ok(());
        }
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > 8 * 1024 * 1024 {
            return Err(SyncError::new(
                "too-big",
                "This backup is too big to send to Plenty Connect. Choose a backup folder for it.",
            ));
        }
        let path = format!(
            "/api/v1/backups?app={}&name={}",
            crate::link::form_encode(app),
            crate::link::form_encode(name)
        );
        self.upload(&path, bytes, content_type)?;
        Ok(())
    }

    /// The person's own backup copies of this app kept on Plenty Connect, from any of their devices, removed ones
    /// included, newest first (Plenty Core 0.34.0, plan 1.8; the server's `backups-person`, Plenty Connect 0.35.0).
    /// Empty when the server's last hello didn't list `backups-person` (then Bring in hides "From Plenty Connect").
    /// Copies stay sealed with the person's backup password; only the phone opens them.
    pub fn backups(&self) -> Result<Vec<ServerBackup>, SyncError> {
        if !self.heard_feature("backups-person") {
            return Ok(Vec::new());
        }
        let path = format!(
            "/api/v1/backups?app={}",
            crate::link::form_encode(self.app())
        );
        let a = self.call("GET", &path, None)?;
        let list = a
            .get("backups")
            .or_else(|| a.get("items"))
            .unwrap_or(&a)
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut out: Vec<ServerBackup> = list
            .iter()
            .filter_map(|b| {
                let text = |k: &str| b.get(k).and_then(Value::as_str).map(str::to_string);
                let num = |k: &str| b.get(k).and_then(Value::as_i64);
                Some(ServerBackup {
                    id: text("id").filter(|i| backup_id_ok(i))?,
                    device: text("device")
                        .or_else(|| text("deviceName"))
                        .unwrap_or_default(),
                    when: num("when").or_else(|| num("created")).unwrap_or(0),
                    size: b.get("size").and_then(Value::as_u64).unwrap_or(0),
                    this_device: b.get("thisDevice").and_then(Value::as_bool) == Some(true),
                })
            })
            .collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.when));
        Ok(out)
    }

    /// One backup copy from [`Client::backups`], written to `to` as the server keeps it (sealed), through the
    /// encrypted link. Returns its size.
    pub fn fetch_backup(&self, id: &str, to: &mut dyn Write) -> Result<u64, SyncError> {
        if !backup_id_ok(id) {
            return Err(SyncError::new(
                "address",
                "That backup copy's name couldn't be read.",
            ));
        }
        let bytes = self.download(&format!("/api/v1/backups/{id}"))?;
        to.write_all(&bytes)
            .map_err(|e| SyncError::store(format!("the copy couldn't be saved: {e}")))?;
        Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
    }

    /// Whether the server listed a feature in its last hello (`backup-any-size`): asks it now.
    pub fn has_feature(&self, feature: &str) -> bool {
        self.hello()
            .ok()
            .and_then(|h| {
                h.get("features")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().any(|f| f.as_str() == Some(feature)))
            })
            .unwrap_or(false)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod backup_tests {
    use super::*;
    use crate::fake::{client, FakeServer, TestClock};
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    #[test]
    fn a_backup_from_another_device_of_yours_comes_back() {
        let server = FakeServer::new("Declan");
        let old = client(&server, "notes", "pixel", Arc::new(TestClock::default()));
        old.join(&server.invite(), "Old phone", None).unwrap();
        let old_id = old.device_id().unwrap();
        let other = client(&server, "weather", "pixel", Arc::new(TestClock::default()));
        other.join(&server.invite(), "Old phone", None).unwrap();
        server.keep_backup(&old_id, "notes", b"sealed notes");
        server.keep_backup(&other.device_id().unwrap(), "weather", b"sealed weather");
        server.remove(&old_id, false);
        let new = client(&server, "notes", "tablet", Arc::new(TestClock::default()));
        new.join(&server.invite(), "Tablet", None).unwrap();
        // the server without backups-person: nothing listed, the row stays hidden
        new.hello().unwrap();
        assert!(new.backups().unwrap().is_empty());
        server.backups_person.store(true, Ordering::SeqCst);
        new.hello().unwrap();
        let list = new.backups().unwrap();
        // only this app's, from the old (removed) phone
        assert_eq!(list.len(), 1, "{list:?}");
        assert!(!list[0].this_device);
        let mut got = Vec::new();
        assert_eq!(new.fetch_backup(&list[0].id, &mut got).unwrap(), 12);
        assert_eq!(got, b"sealed notes");
        assert_eq!(
            new.fetch_backup("../x", &mut got).unwrap_err().code,
            "address"
        );
    }
}
