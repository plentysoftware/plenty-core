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

pub mod takeover;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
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

/// One app's store.
pub struct Store {
    db: Mutex<Connection>,
    files: PathBuf,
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
        Ok(Store {
            db: Mutex::new(db),
            files: dir.join("files"),
        })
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

    fn with_data((mut s, text): (Stored, String)) -> Result<Stored, StoreError> {
        s.data = serde_json::from_str(&text).map_err(|_| StoreError::Damaged)?;
        Ok(s)
    }

    const COLUMNS: &'static str =
        "coll, id, rev, owner, share, deleted, deleted_at, here_only, data";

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
        found.map(Self::with_data).transpose()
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
        rows.map(|r| Self::with_data(r?)).collect()
    }

    /// Makes or replaces a record's data, as the app writes it. It's marked to be sent.
    pub fn put(
        &self,
        collection: &str,
        id: &str,
        data: Value,
        _now: i64,
    ) -> Result<(), StoreError> {
        let db = self.db();
        let mark = Self::next_mark(&db)?;
        let text = serde_json::to_string(&data).map_err(|_| StoreError::Damaged)?;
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

    /// Whether a file is kept here.
    pub fn has_file(&self, hash: &FileHash) -> bool {
        self.file_path(hash).is_file()
    }
}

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
                Some(serde_json::from_str(&text).map_err(|_| StoreError::Damaged)?)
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
        let text = serde_json::to_string(&record.data).map_err(|_| StoreError::Damaged)?;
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
