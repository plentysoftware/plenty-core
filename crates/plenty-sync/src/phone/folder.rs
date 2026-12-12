//! Sync through a shared folder (the Kotlin `FolderSync` and `SyncFolderFile`): each phone writes its own
//! `<app>-<phone>.plentysync` (locked with a password unless the person turned that off) and reads the others'.
//! The same records, ledger and clash rule as syncing with your other phone. The folder itself is behind [Folder]
//! (on the phone, the shell reaches it through Android's folder picker).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};

use plenty_crypto::folder::{self, Lock};
use plenty_crypto::keys::Key;
use plenty_crypto::CryptoError;
use serde_json::{json, Value};

use super::core::Core;
use super::ledger::Item;
use super::wire::{ok_id, Files};

/// How many rounds a new folder file's key takes.
pub const ROUNDS: u32 = 600_000;

/// One phone's sync file, opened.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// The app.
    pub app: String,
    /// The phone's sync id.
    pub phone: String,
    /// The phone's name.
    pub name: String,
    /// When it was written.
    pub at: i64,
    /// Its records.
    pub items: Vec<Item>,
}

/// Why a file couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileProblem {
    /// Locked with another password (or damaged).
    #[error("This sync file is locked with a different password.")]
    Locked,
    /// Not a Plenty sync file.
    #[error("This isn't a Plenty sync file.")]
    NotOurs,
    /// Too big.
    #[error("This sync file is too big.")]
    TooBig,
}

/// A sync file's bytes.
pub fn encode(content: &Content, lock: Option<Lock<'_>>) -> Result<Vec<u8>, CryptoError> {
    let body = json!({ "v": 1, "app": content.app, "phone": content.phone, "name": content.name, "at": content.at, "items": content.items.iter().map(Item::to_json).collect::<Vec<_>>() });
    folder::encode(body.to_string().as_bytes(), lock)
}

/// Opens a sync file. A file that isn't locked is read only when `allow_plain` (this phone doesn't lock its own).
pub fn decode(
    bytes: &[u8],
    key_for: impl Fn(&[u8], u32) -> Option<Key>,
    allow_plain: bool,
) -> Result<Content, FileProblem> {
    if folder::header(bytes).is_none() {
        return Err(FileProblem::NotOurs);
    }
    let json = folder::decode(bytes, key_for, allow_plain).map_err(|e| match e {
        CryptoError::TooBig => FileProblem::TooBig,
        CryptoError::NotThisFormat => FileProblem::NotOurs,
        _ => FileProblem::Locked,
    })?;
    let o: Value = serde_json::from_slice(&json).map_err(|_| FileProblem::NotOurs)?;
    let app = o
        .get("app")
        .and_then(Value::as_str)
        .ok_or(FileProblem::NotOurs)?
        .to_string();
    let phone = o
        .get("phone")
        .and_then(Value::as_str)
        .filter(|p| ok_id(p))
        .ok_or(FileProblem::NotOurs)?
        .to_string();
    let items = o
        .get("items")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Item::from_json).collect())
        .unwrap_or_default();
    let name: String = String::from_utf16_lossy(
        &o.get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .encode_utf16()
            .take(60)
            .collect::<Vec<u16>>(),
    );
    Ok(Content {
        app,
        phone,
        name,
        at: o.get("at").and_then(Value::as_i64).unwrap_or(0),
        items,
    })
}

/// A file in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its name.
    pub name: String,
    /// When it last changed (ms) and its size: whether it changed since last time.
    pub modified: i64,
    /// Its size.
    pub len: u64,
}

/// The shared folder (the shell's: Android's folder picker on the phone; a plain folder in tests).
pub trait Folder {
    /// The files in it (or in its files folder, `sub`).
    fn list(&self, sub: Option<&str>) -> std::io::Result<Vec<Listed>>;
    /// Opens a file.
    fn read(&self, sub: Option<&str>, name: &str) -> std::io::Result<Box<dyn Read>>;
    /// Writes a file (made or replaced).
    fn write(&self, sub: Option<&str>, name: &str) -> std::io::Result<Box<dyn Write>>;
    /// Removes a file.
    fn remove(&self, sub: Option<&str>, name: &str) -> std::io::Result<()>;
}

/// A plain folder on disk.
pub struct DirFolder(pub std::path::PathBuf);

impl DirFolder {
    fn path(&self, sub: Option<&str>) -> std::path::PathBuf {
        match sub {
            Some(s) => self.0.join(s),
            None => self.0.clone(),
        }
    }
}

