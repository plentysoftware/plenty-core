//! Every change kept for a while, so any of it can be undone (Plenty Core 0.35.0, C2; design pages 18, 24 and 90):
//! before a record changes here or from sync, the version it had is kept with when, where from (this phone or
//! synced) and the bulk change it was part of. One thing can be brought back to an earlier version, a whole bulk
//! change undone, or a kind put back to how it was at a moment. Bringing back is itself kept, so it can be undone.
//!
//! Versions stay [`KEEP_DEFAULT_HOURS`] (7 days) by default; the person picks 24 hours to 30 days
//! ([`KEEP_CHOICES_HOURS`]), and the app calls [`Store::tidy_history`] with it (as it empties the bin).
//!
//! ```
//! use plenty_store::Store;
//! use serde_json::json;
//! let dir = tempfile::tempdir().unwrap();
//! let s = Store::open(dir.path()).unwrap();
//! s.put("contacts", "ava", json!({ "mobile": "0491 570 101" }), 1_000).unwrap();
//! s.put("contacts", "ava", json!({ "mobile": "0491 570 110" }), 2_000).unwrap();
//! let versions = s.history("contacts", "ava").unwrap();
//! assert_eq!(versions[0].data, Some(json!({ "mobile": "0491 570 101" })));
//! s.bring_back(versions[0].n, 3_000).unwrap();
//! assert_eq!(s.get("contacts", "ava").unwrap().unwrap().data["mobile"], "0491 570 101");
//! ```

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use plenty_crypto::atrest;
use plenty_crypto::keys::Key;

use crate::{label, open_sealed, Store, StoreError};

/// How long versions are kept unless the person picks another (7 days), and the choices (24 hours to 30 days).
pub use plenty_model::limits::{
    HISTORY_CHOICES_HOURS as KEEP_CHOICES_HOURS, HISTORY_DEFAULT_HOURS as KEEP_DEFAULT_HOURS,
};
const HOUR_MS: i64 = 3_600_000;
/// The ledger key holding the bulk change under way.
const BATCH: &str = "plenty.history.batch";

/// How long versions are kept for a chosen number of hours, kept within 24 hours and 30 days.
///
/// ```
/// assert_eq!(plenty_store::history::keep_ms(1), 24 * 3_600_000);
/// assert_eq!(plenty_store::history::keep_ms(10_000), 30 * 24 * 3_600_000);
/// ```
pub fn keep_ms(hours: i64) -> i64 {
    hours.clamp(24, 30 * 24) * HOUR_MS
}

/// Where a change came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Made on this phone.
    Here,
    /// Synced from another phone or Plenty Connect.
    Synced,
}

/// A record as it was before one change.
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// Its number, for [`Store::bring_back`].
    pub n: i64,
    /// The collection.
    pub collection: String,
    /// The record's id.
    pub id: String,
    /// Its data then; None when it wasn't there yet (bringing that back deletes it).
    pub data: Option<Value>,
    /// Whether it was in the bin then.
    pub deleted: bool,
    /// When it changed from this (ms).
    pub at: i64,
    /// Where the change came from.
    pub from: Origin,
    /// The bulk change it was part of, if any.
    pub batch: Option<String>,
}

/// A bulk change, for Restore's "Big changes this week" with Undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigChange {
    /// What the app called it when it began ([`Store::begin_batch`]).
    pub batch: String,
    /// How many things it changed.
    pub count: usize,
    /// When it began (ms).
    pub at: i64,
}

/// The top-level fields that differ between a version and what came after it (None: nothing; the record was
/// made or gone), in the order the earlier one has them, then those only the later one has.
pub fn what_changed(before: Option<&Value>, after: Option<&Value>) -> Vec<String> {
    let empty = serde_json::Map::new();
    let a = before.and_then(Value::as_object).unwrap_or(&empty);
    let b = after.and_then(Value::as_object).unwrap_or(&empty);
    let mut out: Vec<String> = a
        .iter()
        .filter(|(k, v)| b.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .collect();
    out.extend(b.keys().filter(|k| !a.contains_key(*k)).cloned());
    out
}

/// Makes the history table (from [`Store::open`]).
pub(crate) fn ensure(db: &Connection) -> Result<(), StoreError> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS history (
           n INTEGER PRIMARY KEY AUTOINCREMENT, coll TEXT NOT NULL, id TEXT NOT NULL, data TEXT,
           deleted INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL, synced INTEGER NOT NULL DEFAULT 0, batch TEXT);
         CREATE INDEX IF NOT EXISTS history_record ON history (coll, id, n);
         CREATE INDEX IF NOT EXISTS history_at ON history (at);",
    )?;
    Ok(())
}

