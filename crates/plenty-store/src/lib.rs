//! An app's storage on the phone (`docs/PLENTY-CORE.md` §12): one SQLite file per app, with records and their
//! server revs, the 30-day recycle bin, "on this phone only", files by hash, and Core's own bookkeeping. It
//! implements [`SyncSource`] and [`Ledger`], so an app built on it writes none of the sync plumbing.
//!
//! Fields a record has that this version doesn't know are kept. An update merges: an explicit `null` clears a
//! field, a missing one is left as it was. Time is passed in, so tests are exact.
//!
//! ```
//! use plenty_store::Store;
//! let dir = tempfile::tempdir().unwrap();
//! let s = Store::open(dir.path()).unwrap();
//! s.put("notes", "n1", serde_json::json!({ "title": "Shopping" }), 1000).unwrap();
//! assert_eq!(s.get("notes", "n1").unwrap().unwrap().data["title"], "Shopping");
//! ```

pub mod binfile;
pub mod extras;
/// Every change kept for a while, so any of it can be undone (Plenty Core 0.35.0, C2).
pub mod history;
pub mod rekey;
pub mod takeover;
pub mod tree;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use plenty_crypto::atrest;
use plenty_crypto::keys::Key;
use plenty_model::record::{Change, Record};
use plenty_model::source::{FileHash, Ledger, Pending, RestoreApp, SourceError, SyncSource};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// Days something stays in the recycle bin.
pub const BIN_DAYS: i64 = 30;
const DAY_MS: i64 = 86_400_000;

/// Something went wrong with the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The database couldn't be read or written.
    #[error("the app's storage couldn't be read or written")]
    Database(#[from] rusqlite::Error),
    /// A file couldn't be read or written.
    #[error("a file couldn't be read or written")]
    File(#[from] std::io::Error),
    /// A record's data in the database isn't JSON (it was changed outside the app).
    #[error("a record's data is damaged")]
    Damaged,
    /// A file didn't match the hash it was saved under.
    #[error("that file isn't what it should be")]
    WrongFile,
    /// A file was bigger than the app's limit (branch `warranty-core`: Warranty 50 MB, Budget 8 MB).
    #[error("that file is too big")]
    TooBig,
    /// The data on this phone is locked and the app's data key isn't here (Plenty Core 0.35.0, C4): nothing was
    /// read or changed.
    #[error("the data on this phone is locked")]
    Locked,
}

/// What ties a sealed record to its place: `<collection>/<id>`, so a sealed value moved under another id doesn't
/// open.
fn label(coll: &str, id: &str) -> String {
    format!("{coll}/{id}")
}

/// Opens one sealed record's data, or says it's damaged.
fn open_sealed(key: &Key, coll: &str, id: &str, text: &str) -> Result<String, StoreError> {
    let plain = atrest::open_text(key, text, &label(coll, id));
    if atrest::is_sealed_text(&plain) {
        Err(StoreError::Damaged)
    } else {
        Ok(plain)
    }
}

impl From<StoreError> for SourceError {
    fn from(e: StoreError) -> SourceError {
        SourceError(e.to_string())
    }
}

/// A record as this phone keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    /// The collection.
    pub collection: String,
    /// The id.
    pub id: String,
    /// The server's rev (0 if the server hasn't seen it yet).
    pub rev: i64,
    /// Whose it is (empty until the server says).
    pub owner: String,
    /// Who it's shared with.
    pub share: String,
    /// Whether it's in the recycle bin.
    pub deleted: bool,
    /// When it went into the bin (ms), if it did.
    pub deleted_at: Option<i64>,
    /// Whether it stays on this phone only.
    pub here_only: bool,
    /// Its data, every field kept.
    pub data: Value,
}

/// A record brought in from an older app's own storage ([Store::take_in]).
#[derive(Debug, Clone, PartialEq)]
pub struct TakenIn {
    /// The collection.
    pub collection: String,
    /// The id, unchanged.
    pub id: String,
    /// The server's rev (0: never sent).
    pub rev: i64,
    /// Deleted: in the bin (with `deleted_at`), or only waiting to tell the server.
    pub deleted: bool,
    /// When it went into the bin (ms); `None` keeps it out of the bin (a delete only waiting to be sent).
    pub deleted_at: Option<i64>,
    /// A change still waiting to be sent.
    pub waiting: bool,
    /// Its data, every field kept.
    pub data: Value,
}

/// How many records one step of locking or unlocking the data changes, each step its own transaction (Plenty Core
/// 0.35.0, C4): a phone that stops part-way keeps every step it finished, and the rest is done next time.
pub const LOCK_STEP: usize = 400;

/// One app's store.
pub struct Store {
    db: Mutex<Connection>,
    files: PathBuf,
    /// The app's data key while Lock the data on this phone is on (Plenty Core 0.35.0, C4): every record's data is
    /// kept sealed under it. Never kept by the store itself.
    key: Mutex<Option<Key>>,
}

impl Store {
    /// Opens (or makes) the store in `dir`: `store.db` and a `files` folder.
    pub fn open(dir: &Path) -> Result<Store, StoreError> {
        fs::create_dir_all(dir.join("files"))?;
        let db = Connection::open(dir.join("store.db"))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS records (
               coll TEXT NOT NULL, id TEXT NOT NULL, rev INTEGER NOT NULL DEFAULT 0, owner TEXT NOT NULL DEFAULT '',
               share TEXT NOT NULL DEFAULT 'private', deleted INTEGER NOT NULL DEFAULT 0, deleted_at INTEGER,
               here_only INTEGER NOT NULL DEFAULT 0, data TEXT NOT NULL, changed INTEGER NOT NULL DEFAULT 0,
               sent INTEGER NOT NULL DEFAULT 0,
               PRIMARY KEY (coll, id));
             CREATE INDEX IF NOT EXISTS records_changed ON records (coll, changed);
             CREATE TABLE IF NOT EXISTS ledger (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS counter (one INTEGER PRIMARY KEY CHECK (one = 1), n INTEGER NOT NULL);
             INSERT OR IGNORE INTO counter (one, n) VALUES (1, 0);",
        )?;
        history::ensure(&db)?;
        Ok(Store {
            db: Mutex::new(db),
            files: dir.join("files"),
            key: Mutex::new(None),
        })
    }

    /// Opens the store with the app's data key (Lock the data on this phone, Plenty Core 0.35.0, C4), before anything
    /// is read: records sealed under it open, and every record written from now on is sealed. Nothing already kept
    /// changes until [`Store::lock_data`] seals it.
    pub fn open_with_key(dir: &Path, key: Option<Key>) -> Result<Store, StoreError> {
        let s = Store::open(dir)?;
        if let Some(k) = key {
            s.set_data_key(Some(k))?;
        }
        Ok(s)
    }