impl Folder for DirFolder {
    fn list(&self, sub: Option<&str>) -> std::io::Result<Vec<Listed>> {
        let dir = self.path(sub);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir)?.flatten() {
            let m = e.metadata()?;
            if !m.is_file() {
                continue;
            }
            let modified = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            out.push(Listed {
                name: e.file_name().to_string_lossy().into_owned(),
                modified,
                len: m.len(),
            });
        }
        Ok(out)
    }
    fn read(&self, sub: Option<&str>, name: &str) -> std::io::Result<Box<dyn Read>> {
        Ok(Box::new(std::fs::File::open(self.path(sub).join(name))?))
    }
    fn write(&self, sub: Option<&str>, name: &str) -> std::io::Result<Box<dyn Write>> {
        std::fs::create_dir_all(self.path(sub))?;
        Ok(Box::new(std::fs::File::create(self.path(sub).join(name))?))
    }
    fn remove(&self, sub: Option<&str>, name: &str) -> std::io::Result<()> {
        std::fs::remove_file(self.path(sub).join(name))
    }
}

/// What this phone remembers about the folder between rounds (kept by the app's ledger store).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Memory {
    /// Each other phone's file as last read (`modified:len`).
    pub seen: BTreeMap<String, String>,
    /// The ledger count this phone's own file was written at.
    pub written: Option<i64>,
}

/// How the files are locked: the key for this phone's own file (and its salt), and how to make others' keys.
pub struct Locking<'a> {
    /// This phone's own file's key, salt and rounds (`None`: not locked).
    pub own: Option<Lock<'a>>,
    /// The key for another file's salt and rounds (from the same password).
    pub key_for: &'a dyn Fn(&[u8], u32) -> Option<Key>,
}

/// What a round did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Round {
    /// Other phones' files read.
    pub read: usize,
    /// Whether this phone's own file was written.
    pub wrote: bool,
    /// What went wrong, in plain words.
    pub problem: Option<String>,
}