/// Keeps the version a record has now, before it changes to `new_data` (None: only its place in the bin changes)
/// and `new_deleted`. Nothing is kept when nothing changes, or when a synced change gives way to one waiting here.
pub(crate) fn keep(
    db: &Connection,
    coll: &str,
    id: &str,
    new_data: Option<&str>,
    new_deleted: bool,
    at: i64,
    from: Origin,
) -> Result<(), StoreError> {
    let now: Option<(String, i64, bool)> = db
        .query_row(
            "SELECT data, deleted, changed > sent FROM records WHERE coll = ?1 AND id = ?2",
            params![coll, id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let batch: Option<String> = db
        .query_row(
            "SELECT value FROM ledger WHERE key = ?1",
            params![BATCH],
            |r| r.get(0),
        )
        .optional()?;
    let synced = i64::from(from == Origin::Synced);
    match now {
        // a synced thing new to this phone has nothing before it worth keeping (a first sync would double the store)
        None if new_deleted || from == Origin::Synced => Ok(()),
        None => {
            db.execute(
                "INSERT INTO history (coll, id, data, deleted, at, synced, batch) VALUES (?1, ?2, NULL, 0, ?3, ?4, ?5)",
                params![coll, id, at, synced, batch],
            )?;
            Ok(())
        }
        Some((data, deleted, waiting)) => {
            let deleted = deleted != 0;
            let same = deleted == new_deleted && new_data.is_none_or(|d| d == data);
            if same || (from == Origin::Synced && waiting) {
                return Ok(());
            }
            db.execute(
                "INSERT INTO history (coll, id, data, deleted, at, synced, batch) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![coll, id, data, i64::from(deleted), at, synced, batch],
            )?;
            Ok(())
        }
    }
}

fn version(r: &rusqlite::Row<'_>) -> rusqlite::Result<(Version, Option<String>)> {
    Ok((
        Version {
            n: r.get(0)?,
            collection: r.get(1)?,
            id: r.get(2)?,
            data: None,
            deleted: r.get::<_, i64>(4)? != 0,
            at: r.get(5)?,
            from: if r.get::<_, i64>(6)? != 0 {
                Origin::Synced
            } else {
                Origin::Here
            },
            batch: r.get(7)?,
        },
        r.get(3)?,
    ))
}

/// Seals every version kept plain (Lock the data on this phone, Plenty Core 0.35.0, C4: [`Store::lock_data`]),
/// under the same label as its record. How many it sealed.
pub(crate) fn seal_all(db: &Connection, key: &Key) -> Result<usize, StoreError> {
    let plain = texts(db, "substr(data, 1, 3) <> 's1:'")?;
    let tx = db.unchecked_transaction()?;
    for (n, coll, id, text) in &plain {
        let sealed =
            atrest::seal_text(key, text, &label(coll, id)).map_err(|_| StoreError::Damaged)?;
        tx.execute(
            "UPDATE history SET data = ?2 WHERE n = ?1",
            params![n, sealed],
        )?;
    }
    tx.commit()?;
    Ok(plain.len())
}

/// Opens every sealed version back to plain ([`Store::unlock_data`]). How many it opened.
pub(crate) fn open_all(db: &Connection, key: &Key) -> Result<usize, StoreError> {
    let sealed = texts(db, "substr(data, 1, 3) = 's1:'")?;
    let tx = db.unchecked_transaction()?;
    for (n, coll, id, text) in &sealed {
        let plain = open_sealed(key, coll, id, text)?;
        tx.execute(
            "UPDATE history SET data = ?2 WHERE n = ?1",
            params![n, plain],
        )?;
    }
    tx.commit()?;
    Ok(sealed.len())
}

fn texts(db: &Connection, which: &str) -> Result<Vec<(i64, String, String, String)>, StoreError> {
    let sql = format!("SELECT n, coll, id, data FROM history WHERE data IS NOT NULL AND {which}");
    let mut stmt = db.prepare(&sql)?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

const COLUMNS: &str = "n, coll, id, data, deleted, at, synced, batch";

impl Store {
    /// A version's data read back: opened when sealed (which needs the data key).
    fn version_data(
        &self,
        (mut v, text): (Version, Option<String>),
    ) -> Result<Version, StoreError> {
        v.data = match text {
            Some(t) => Some(self.read_text(&v.collection, &v.id, &t)?),
            None => None,
        };
        Ok(v)
    }

    /// Starts a bulk change ("Deleted 2,500 contacts", "Brought in 312 from a .vcf file"): every change until
    /// [`Store::end_batch`] is part of it, so it can be undone in one tap. Returns its name as kept.
    pub fn begin_batch(&self, what: &str, now: i64) -> Result<String, StoreError> {
        let name = format!("{now}:{}", what.trim());
        let db = self.db();
        db.execute(
            "INSERT INTO ledger (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![BATCH, name],
        )?;
        Ok(name)
    }

    /// Ends the bulk change under way.
    pub fn end_batch(&self) -> Result<(), StoreError> {
        let db = self.db();
        db.execute("DELETE FROM ledger WHERE key = ?1", params![BATCH])?;
        Ok(())
    }

    /// A record's earlier versions, newest first ("Ava's change history").
    pub fn history(&self, collection: &str, id: &str) -> Result<Vec<Version>, StoreError> {
        let db = self.db();
        let sql =
            format!("SELECT {COLUMNS} FROM history WHERE coll = ?1 AND id = ?2 ORDER BY n DESC");
        let mut stmt = db.prepare(&sql)?;
        let rows = stmt.query_map(params![collection, id], version)?;
        rows.map(|r| self.version_data(r?)).collect()
    }

    /// Every version kept since `since` (ms), newest first, in one collection or all (None): the recycle bin's
    /// "Changed: mobile number" lines beside what was deleted.
    pub fn changes_since(
        &self,
        collection: Option<&str>,
        since: i64,
    ) -> Result<Vec<Version>, StoreError> {
        let db = self.db();
        let sql = format!(
            "SELECT {COLUMNS} FROM history WHERE at >= ?1 AND (?2 IS NULL OR coll = ?2) ORDER BY n DESC"
        );
        let mut stmt = db.prepare(&sql)?;
        let rows = stmt.query_map(params![since, collection], version)?;
        rows.map(|r| self.version_data(r?)).collect()
    }

    /// The bulk changes since `since`, newest first, each with how many things it changed.
    pub fn big_changes(&self, since: i64) -> Result<Vec<BigChange>, StoreError> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT batch, COUNT(DISTINCT coll || char(31) || id), MIN(at) FROM history
             WHERE batch IS NOT NULL AND at >= ?1 GROUP BY batch ORDER BY MIN(n) DESC",
        )?;
        let rows = stmt.query_map(params![since], |r| {
            Ok(BigChange {
                batch: r.get(0)?,
                count: usize::try_from(r.get::<_, i64>(1)?).unwrap_or(0),
                at: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Brings one record back to version `n` (the version it has now is kept, so this can be undone too); it's
    /// marked to be sent. A version from before it was made deletes it (to the bin). False when there's no such
    /// version.
    pub fn bring_back(&self, n: i64, now: i64) -> Result<bool, StoreError> {
        let found = {
            let db = self.db();
            let sql = format!("SELECT {COLUMNS} FROM history WHERE n = ?1");
            db.query_row(&sql, params![n], version).optional()?
        };
        let Some(v) = found.map(|r| self.version_data(r)).transpose()? else {
            return Ok(false);
        };
        match &v.data {
            None => self.delete(&v.collection, &v.id, now)?,
            Some(data) => {
                self.put(&v.collection, &v.id, data.clone(), now)?;
                if v.deleted {
                    self.delete(&v.collection, &v.id, now)?;
                }
            }
        }
        Ok(true)
    }

    /// Undoes a whole bulk change: each thing it changed goes back to how it was before it. Returns how many.
    pub fn undo_batch(&self, batch: &str, now: i64) -> Result<usize, StoreError> {
        let firsts: Vec<i64> = {
            let db = self.db();
            let mut stmt =
                db.prepare("SELECT MIN(n) FROM history WHERE batch = ?1 GROUP BY coll, id")?;
            let rows = stmt.query_map(params![batch], |r| r.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let mut done = 0;
        for n in firsts {
            if self.bring_back(n, now)? {
                done += 1;
            }
        }
        Ok(done)
    }

    /// Puts every record of a collection back to how it was at `at` (ms; "Put everything back to…"): each one
    /// changed since then goes back to the version it had. Returns how many.
    pub fn put_back_to(&self, collection: &str, at: i64, now: i64) -> Result<usize, StoreError> {
        let firsts: Vec<i64> = {
            let db = self.db();
            let mut stmt =
                db.prepare("SELECT MIN(n) FROM history WHERE coll = ?1 AND at > ?2 GROUP BY id")?;
            let rows = stmt.query_map(params![collection, at], |r| r.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let mut done = 0;
        for n in firsts {
            if self.bring_back(n, now)? {
                done += 1;
            }
        }
        Ok(done)
    }

    /// Lets go of versions older than `keep_ms` ([`keep_ms`]). Returns how many went.
    pub fn tidy_history(&self, now: i64, keep_ms: i64) -> Result<usize, StoreError> {
        let db = self.db();
        Ok(db.execute(
            "DELETE FROM history WHERE at < ?1",
            params![now.saturating_sub(keep_ms)],
        )?)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use plenty_model::record::Record;
    use plenty_model::source::SyncSource;
    use serde_json::json;

    fn store() -> (Store, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        (Store::open(dir.path()).unwrap(), dir)
    }

    #[test]
    fn each_change_keeps_the_version_before_it() {
        let (s, _d) = store();
        s.put("contacts", "ava", json!({ "mobile": "1" }), 1_000)
            .unwrap();
        s.put("contacts", "ava", json!({ "mobile": "1" }), 1_500)
            .unwrap();
        s.put(
            "contacts",
            "ava",
            json!({ "mobile": "2", "note": "x" }),
            2_000,
        )
        .unwrap();
        s.delete("contacts", "ava", 3_000).unwrap();
        let h = s.history("contacts", "ava").unwrap();
        assert_eq!(h.len(), 3, "the same data again keeps nothing: {h:?}");
        assert_eq!((h[0].deleted, h[0].at), (false, 3_000));
        assert_eq!(h[1].data, Some(json!({ "mobile": "1" })));
        assert_eq!(h[2].data, None, "before it was made");
        assert_eq!(
            what_changed(h[1].data.as_ref(), h[0].data.as_ref()),
            vec!["mobile", "note"]
        );
        assert!(h.iter().all(|v| v.from == Origin::Here));
    }

    #[test]
    fn bringing_back_can_itself_be_undone() {
        let (s, _d) = store();
        s.put("contacts", "ava", json!({ "mobile": "1" }), 1_000)
            .unwrap();
        s.put("contacts", "ava", json!({ "mobile": "2" }), 2_000)
            .unwrap();
        let old = s.history("contacts", "ava").unwrap()[0].n;
        assert!(s.bring_back(old, 3_000).unwrap());
        assert_eq!(
            s.get("contacts", "ava").unwrap().unwrap().data["mobile"],
            "1"
        );
        let today = s.history("contacts", "ava").unwrap()[0].clone();
        assert_eq!(
            today.data,
            Some(json!({ "mobile": "2" })),
            "today's version kept"
        );
        assert!(s.bring_back(today.n, 4_000).unwrap());
        assert_eq!(
            s.get("contacts", "ava").unwrap().unwrap().data["mobile"],
            "2"
        );
        assert!(!s.bring_back(9_999, 5_000).unwrap());
        // brought back means sent again
        assert!(s
            .pending("contacts")
            .unwrap()
            .iter()
            .any(|p| p.change.id == "ava"));
    }

    #[test]
    fn a_bulk_change_is_undone_in_one() {
        let (s, _d) = store();
        for i in 0..5 {
            s.put("contacts", &format!("c{i}"), json!({ "n": i }), 1_000)
                .unwrap();
        }
        let batch = s.begin_batch("Deleted 5 contacts", 2_000).unwrap();
        for i in 0..5 {
            s.delete("contacts", &format!("c{i}"), 2_000).unwrap();
        }
        s.end_batch().unwrap();
        s.put("contacts", "c9", json!({ "n": 9 }), 2_500).unwrap();
        let big = s.big_changes(0).unwrap();
        assert_eq!(
            big,
            vec![BigChange {
                batch: batch.clone(),
                count: 5,
                at: 2_000
            }]
        );
        assert_eq!(s.undo_batch(&batch, 3_000).unwrap(), 5);
        assert_eq!(
            s.list("contacts").unwrap().len(),
            6,
            "all five back, c9 untouched"
        );
        assert!(s.bin("contacts").unwrap().is_empty());
    }

    #[test]
    fn a_kind_goes_back_to_a_moment() {
        let (s, _d) = store();
        s.put("contacts", "a", json!({ "v": 1 }), 1_000).unwrap();
        s.put("contacts", "a", json!({ "v": 2 }), 2_000).unwrap();
        s.put("contacts", "a", json!({ "v": 3 }), 3_000).unwrap();
        s.put("contacts", "b", json!({ "v": 1 }), 2_500).unwrap();
        s.put("notes", "n", json!({ "v": 1 }), 1_000).unwrap();
        s.put("notes", "n", json!({ "v": 2 }), 2_500).unwrap();
        assert_eq!(s.put_back_to("contacts", 1_500, 4_000).unwrap(), 2);
        assert_eq!(s.get("contacts", "a").unwrap().unwrap().data["v"], 1);
        assert!(
            s.get("contacts", "b").unwrap().unwrap().deleted,
            "made after: in the bin"
        );
        assert_eq!(
            s.get("notes", "n").unwrap().unwrap().data["v"],
            2,
            "another kind untouched"
        );
    }

    #[test]
    fn synced_changes_are_kept_too_unless_one_waits_here() {
        let (s, _d) = store();
        s.put("contacts", "ava", json!({ "mobile": "1" }), 1_000)
            .unwrap();
        s.mark_sent("contacts", "ava", 1).unwrap();
        let from_server = |v: &str| Record {
            c: "contacts".into(),
            id: "ava".into(),
            rev: 2,
            owner: "p_1".into(),
            share: "private".into(),
            deleted: false,
            updated: Some(2_000),
            data: json!({ "mobile": v }),
            gone: None,
            other: Default::default(),
        };
        s.apply(&from_server("2")).unwrap();
        let h = s.history("contacts", "ava").unwrap();
        assert_eq!((h[0].from, h[0].at), (Origin::Synced, 2_000));
        assert_eq!(h[0].data, Some(json!({ "mobile": "1" })));
        // a change waiting here wins over the server's, so nothing changed and nothing is kept
        s.put("contacts", "ava", json!({ "mobile": "3" }), 3_000)
            .unwrap();
        let before = s.history("contacts", "ava").unwrap().len();
        s.apply(&from_server("4")).unwrap();
        assert_eq!(s.history("contacts", "ava").unwrap().len(), before);
    }

    #[test]
    fn versions_are_sealed_with_the_data_and_opened_with_it() {
        let (s, _d) = store();
        s.put("contacts", "ava", json!({ "mobile": "1" }), 1_000)
            .unwrap();
        s.put("contacts", "ava", json!({ "mobile": "2" }), 2_000)
            .unwrap();
        let key = Key::from_slice(&[7; 32]).unwrap();
        s.lock_data(key).unwrap();
        let plain_left: i64 = s
            .db()
            .query_row(
                "SELECT COUNT(*) FROM history WHERE data IS NOT NULL AND substr(data, 1, 3) <> 's1:'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(plain_left, 0, "no earlier version stays readable");
        s.put("contacts", "ava", json!({ "mobile": "3" }), 3_000)
            .unwrap();
        let h = s.history("contacts", "ava").unwrap();
        assert_eq!(h[0].data, Some(json!({ "mobile": "2" })));
        assert_eq!(h[1].data, Some(json!({ "mobile": "1" })));
        s.unlock_data().unwrap();
        assert_eq!(
            s.history("contacts", "ava").unwrap()[0].data,
            Some(json!({ "mobile": "2" }))
        );
    }

    #[test]
    fn old_versions_go_after_the_chosen_time() {
        let (s, _d) = store();
        s.put("contacts", "a", json!({ "v": 1 }), 0).unwrap();
        s.put("contacts", "a", json!({ "v": 2 }), 1_000).unwrap();
        let week = keep_ms(KEEP_DEFAULT_HOURS);
        assert_eq!(
            s.tidy_history(week + 500, week).unwrap(),
            1,
            "the first, made at 0"
        );
        assert_eq!(s.history("contacts", "a").unwrap().len(), 1);
        assert_eq!(KEEP_CHOICES_HOURS[2], KEEP_DEFAULT_HOURS);
    }
}