    fn data_key(&self) -> Option<Key> {
        self.key.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Sets (or with None forgets) the data key without changing anything kept: what's sealed opens with it, and
    /// what's written from now on is sealed. Turning the lock on is [`Store::lock_data`]; off, [`Store::unlock_data`].
    pub fn set_data_key(&self, key: Option<Key>) -> Result<(), StoreError> {
        if key.is_some() {
            // what's overwritten or deleted from now on is cleared on the file, never left readable in a free page
            self.db().execute_batch("PRAGMA secure_delete = ON")?;
        }
        *self.key.lock().unwrap_or_else(|e| e.into_inner()) = key;
        Ok(())
    }

    /// Whether the data key is set (Lock the data on this phone is on here).
    pub fn data_locked(&self) -> bool {
        self.data_key().is_some()
    }

    /// How many records are kept plain, and how many sealed.
    pub fn data_counts(&self) -> Result<(usize, usize), StoreError> {
        let db = self.db();
        let count = |sql: &str| -> Result<usize, StoreError> {
            let n: i64 = db.query_row(sql, [], |r| r.get(0))?;
            Ok(usize::try_from(n).unwrap_or(0))
        };
        Ok((
            count("SELECT COUNT(*) FROM records WHERE substr(data, 1, 3) <> 's1:'")?,
            count("SELECT COUNT(*) FROM records WHERE substr(data, 1, 3) = 's1:'")?,
        ))
    }

    /// Lock the data on this phone (Plenty Core 0.35.0, C4): sets the data key and seals every record kept plain,
    /// [`LOCK_STEP`] at a time, each step its own transaction, so a phone that stops part-way loses nothing (what's
    /// sealed opens, what isn't yet is read as it is) and the next call carries on. Then the old plain pages are
    /// cleared from the file. Returns how many records it sealed.
    pub fn lock_data(&self, key: Key) -> Result<usize, StoreError> {
        self.set_data_key(Some(key.clone()))?;
        let mut done = 0;
        loop {
            let n = self.lock_step(&key, LOCK_STEP)?;
            done += n;
            if n == 0 {
                break;
            }
        }
        // the change history is sealed too (Plenty Core 0.35.0, C2), so no earlier version stays readable
        let versions = history::seal_all(&self.db(), &key)?;
        if done > 0 || versions > 0 {
            self.clear_old_pages()?;
        }
        Ok(done)
    }

    /// One step of [`Store::lock_data`]: seals up to `most` plain records; how many it sealed.
    pub fn lock_step(&self, key: &Key, most: usize) -> Result<usize, StoreError> {
        let db = self.db();
        let plain: Vec<(String, String, String)> = {
            let mut stmt = db.prepare(
                "SELECT coll, id, data FROM records WHERE substr(data, 1, 3) <> 's1:' LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![i64::try_from(most).unwrap_or(i64::MAX)], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
            rows.collect::<Result<_, _>>()?
        };
        let tx = db.unchecked_transaction()?;
        for (coll, id, text) in &plain {
            let sealed =
                atrest::seal_text(key, text, &label(coll, id)).map_err(|_| StoreError::Damaged)?;
            tx.execute(
                "UPDATE records SET data = ?3 WHERE coll = ?1 AND id = ?2 AND data = ?4",
                params![coll, id, sealed, text],
            )?;
        }
        tx.commit()?;
        Ok(plain.len())
    }

    /// Turns Lock the data on this phone off: opens every sealed record back to plain, [`LOCK_STEP`] at a time, then
    /// forgets the key. A record that doesn't open with the key stops it, with the key kept and nothing lost.
    pub fn unlock_data(&self) -> Result<usize, StoreError> {
        let Some(key) = self.data_key() else {
            return Ok(0);
        };
        let mut done = 0;
        loop {
            let db = self.db();
            let sealed: Vec<(String, String, String)> = {
                let mut stmt = db.prepare(
                    "SELECT coll, id, data FROM records WHERE substr(data, 1, 3) = 's1:' LIMIT ?1",
                )?;
                let rows = stmt
                    .query_map(params![i64::try_from(LOCK_STEP).unwrap_or(i64::MAX)], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })?;
                rows.collect::<Result<_, _>>()?
            };
            if sealed.is_empty() {
                break;
            }
            let tx = db.unchecked_transaction()?;
            for (coll, id, text) in &sealed {
                let plain = open_sealed(&key, coll, id, text)?;
                tx.execute(
                    "UPDATE records SET data = ?3 WHERE coll = ?1 AND id = ?2 AND data = ?4",
                    params![coll, id, plain, text],
                )?;
            }
            tx.commit()?;
            done += sealed.len();
        }
        history::open_all(&self.db(), &key)?;
        *self.key.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(done)
    }

    /// Clears what's left of the plain records on the file after they were sealed: the write-ahead log emptied, the
    /// file made again without its free pages.
    fn clear_old_pages(&self) -> Result<(), StoreError> {
        let db = self.db();
        db.execute_batch(
            "PRAGMA wal_checkpoint(TRUNCATE); VACUUM; PRAGMA wal_checkpoint(TRUNCATE);",
        )?;
        Ok(())
    }

    /// A record's data as kept: sealed under the data key when it's set.
    fn kept_text(&self, coll: &str, id: &str, data: &Value) -> Result<String, StoreError> {
        let text = serde_json::to_string(data).map_err(|_| StoreError::Damaged)?;
        match self.data_key() {
            Some(k) => {
                atrest::seal_text(&k, &text, &label(coll, id)).map_err(|_| StoreError::Damaged)
            }
            None => Ok(text),
        }
    }

    /// A record's kept data read back: opened when sealed (which needs the data key).
    fn read_text(&self, coll: &str, id: &str, text: &str) -> Result<Value, StoreError> {
        if atrest::is_sealed_text(text) {
            let key = self.data_key().ok_or(StoreError::Locked)?;
            let plain = open_sealed(&key, coll, id, text)?;
            serde_json::from_str(&plain).map_err(|_| StoreError::Damaged)
        } else {
            serde_json::from_str(text).map_err(|_| StoreError::Damaged)
        }
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        // a panic elsewhere while holding the lock leaves the connection usable: carry on with it
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn next_mark(db: &Connection) -> Result<i64, StoreError> {
        db.execute("UPDATE counter SET n = n + 1 WHERE one = 1", [])?;
        Ok(db.query_row("SELECT n FROM counter WHERE one = 1", [], |r| r.get(0))?)
    }

    fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<(Stored, String)> {
        Ok((
            Stored {
                collection: r.get(0)?,
                id: r.get(1)?,
                rev: r.get(2)?,
                owner: r.get(3)?,
                share: r.get(4)?,
                deleted: r.get::<_, i64>(5)? != 0,
                deleted_at: r.get(6)?,
                here_only: r.get::<_, i64>(7)? != 0,
                data: Value::Null,
            },
            r.get(8)?,
        ))
    }

    fn with_data(&self, (mut s, text): (Stored, String)) -> Result<Stored, StoreError> {
        s.data = self.read_text(&s.collection, &s.id, &text)?;
        Ok(s)
    }

    const COLUMNS: &'static str =
        "coll, id, rev, owner, share, deleted, deleted_at, here_only, data";

    /// A change from the server applied by the store's own rule: a change still waiting here wins.
    fn apply_plain(&self, record: &Record) -> Result<(), SourceError> {
        let text = self.kept_text(&record.c, &record.id, &record.data)?;
        let db = self.db();
        // the version before it is kept (Plenty Core 0.35.0, C2), unless a change waiting here wins
        let at = record.updated.unwrap_or(0);
        history::keep(
            &db,
            &record.c,
            &record.id,
            (!record.deleted).then_some(text.as_str()),
            record.deleted,
            at,
            history::Origin::Synced,
        )?;
        // from the server: it takes its rev, owner and share, and isn't marked to be sent back. A change still waiting
        // to be sent from here wins (it goes on top of this rev next push), so only the rev and owner are taken then.
        db.execute(
            "INSERT INTO records (coll, id, rev, owner, share, deleted, deleted_at, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (coll, id) DO UPDATE SET rev = excluded.rev, owner = excluded.owner,
               share = CASE WHEN records.changed > records.sent THEN records.share ELSE excluded.share END,
               deleted = CASE WHEN records.changed > records.sent THEN records.deleted ELSE excluded.deleted END,
               deleted_at = CASE WHEN records.changed > records.sent THEN records.deleted_at ELSE excluded.deleted_at END,
               data = CASE WHEN records.changed > records.sent OR excluded.deleted = 1 THEN records.data ELSE excluded.data END",
            params![record.c, record.id, record.rev, record.owner, record.share, i64::from(record.deleted), record.deleted.then_some(record.updated.unwrap_or(0)), text],
        )
        .map_err(StoreError::from)?;
        Ok(())
    }

    /// One record, in the bin or not.
    pub fn get(&self, collection: &str, id: &str) -> Result<Option<Stored>, StoreError> {
        let db = self.db();
        let found = db
            .query_row(
                &format!(
                    "SELECT {} FROM records WHERE coll = ?1 AND id = ?2",
                    Self::COLUMNS
                ),
                params![collection, id],
                Self::row,
            )
            .optional()?;
        found.map(|r| self.with_data(r)).transpose()
    }

    /// Every record in a collection that isn't in the bin, by id.
    pub fn list(&self, collection: &str) -> Result<Vec<Stored>, StoreError> {
        self.query(
            &format!(
                "SELECT {} FROM records WHERE coll = ?1 AND deleted = 0 ORDER BY id",
                Self::COLUMNS
            ),
            collection,
        )
    }

    /// What's in the recycle bin for a collection, newest first.
    pub fn bin(&self, collection: &str) -> Result<Vec<Stored>, StoreError> {
        self.query(&format!("SELECT {} FROM records WHERE coll = ?1 AND deleted = 1 AND deleted_at IS NOT NULL ORDER BY deleted_at DESC", Self::COLUMNS), collection)
    }

    fn query(&self, sql: &str, collection: &str) -> Result<Vec<Stored>, StoreError> {
        let db = self.db();
        let mut stmt = db.prepare(sql)?;
        let rows = stmt.query_map(params![collection], Self::row)?;
        rows.map(|r| self.with_data(r?)).collect()
    }

    /// Makes or replaces a record's data, as the app writes it. It's marked to be sent.
    pub fn put(&self, collection: &str, id: &str, data: Value, now: i64) -> Result<(), StoreError> {
        let text = self.kept_text(collection, id, &data)?;
        let db = self.db();
        let mark = Self::next_mark(&db)?;
        history::keep(
            &db,
            collection,
            id,
            Some(&text),
            false,
            now,
            history::Origin::Here,
        )?;
        db.execute(
            "INSERT INTO records (coll, id, data, changed) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (coll, id) DO UPDATE SET data = excluded.data, changed = excluded.changed, deleted = 0, deleted_at = NULL",
            params![collection, id, text, mark],
        )?;
        Ok(())
    }

    /// Changes some fields: an explicit `null` clears a field, a missing one is left, unknown ones are kept.
    pub fn update(
        &self,
        collection: &str,
        id: &str,
        patch: &Map<String, Value>,
        now: i64,
    ) -> Result<(), StoreError> {
        let mut data = match self.get(collection, id)? {
            Some(s) => s.data,
            None => Value::Object(Map::new()),
        };
        if let Value::Object(obj) = &mut data {
            for (k, v) in patch {
                if v.is_null() {
                    obj.remove(k);
                } else {
                    obj.insert(k.clone(), v.clone());
                }
            }
        }
        self.put(collection, id, data, now)
    }

    /// Changes who a record is shared with. It's marked to be sent.
    pub fn set_share(&self, collection: &str, id: &str, share: &str) -> Result<(), StoreError> {
        let db = self.db();
        let mark = Self::next_mark(&db)?;
        db.execute(
            "UPDATE records SET share = ?3, changed = ?4 WHERE coll = ?1 AND id = ?2",
            params![collection, id, share, mark],
        )?;
        Ok(())
    }

    /// Moves a record to the recycle bin (deleted things wait 30 days). It's marked to be sent.
    pub fn delete(&self, collection: &str, id: &str, now: i64) -> Result<(), StoreError> {
        let db = self.db();
        let mark = Self::next_mark(&db)?;
        history::keep(&db, collection, id, None, true, now, history::Origin::Here)?;
        db.execute("UPDATE records SET deleted = 1, deleted_at = ?3, changed = ?4 WHERE coll = ?1 AND id = ?2", params![collection, id, now, mark])?;
        Ok(())
    }

    /// Puts a record back from the bin. It's marked to be sent.
    pub fn put_back(&self, collection: &str, id: &str) -> Result<(), StoreError> {
        let db = self.db();
        let mark = Self::next_mark(&db)?;
        db.execute("UPDATE records SET deleted = 0, deleted_at = NULL, changed = ?3 WHERE coll = ?1 AND id = ?2 AND deleted = 1", params![collection, id, mark])?;
        Ok(())
    }

    /// Empties the bin of everything that has waited 30 days (or everything, with `all`). Returns how many went.
    pub fn empty_bin(&self, now: i64, all: bool) -> Result<usize, StoreError> {
        let db = self.db();
        let before = if all {
            i64::MAX
        } else {
            now - BIN_DAYS * DAY_MS
        };
        Ok(db.execute(
            "DELETE FROM records WHERE deleted = 1 AND deleted_at IS NOT NULL AND deleted_at <= ?1",
            params![before],
        )?)
    }

    /// Marks a record "on this phone only" (it never leaves), or not.
    pub fn set_here_only(
        &self,
        collection: &str,
        id: &str,
        here_only: bool,
    ) -> Result<(), StoreError> {
        let db = self.db();
        db.execute(
            "UPDATE records SET here_only = ?3 WHERE coll = ?1 AND id = ?2",
            params![collection, id, i64::from(here_only)],
        )?;
        Ok(())
    }

    fn file_path(&self, hash: &FileHash) -> PathBuf {
        // a FileHash is 43 characters of A-Z a-z 0-9 _ -: never a path
        self.files.join(hash.as_str())
    }

    /// Saves a file by its hash, a piece at a time; refused (and nothing kept) if the bytes don't match the hash.
    pub fn save_file_checked(
        &self,
        hash: &FileHash,
        data: &mut dyn Read,
    ) -> Result<(), StoreError> {
        let tmp = self.files.join(format!(".{}.part", hash.as_str()));
        let mut out = fs::File::create(&tmp)?;
        let mut sha = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = data.read(&mut buf)?;
            if n == 0 {
                break;
            }
            let piece = buf.get(..n).unwrap_or(&[]);
            sha.update(piece);
            out.write_all(piece)?;
        }
        out.sync_all()?;
        if URL_SAFE_NO_PAD.encode(sha.finalize()) != hash.as_str() {
            let _ = fs::remove_file(&tmp);
            return Err(StoreError::WrongFile);
        }
        fs::rename(&tmp, self.file_path(hash))?;
        Ok(())
    }

    /// Notes that a record is on the server at `rev` exactly as it is here (restore moved it): nothing to send.
    pub fn mark_sent(&self, collection: &str, id: &str, rev: i64) -> Result<(), StoreError> {
        let db = self.db();
        db.execute(
            "UPDATE records SET rev = ?3, sent = changed WHERE coll = ?1 AND id = ?2",
            params![collection, id, rev],
        )?;
        Ok(())
    }

    /// Brings in a record from an older app's own storage (a takeover), with what that app knew about it: the
    /// server's `rev`, whether it's `deleted` (and when it went into the bin, for the bin's 30 days), and whether a
    /// change to it was still `waiting` to be sent. A waiting one goes with the next sync on top of `rev`; one that
    /// isn't waiting counts as already on the server. Whatever this store had under the id is replaced.
    pub fn take_in(&self, t: &TakenIn) -> Result<(), StoreError> {
        let text = self.kept_text(&t.collection, &t.id, &t.data)?;
        let db = self.db();
        let mark = Self::next_mark(&db)?;
        let sent = if t.waiting { 0 } else { mark };
        db.execute(
            "INSERT INTO records (coll, id, rev, deleted, deleted_at, data, changed, sent) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (coll, id) DO UPDATE SET rev = excluded.rev, deleted = excluded.deleted, deleted_at = excluded.deleted_at,
               data = excluded.data, changed = excluded.changed, sent = excluded.sent",
            params![
                t.collection,
                t.id,
                t.rev,
                i64::from(t.deleted),
                if t.deleted { t.deleted_at } else { None },
                text,
                mark,
                sent
            ],
        )?;
        Ok(())
    }

    /// Takes a record off this phone altogether, telling nobody (not the bin, not the server): an old copy the app
    /// no longer needs, such as another phone's settings record once newer ones came.
    pub fn forget(&self, collection: &str, id: &str) -> Result<(), StoreError> {
        let db = self.db();
        db.execute(
            "DELETE FROM records WHERE coll = ?1 AND id = ?2",
            params![collection, id],
        )?;
        Ok(())
    }

    /// After leaving a server: nothing is on a server any more, so everything not in the bin waits to be sent again
    /// (from rev 0) to the next one, and the bin's deletes no longer need telling.
    pub fn send_all_again(&self, collection: &str) -> Result<(), StoreError> {
        let db = self.db();
        let mark = Self::next_mark(&db)?;
        db.execute(
            "UPDATE records SET rev = 0, owner = '', changed = ?2, sent = CASE WHEN deleted = 1 THEN ?2 ELSE 0 END WHERE coll = ?1",
            params![collection, mark],
        )?;
        Ok(())
    }

    /// Whether a file is kept here.
    pub fn has_file(&self, hash: &FileHash) -> bool {
        self.file_path(hash).is_file()
    }

    /// Keeps a new file by its hash (branch `warranty-core`, for Warranty's and Budget's receipts): read a piece at a
    /// time (never whole: Plenty Core's 8 MB rule), its SHA-256 worked out on the way, refused with [`StoreError::TooBig`]
    /// past `max` bytes (the app's own limit). A file already kept is kept once. Returns its hash and size.
    pub fn keep_file(&self, data: &mut dyn Read, max: u64) -> Result<(FileHash, u64), StoreError> {
        let tmp = self.files.join(format!(
            ".new-{}-{}.part",
            std::process::id(),
            NEXT_PART.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let result = (|| {
            let mut out = fs::File::create(&tmp)?;
            let mut sha = Sha256::new();
            let mut buf = vec![0u8; 64 * 1024];
            let mut total: u64 = 0;
            loop {
                let n = data.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                if total > max {
                    return Err(StoreError::TooBig);
                }
                let piece = buf.get(..n).unwrap_or(&[]);
                sha.update(piece);
                out.write_all(piece)?;
            }
            out.sync_all()?;
            let text = URL_SAFE_NO_PAD.encode(sha.finalize());
            let hash = FileHash::parse(&text).ok_or(StoreError::WrongFile)?;
            Ok((hash, total))
        })();
        match result {
            Ok((hash, total)) => {
                let path = self.file_path(&hash);
                if path.is_file() {
                    let _ = fs::remove_file(&tmp);
                } else {
                    fs::rename(&tmp, path)?;
                }
                Ok((hash, total))
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                Err(e)
            }
        }
    }

    /// A kept file, to read a piece at a time.
    pub fn open_kept(&self, hash: &FileHash) -> Result<fs::File, StoreError> {
        Ok(fs::File::open(self.file_path(hash))?)
    }

    /// A kept file's size in bytes, or `None` when it isn't here.
    pub fn file_size(&self, hash: &FileHash) -> Option<u64> {
        fs::metadata(self.file_path(hash)).ok().map(|m| m.len())
    }

    /// A kept file's path, for handing to the shell (opening it in another app, drawing a PDF's pages).
    pub fn kept_path(&self, hash: &FileHash) -> PathBuf {
        self.file_path(hash)
    }

    fn thumb_path(&self, hash: &FileHash, side: u32) -> PathBuf {
        self.files
            .join("thumbs")
            .join(format!("{}-{side}", hash.as_str()))
    }

    /// A file's thumbnail, made once and kept by the file's hash (branch `warranty-core`); `None` until made.
    pub fn thumb(&self, hash: &FileHash, side: u32) -> Option<Vec<u8>> {
        fs::read(self.thumb_path(hash, side)).ok()
    }

    /// Keeps a file's thumbnail (made by `plenty_ui::receipts`).
    pub fn keep_thumb(&self, hash: &FileHash, side: u32, bytes: &[u8]) -> Result<(), StoreError> {
        let path = self.thumb_path(hash, side);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("part");
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, path)?;
        Ok(())
    }

    /// Lets go of kept files nothing uses any more (not a record here, not one in the bin: the app says which are
    /// `used`), with their thumbnails. Files kept in the last day stay (one may be on its way into a record).
    /// Returns how many went.
    pub fn tidy_files(
        &self,
        used: &std::collections::HashSet<String>,
        now_ms: i64,
    ) -> Result<usize, StoreError> {
        let day_ago = std::time::UNIX_EPOCH
            + std::time::Duration::from_millis(u64::try_from(now_ms - DAY_MS).unwrap_or(0));
        let mut gone = 0;
        for e in fs::read_dir(&self.files)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().to_string();
            let Some(hash) = FileHash::parse(&name) else {
                continue;
            };
            if used.contains(hash.as_str()) {
                continue;
            }
            let old = e
                .metadata()?
                .modified()
                .map(|m| m < day_ago)
                .unwrap_or(false);
            if old {
                fs::remove_file(e.path())?;
                if let Ok(thumbs) = fs::read_dir(self.files.join("thumbs")) {
                    for t in thumbs.flatten() {
                        if t.file_name()
                            .to_string_lossy()
                            .starts_with(&format!("{name}-"))
                        {
                            let _ = fs::remove_file(t.path());
                        }
                    }
                }
                gone += 1;
            }
        }
        Ok(gone)
    }
}

static NEXT_PART: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl SyncSource for Store {
    fn collections(&self) -> Vec<String> {
        let db = self.db();
        let Ok(mut stmt) = db.prepare("SELECT DISTINCT coll FROM records ORDER BY coll") else {
            return Vec::new();
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    fn pending(&self, collection: &str) -> Result<Vec<Pending>, SourceError> {
        let db = self.db();
        let mut stmt = db
            .prepare("SELECT id, rev, share, deleted, data, changed FROM records WHERE coll = ?1 AND changed > sent AND here_only = 0 ORDER BY changed")
            .map_err(StoreError::from)?;
        let rows = stmt
            .query_map(params![collection], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)? != 0,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(StoreError::from)?;
        let mut out = Vec::new();
        for r in rows {
            let (id, rev, share, deleted, text, changed) = r.map_err(StoreError::from)?;
            let data = if deleted {
                None
            } else {
                Some(self.read_text(collection, &id, &text)?)
            };
            let change = Change {
                c: collection.to_string(),
                id,
                base: Some(rev),
                share: Some(share),
                deleted,
                data,
                owner: None,
                other: Map::new(),
            };
            out.push(Pending {
                change,
                mark: u64::try_from(changed).unwrap_or(0),
            });
        }
        Ok(out)
    }

    fn sent(&self, collection: &str, id: &str, rev: i64, mark: u64) -> Result<(), SourceError> {
        let db = self.db();
        let mark = i64::try_from(mark).unwrap_or(i64::MAX);
        db.execute(
            "UPDATE records SET rev = ?3, sent = MAX(sent, ?4) WHERE coll = ?1 AND id = ?2",
            params![collection, id, rev, mark],
        )
        .map_err(StoreError::from)?;
        Ok(())
    }

    fn apply(&self, record: &Record) -> Result<(), SourceError> {
        let db = self.db();
        if record.gone.as_deref() == Some("unshared") {
            // this person can't see it any more: it goes from the phone (not to the bin)
            db.execute(
                "DELETE FROM records WHERE coll = ?1 AND id = ?2",
                params![record.c, record.id],
            )
            .map_err(StoreError::from)?;
            return Ok(());
        }
        drop(db);
        // a family store's extras (Plenty Core 0.34.3): the newest change wins both ways, whatever order the phones
        // sync in. An older copy from the server is kept out and the newer one here goes up again on top of its rev;
        // a newer one (or one as new) replaces a change waiting here.
        if extras::is_extras(&record.c) && !record.deleted {
            if let Some(here) = self.get(&record.c, &record.id)? {
                let mine = extras::changed_of(&here.data);
                let theirs = extras::changed_of(&record.data);
                let db = self.db();
                if mine > theirs {
                    let mark = Self::next_mark(&db)?;
                    db.execute(
                        "UPDATE records SET rev = ?3, owner = ?4, changed = ?5 WHERE coll = ?1 AND id = ?2",
                        params![record.c, record.id, record.rev, record.owner, mark],
                    )
                    .map_err(StoreError::from)?;
                    return Ok(());
                }
                db.execute(
                    "UPDATE records SET sent = changed WHERE coll = ?1 AND id = ?2",
                    params![record.c, record.id],
                )
                .map_err(StoreError::from)?;
            }
        }
        self.apply_plain(record)
    }

    fn take(&self, record: &Record) -> Result<(), SourceError> {
        // the change waiting here gives way: marked sent, so the server's copy goes in whole
        {
            let db = self.db();
            db.execute(
                "UPDATE records SET sent = changed WHERE coll = ?1 AND id = ?2",
                params![record.c, record.id],
            )
            .map_err(StoreError::from)?;
        }
        self.apply(record)
    }

    fn open_file(&self, hash: &FileHash) -> Result<Box<dyn Read + Send>, SourceError> {
        Ok(Box::new(
            fs::File::open(self.file_path(hash)).map_err(StoreError::from)?,
        ))
    }

    fn save_file(&self, hash: &FileHash, data: &mut dyn Read) -> Result<(), SourceError> {
        Ok(self.save_file_checked(hash, data)?)
    }

    fn stays_here(&self, change: &Change) -> bool {
        self.get(&change.c, &change.id)
            .ok()
            .flatten()
            .is_some_and(|s| s.here_only)
    }

    fn count(&self, collection: &str) -> Option<usize> {
        let db = self.db();
        let n: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM records WHERE coll = ?1 AND deleted = 0",
                params![collection],
                |r| r.get(0),
            )
            .ok()?;
        usize::try_from(n).ok()
    }

    fn write_back(&self, collection: &str, id: &str, data: &Value) -> Result<bool, SourceError> {
        Store::put(self, collection, id, data.clone(), 0)?;
        Ok(true)
    }

    fn keep_back(&self, collection: &str, id: &str, mark: u64) -> Result<bool, SourceError> {
        let db = self.db();
        let mark = i64::try_from(mark).unwrap_or(i64::MAX);
        let n = db
            .execute(
                "UPDATE records SET deleted = 0, deleted_at = NULL, sent = MAX(sent, ?3)
                 WHERE coll = ?1 AND id = ?2 AND deleted = 1 AND changed <= ?3",
                params![collection, id, mark],
            )
            .map_err(StoreError::from)?;
        Ok(n > 0)
    }
}

/// A store's restore: each thing is made again under this install's name with its data and sharing, and counts as
/// already on the server once it's moved. `prefix` is this install's (`dev_abcdefgh.`).
pub struct StoreRestore<'a> {
    /// The store.
    pub store: &'a Store,
    /// This install's record id start.
    pub prefix: String,
    /// The collections, parents first.
    pub collections: Vec<String>,
}

impl<'a> StoreRestore<'a> {
    /// The restore for `store`: `prefix` is this install's (the client's `prefix()`), `collections` the app's own,
    /// parents first. Hand it to `plenty_sync::Engine::sync_restoring` (Plenty Core 0.32.0).
    pub fn new(store: &'a Store, prefix: &str, collections: &[&str]) -> StoreRestore<'a> {
        StoreRestore {
            store,
            prefix: prefix.to_string(),
            collections: collections.iter().map(|c| (*c).to_string()).collect(),
        }
    }
}

impl RestoreApp for StoreRestore<'_> {
    fn restore_collections(&self) -> Vec<String> {
        self.collections.clone()
    }