/// One round with the folder: read the other phones' files that changed, write this phone's own if anything changed,
/// then the records' files. `name`: this phone's name; `now`: ms.
pub fn round(
    core: &mut Core<'_>,
    app: &str,
    name: &str,
    dir: &dyn Folder,
    locking: &Locking<'_>,
    memory: &mut Memory,
    now: i64,
) -> Round {
    let locked = locking.own.is_some();
    let me = core.ledger.me.clone();
    let own_name = folder::file_name(app, &me);
    let mut out = Round::default();
    let Ok(files) = dir.list(None) else {
        out.problem = Some("The sync folder couldn't be read.".into());
        return out;
    };
    let mut own_there = false;
    for f in &files {
        if f.name == own_name {
            own_there = true;
            continue;
        }
        let Some(phone) = folder::phone_of(app, &f.name)
            .filter(|p| ok_id(p))
            .map(str::to_string)
        else {
            continue;
        };
        let sig = format!("{}:{}", f.modified, f.len);
        if memory.seen.get(&phone) == Some(&sig) {
            continue;
        }
        if f.len > folder::MAX_BYTES as u64 {
            out.problem = Some("A sync file in the folder is too big to read.".into());
            continue;
        }
        let mut bytes = Vec::new();
        if dir
            .read(None, &f.name)
            .and_then(|mut r| {
                r.by_ref()
                    .take(folder::MAX_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
            })
            .is_err()
        {
            out.problem = Some("A sync file in the folder couldn't be read.".into());
            continue;
        }
        match decode(&bytes, locking.key_for, !locked) {
            // the file must be what its name says: this app's, from that phone
            Ok(c) if c.app == app && c.phone == phone => {
                if core.take_from(&phone, c.items) {
                    memory.seen.insert(phone, sig);
                }
                out.read += 1;
            }
            Ok(_) | Err(FileProblem::NotOurs) => {}
            Err(FileProblem::Locked) => out.problem = Some("A sync file in the folder couldn't be opened. Use the same password on every phone.".into()),
            Err(FileProblem::TooBig) => out.problem = Some("A sync file in the folder is too big to read.".into()),
        }
    }
    let mark = core.ledger.seq;
    if !own_there || memory.written != Some(mark) {
        let content = Content {
            app: app.into(),
            phone: me.clone(),
            name: name.into(),
            at: now,
            items: core.snapshot(),
        };
        match encode(&content, locking.own) {
            Ok(bytes) => {
                if dir
                    .write(None, &own_name)
                    .and_then(|mut w| w.write_all(&bytes))
                    .is_ok()
                {
                    memory.written = Some(mark);
                    out.wrote = true;
                } else {
                    out.problem = Some("This phone's sync file couldn't be written.".into());
                }
            }
            Err(_) => out.problem = Some("The sync files couldn't be locked.".into()),
        }
    }
    if let Some(p) = sync_files(core, app, dir, locking) {
        out.problem.get_or_insert(p);
    }
    if out.problem.is_none() {
        out.problem = core.problem.clone();
    }
    out
}

/// The files the records refer to, in `<app>-files`: the ones this phone is missing are taken, the ones it has and the
/// folder hasn't are put there.
fn sync_files(
    core: &mut Core<'_>,
    app: &str,
    dir: &dyn Folder,
    locking: &Locking<'_>,
) -> Option<String> {
    let refs = core.referenced();
    let sub = folder::files_folder(app);
    let listing: BTreeSet<String> = dir
        .list(Some(&sub))
        .ok()?
        .into_iter()
        .filter_map(|l| folder::hash_of(&l.name).map(str::to_string))
        .collect();
    if refs.is_empty() && listing.is_empty() {
        return None;
    }
    let locked = locking.own.is_some();
    let mut problem = None;
    for w in core.wanted() {
        if !listing.contains(&w.hash) {
            continue;
        }
        let Ok(mut input) = dir.read(Some(&sub), &folder::blob_name(&w.hash)) else {
            continue;
        };
        if core.begin(&w.hash, 0).is_err() {
            continue;
        }
        struct Sink<'b, 'c> {
            core: &'b mut Core<'c>,
            hash: String,
            size: u64,
        }
        impl Write for Sink<'_, '_> {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.core.append(&self.hash, b)?;
                self.size += b.len() as u64;
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let max = core.max_size();
        let mut sink = Sink {
            core,
            hash: w.hash.clone(),
            size: 0,
        };
        match folder::open_blob(&mut input, &mut sink, &w.hash, locking.key_for, !locked, max) {
            Ok(()) => {
                let size = sink.size;
                if !sink.core.finish(&w.hash, size) {
                    problem = Some("A file in the sync folder came damaged.".to_string());
                }
            }
            Err(CryptoError::NotThisFormat) => {}
            Err(_) => problem = Some("A file in the sync folder couldn't be opened. Use the same password on every phone.".to_string()),
        }
    }
    for h in refs.keys() {
        if listing.contains(h) || core.sendable(h).is_none() {
            continue;
        }
        let Some(mut input) = core.open(h, 0) else {
            continue;
        };
        let ok = dir
            .write(Some(&sub), &folder::blob_name(h))
            .ok()
            .is_some_and(|mut w| {
                folder::seal_blob(&mut input, &mut w, h, locking.own).is_ok() && w.flush().is_ok()
            });
        if !ok {
            problem = Some("A file couldn't be put in the sync folder.".to_string());
        }
    }
    problem
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_sync_file_round_trip() {
        let key = plenty_crypto::locked::password_key("pw", &[3; 16], 10_000);
        let item = Item {
            collection: "notes".into(),
            id: "phoneA01.1".into(),
            changed: 5,
            deleted: false,
            data: Some(json!({ "t": "a" }).as_object().unwrap().clone()),
        };
        let c = Content {
            app: "notes".into(),
            phone: "phoneA01".into(),
            name: "Alice's phone".into(),
            at: 9,
            items: vec![item],
        };
        let bytes = encode(
            &c,
            Some(Lock {
                key: &key,
                salt: &[3; 16],
                rounds: 10_000,
            }),
        )
        .unwrap();
        assert_eq!(decode(&bytes, |_, _| Some(key.clone()), false).unwrap(), c);
        assert_eq!(
            decode(
                &bytes,
                |_, _| Some(plenty_crypto::locked::password_key("no", &[3; 16], 10_000)),
                false
            ),
            Err(FileProblem::Locked)
        );
        let plain = encode(&c, None).unwrap();
        assert_eq!(
            decode(&plain, |_, _| None, false),
            Err(FileProblem::Locked),
            "a plain file where files are locked"
        );
        assert!(decode(&plain, |_, _| None, true).is_ok());
        assert_eq!(
            decode(b"hello", |_, _| None, true),
            Err(FileProblem::NotOurs)
        );
    }
}