    fn is_here(&self, record: &Record, _local_id: &str) -> bool {
        self.store
            .get(&record.c, &record.id)
            .ok()
            .flatten()
            .is_some()
    }

    fn restore(&self, record: &Record) -> Option<String> {
        // an old install's id is "<its 12-character device id>.<local id>"; this install's own needs no change
        let local = match record.id.strip_prefix(&self.prefix) {
            Some(l) => l.to_string(),
            None => record.id.get(13..)?.to_string(),
        };
        let id = format!("{}{local}", self.prefix);
        self.store
            .put(&record.c, &id, record.data.clone(), 0)
            .ok()?;
        self.store.set_share(&record.c, &id, &record.share).ok()?;
        Some(local)
    }

    fn moved(&self, collection: &str, id: &str, rev: i64) {
        let _ = self.store.mark_sent(collection, id, rev);
    }

    fn discard(&self, record: &Record, local_id: &str) {
        let db = self.store.db();
        let _ = db.execute(
            "DELETE FROM records WHERE coll = ?1 AND id = ?2",
            params![record.c, format!("{}{local_id}", self.prefix)],
        );
    }
}

impl Ledger for Store {
    fn get(&self, key: &str) -> Result<Option<String>, SourceError> {
        let db = self.db();
        Ok(db
            .query_row(
                "SELECT value FROM ledger WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(StoreError::from)?)
    }

    fn put(&self, key: &str, value: &str) -> Result<(), SourceError> {
        let db = self.db();
        db.execute("INSERT INTO ledger (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value", params![key, value]).map_err(StoreError::from)?;
        Ok(())
    }

    fn remove(&self, key: &str) -> Result<(), SourceError> {
        let db = self.db();
        db.execute("DELETE FROM ledger WHERE key = ?1", params![key])
            .map_err(StoreError::from)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::json;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path()).unwrap();
        (dir, s)
    }

    /// Every byte of the store's database files.
    fn raw(dir: &Path) -> Vec<u8> {
        let mut all = Vec::new();
        for name in ["store.db", "store.db-wal"] {
            if let Ok(b) = fs::read(dir.join(name)) {
                all.extend(b);
            }
        }
        all
    }

    fn has(bytes: &[u8], word: &str) -> bool {
        bytes.windows(word.len()).any(|w| w == word.as_bytes())
    }

    #[test]
    fn locked_data_leaves_no_plain_text_in_the_files() {
        let dir = tempfile::tempdir().unwrap();
        let key = Key::from_slice(&[9; 32]).unwrap();
        {
            let s = Store::open(dir.path()).unwrap();
            for i in 0..900 {
                let body = format!("Grandma June's pudding {i}");
                s.put("notes", &format!("n{i}"), json!({ "title": body }), 1)
                    .unwrap();
            }
            // an old version, overwritten and gone, must go from the file too
            s.put("notes", "n0", json!({ "title": "Riley's quince jam" }), 2)
                .unwrap();
            s.forget("notes", "n1").unwrap();
            assert!(has(&raw(dir.path()), "pudding"));
            // a phone that stops part-way: one step sealed, the rest still plain, and both read
            assert_eq!(s.lock_step(&key, 300).unwrap(), 300);
            s.set_data_key(Some(key.clone())).unwrap();
            assert_eq!(s.data_counts().unwrap(), (599, 300));
            assert_eq!(s.list("notes").unwrap().len(), 899);
            // the next start carries on
            assert_eq!(s.lock_data(key.clone()).unwrap(), 599);
            assert_eq!(s.data_counts().unwrap(), (0, 899));
            s.put(
                "notes",
                "n2000",
                json!({ "title": "Sam's pudding after" }),
                3,
            )
            .unwrap();
        }
        let bytes = raw(dir.path());
        assert!(!has(&bytes, "pudding"), "plain words left in the files");
        assert!(!has(&bytes, "quince"));
        // opened again with the key, everything reads; without it, nothing does and nothing changes
        let s = Store::open_with_key(dir.path(), Some(key.clone())).unwrap();
        assert_eq!(
            s.get("notes", "n0").unwrap().unwrap().data["title"],
            "Riley's quince jam"
        );
        assert_eq!(s.list("notes").unwrap().len(), 900);
        assert_eq!(s.pending("notes").unwrap().len(), 900);
        drop(s);
        let s = Store::open(dir.path()).unwrap();
        assert!(matches!(s.get("notes", "n0"), Err(StoreError::Locked)));
        assert!(s.pending("notes").is_err());
        // the wrong key opens nothing
        s.set_data_key(Some(Key::from_slice(&[8; 32]).unwrap()))
            .unwrap();
        assert!(matches!(s.get("notes", "n0"), Err(StoreError::Damaged)));
        assert!(s.unlock_data().is_err());
        assert!(s.data_locked(), "the key is kept when unlocking stops");
        // turning it off with the right key brings everything back plain
        s.set_data_key(Some(key)).unwrap();
        assert_eq!(s.unlock_data().unwrap(), 900);
        assert!(!s.data_locked());
        assert_eq!(s.data_counts().unwrap(), (900, 0));
        assert_eq!(
            s.get("notes", "n5").unwrap().unwrap().data["title"],
            "Grandma June's pudding 5"
        );
    }

    #[test]
    fn a_sealed_record_moved_to_another_id_doesnt_open() {
        let (d, s) = store();
        let key = Key::from_slice(&[3; 32]).unwrap();
        s.lock_data(key).unwrap();
        s.put("notes", "a", json!({ "t": "Alex" }), 1).unwrap();
        {
            let db = s.db();
            db.execute("UPDATE records SET id = 'b' WHERE id = 'a'", [])
                .unwrap();
        }
        assert!(matches!(s.get("notes", "b"), Err(StoreError::Damaged)));
        drop(d);
    }

    #[test]
    fn files_kept_by_hash_with_a_limit_and_thumbnails() {
        let (_d, s) = store();
        let (h, n) = s.keep_file(&mut &b"receipt"[..], 50).unwrap();
        assert_eq!(n, 7);
        assert!(s.has_file(&h));
        assert_eq!(s.file_size(&h), Some(7));
        let mut back = String::new();
        s.open_kept(&h).unwrap().read_to_string(&mut back).unwrap();
        assert_eq!(back, "receipt");
        // the same file again is kept once
        assert_eq!(s.keep_file(&mut &b"receipt"[..], 50).unwrap().0, h);
        assert!(matches!(
            s.keep_file(&mut &[0u8; 100][..], 50),
            Err(StoreError::TooBig)
        ));
        // nothing half-written is left behind
        let parts = fs::read_dir(s.kept_path(&h).parent().unwrap())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".part")
            })
            .count();
        assert_eq!(parts, 0);
        assert!(s.thumb(&h, 360).is_none());
        s.keep_thumb(&h, 360, b"jpeg").unwrap();
        assert_eq!(s.thumb(&h, 360).unwrap(), b"jpeg");
        // tidying: a used file stays; an unused one goes once it's a day old
        let used: std::collections::HashSet<String> =
            [h.as_str().to_string()].into_iter().collect();
        let far = 4_000_000_000_000;
        assert_eq!(s.tidy_files(&used, far).unwrap(), 0);
        assert_eq!(
            s.tidy_files(&std::collections::HashSet::new(), 0).unwrap(),
            0
        );
        assert_eq!(
            s.tidy_files(&std::collections::HashSet::new(), far)
                .unwrap(),
            1
        );
        assert!(!s.has_file(&h));
        assert!(s.thumb(&h, 360).is_none());
    }

    #[test]
    fn an_update_keeps_unknown_fields_and_null_clears() {
        let (_d, s) = store();
        s.put(
            "notes",
            "n1",
            json!({ "title": "a", "from_a_newer_app": [1, 2], "colour": "red" }),
            1,
        )
        .unwrap();
        let patch = json!({ "title": "b", "colour": null })
            .as_object()
            .unwrap()
            .clone();
        s.update("notes", "n1", &patch, 2).unwrap();
        let got = s.get("notes", "n1").unwrap().unwrap().data;
        assert_eq!(got, json!({ "title": "b", "from_a_newer_app": [1, 2] }));
    }

    #[test]
    fn a_takeover_keeps_revs_and_what_was_waiting() {
        let (_d, s) = store();
        let t = |id: &str, rev: i64, deleted: bool, at: Option<i64>, waiting: bool| TakenIn {
            collection: "alarms".into(),
            id: id.into(),
            rev,
            deleted,
            deleted_at: at,
            waiting,
            data: json!({ "kind": "alarm", "hour": 6 }),
        };
        s.take_in(&t("dev_a.sent", 4, false, None, false)).unwrap();
        s.take_in(&t("dev_a.waiting", 2, false, None, true))
            .unwrap();
        s.take_in(&t("dev_a.new", 0, false, None, true)).unwrap();
        s.take_in(&t("dev_a.gone", 7, true, None, true)).unwrap();
        s.take_in(&t("dev_a.binned", 0, true, Some(5_000), false))
            .unwrap();
        let pending: Vec<(String, Option<i64>, bool)> = s
            .pending("alarms")
            .unwrap()
            .into_iter()
            .map(|p| (p.change.id, p.change.base, p.change.deleted))
            .collect();
        assert_eq!(
            pending,
            vec![
                ("dev_a.waiting".to_string(), Some(2), false),
                ("dev_a.new".to_string(), Some(0), false),
                ("dev_a.gone".to_string(), Some(7), true),
            ]
        );
        assert_eq!(s.get("alarms", "dev_a.sent").unwrap().unwrap().rev, 4);
        let live: Vec<String> = s
            .list("alarms")
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(live, vec!["dev_a.new", "dev_a.sent", "dev_a.waiting"]);
        // only one with a bin time is in the bin (the waiting delete isn't shown there)
        let bin: Vec<String> = s.bin("alarms").unwrap().into_iter().map(|r| r.id).collect();
        assert_eq!(bin, vec!["dev_a.binned"]);
        // the bin's 30 days count from when it went in
        assert_eq!(s.empty_bin(5_000 + 31 * DAY_MS, false).unwrap(), 1);
    }

    #[test]
    fn forgetting_and_sending_again() {
        let (_d, s) = store();
        s.put("alarms", "a", json!({}), 0).unwrap();
        s.put("alarms", "b", json!({}), 0).unwrap();
        s.sent("alarms", "a", 3, 2).unwrap();
        s.sent("alarms", "b", 4, 2).unwrap();
        s.delete("alarms", "b", 10).unwrap();
        s.forget("alarms", "missing").unwrap();
        assert_eq!(s.pending("alarms").unwrap().len(), 1);
        s.send_all_again("alarms").unwrap();
        let p = s.pending("alarms").unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].change.id, "a");
        assert_eq!(p[0].change.base, Some(0));
        assert_eq!(s.bin("alarms").unwrap().len(), 1);
        s.forget("alarms", "a").unwrap();
        assert!(s.get("alarms", "a").unwrap().is_none());
    }

    #[test]
    fn the_bin_keeps_things_30_days() {
        let (_d, s) = store();
        s.put("notes", "n1", json!({}), 0).unwrap();
        s.delete("notes", "n1", 1_000).unwrap();
        assert!(s.list("notes").unwrap().is_empty());
        assert_eq!(s.bin("notes").unwrap().len(), 1);
        assert_eq!(s.empty_bin(1_000 + 29 * DAY_MS, false).unwrap(), 0);
        s.put_back("notes", "n1").unwrap();
        assert_eq!(s.list("notes").unwrap().len(), 1);
        s.delete("notes", "n1", 2_000).unwrap();
        assert_eq!(s.empty_bin(2_000 + 30 * DAY_MS, false).unwrap(), 1);
        assert!(s.get("notes", "n1").unwrap().is_none());
    }

    #[test]
    fn a_kept_delete_comes_back_and_waits_no_more() {
        // Plenty Core 0.35.0 (ENG-10): the person said Keep them to the brake
        let (_d, s) = store();
        for i in 0..3 {
            s.put(
                "contacts",
                &format!("c{i}"),
                json!({ "name": format!("Sam {i}") }),
                0,
            )
            .unwrap();
        }
        assert_eq!(s.count("contacts"), Some(3));
        s.delete("contacts", "c0", 1_000).unwrap();
        s.delete("contacts", "c1", 1_000).unwrap();
        assert_eq!(s.count("contacts"), Some(1));
        let waiting = s.pending("contacts").unwrap();
        let gone: Vec<_> = waiting.iter().filter(|p| p.change.deleted).collect();
        assert_eq!(gone.len(), 2);
        for p in &gone {
            assert!(s.keep_back("contacts", &p.change.id, p.mark).unwrap());
        }
        assert_eq!(s.count("contacts"), Some(3));
        assert!(s
            .pending("contacts")
            .unwrap()
            .iter()
            .all(|p| !p.change.deleted));
        assert_eq!(
            s.get("contacts", "c0").unwrap().unwrap().data["name"],
            "Sam 0"
        );
        // changed again after the mark: not brought back over the newer change
        s.delete("contacts", "c2", 2_000).unwrap();
        let old_mark = gone[0].mark;
        assert!(!s.keep_back("contacts", "c2", old_mark).unwrap());
        assert_eq!(s.count("contacts"), Some(2));
    }

    fn ids(p: &[Pending]) -> Vec<&str> {
        p.iter().map(|x| x.change.id.as_str()).collect()
    }

    #[test]
    fn on_this_phone_only_never_leaves() {
        let (_d, s) = store();
        s.put("notes", "mine", json!({ "t": 1 }), 0).unwrap();
        s.put("notes", "shared", json!({ "t": 2 }), 0).unwrap();
        s.set_here_only("notes", "mine", true).unwrap();
        let p = s.pending("notes").unwrap();
        assert_eq!(ids(&p), vec!["shared"]);
        let mine = Change {
            c: "notes".into(),
            id: "mine".into(),
            base: None,
            share: None,
            deleted: false,
            data: None,
            owner: None,
            other: Map::new(),
        };
        assert!(s.stays_here(&mine));
        s.sent("notes", "shared", 3, p[0].mark).unwrap();
        assert!(s.pending("notes").unwrap().is_empty());
        assert_eq!(s.get("notes", "shared").unwrap().unwrap().rev, 3);
    }

    #[test]
    fn a_change_made_while_sending_is_still_waiting() {
        let (_d, s) = store();
        s.put("notes", "n", json!({ "t": 1 }), 0).unwrap();
        let p = s.pending("notes").unwrap();
        s.put("notes", "n", json!({ "t": 2 }), 0).unwrap();
        s.sent("notes", "n", 5, p[0].mark).unwrap();
        let again = s.pending("notes").unwrap();
        assert_eq!(again[0].change.base, Some(5));
        assert_eq!(again[0].change.data, Some(json!({ "t": 2 })));
    }

    #[test]
    fn a_record_from_the_server_takes_its_rev_and_is_not_sent_back() {
        let (_d, s) = store();
        let r: Record = serde_json::from_value(json!({ "c": "notes", "id": "x", "rev": 7, "owner": "per_aaaaaaaa", "share": "household", "data": { "t": "hi", "new": 1 } })).unwrap();
        s.apply(&r).unwrap();
        assert_eq!(s.get("notes", "x").unwrap().unwrap().rev, 7);
        assert_eq!(s.get("notes", "x").unwrap().unwrap().data["new"], 1);
        assert!(s.pending("notes").unwrap().is_empty());
        let gone: Record = serde_json::from_value(json!({ "c": "notes", "id": "x", "rev": 8, "owner": "per_aaaaaaaa", "share": "household", "deleted": true, "updated": 5, "data": null })).unwrap();
        s.apply(&gone).unwrap();
        assert_eq!(
            s.bin("notes").unwrap().len(),
            1,
            "a delete from the server goes to the bin"
        );
        let unshared: Record = serde_json::from_value(json!({ "c": "notes", "id": "x", "rev": 9, "owner": "per_aaaaaaaa", "share": "private", "deleted": true, "data": null, "gone": "unshared" })).unwrap();
        s.apply(&unshared).unwrap();
        assert!(
            s.get("notes", "x").unwrap().is_none(),
            "no longer shared: gone from the phone"
        );
    }

    #[test]
    fn a_change_waiting_here_wins_over_the_servers_copy() {
        let (_d, s) = store();
        s.put("notes", "x", json!({ "t": "mine" }), 0).unwrap();
        let r: Record = serde_json::from_value(json!({ "c": "notes", "id": "x", "rev": 4, "owner": "per_aaaaaaaa", "share": "household", "data": { "t": "theirs" } })).unwrap();
        s.apply(&r).unwrap();
        let p = s.pending("notes").unwrap();
        assert_eq!(p[0].change.data, Some(json!({ "t": "mine" })));
        assert_eq!(p[0].change.base, Some(4), "sent on top of the server's rev");
    }

    #[test]
    fn files_are_kept_by_their_hash_and_a_wrong_one_is_refused() {
        let (_d, s) = store();
        let hash = FileHash::parse(&URL_SAFE_NO_PAD.encode(Sha256::digest(b"photo"))).unwrap();
        s.save_file(&hash, &mut &b"photo"[..]).unwrap();
        assert!(s.has_file(&hash));
        let mut back = Vec::new();
        s.open_file(&hash).unwrap().read_to_end(&mut back).unwrap();
        assert_eq!(back, b"photo");
        let other = FileHash::parse(&URL_SAFE_NO_PAD.encode(Sha256::digest(b"other"))).unwrap();
        assert!(s.save_file(&other, &mut &b"not other"[..]).is_err());
        assert!(!s.has_file(&other));
    }

    #[test]
    fn the_ledger_and_reopening() {
        let dir = tempfile::tempdir().unwrap();
        {
            let s = Store::open(dir.path()).unwrap();
            Ledger::put(&s, "server-key", "abc").unwrap();
            s.put("todo", "t1", json!({ "title": "Bins" }), 0).unwrap();
        }
        let s = Store::open(dir.path()).unwrap();
        assert_eq!(
            Ledger::get(&s, "server-key").unwrap().as_deref(),
            Some("abc")
        );
        assert_eq!(s.list("todo").unwrap().len(), 1);
        Ledger::remove(&s, "server-key").unwrap();
        assert_eq!(Ledger::get(&s, "server-key").unwrap(), None);
    }
}
