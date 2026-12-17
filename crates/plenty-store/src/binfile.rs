//! The recycle bin in a backup (Declan, 17 December 2026: every app's backup carries the bin, and restoring puts
//! each thing back in the bin with its own deletion day, never live; anything binned 30 days ago or more stays out).
//! One shared way, so apps stop each keeping the bin inside their own data file: [`write`] makes the Export
//! everything file's `bin.json` entry (`plenty_backup::everything::BIN_FILE`) from the store's bin, and [`restore`]
//! puts it back.
//!
//! The entry is `{"version":1,"bin":[{"collection":"notes","id":"n1","deleted_at":1700000000000,"data":{…}}]}`.
//! Restoring never changes anything already on this phone: an id the store has, live or in the bin, is left as it is.
//!
//! ```
//! use plenty_store::{binfile, Store};
//! let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
//! let old = Store::open(a.path()).unwrap();
//! old.put("notes", "n1", serde_json::json!({ "title": "Shopping" }), 1_000).unwrap();
//! old.delete("notes", "n1", 2_000).unwrap();
//! let bytes = binfile::write(&old, &["notes"], 3_000).unwrap();
//! let new = Store::open(b.path()).unwrap();
//! assert_eq!(binfile::restore(&new, &bytes, &["notes"], 4_000).unwrap(), 1);
//! assert_eq!(new.bin("notes").unwrap()[0].deleted_at, Some(2_000));
//! ```

use serde_json::{json, Value};

use crate::{Store, StoreError, BIN_DAYS, DAY_MS};

/// The entry's version.
pub const VERSION: i64 = 1;

/// Whether something binned at `deleted_at` is still within the bin's 30 days at `now`.
fn fresh(deleted_at: i64, now: i64) -> bool {
    deleted_at > now.saturating_sub(BIN_DAYS * DAY_MS)
}

/// The `bin.json` entry for `collections`: everything in their bins binned less than 30 days before `now`, with its
/// collection, id, data and deletion day (ms).
pub fn write(store: &Store, collections: &[&str], now: i64) -> Result<Vec<u8>, StoreError> {
    let mut items = Vec::new();
    for c in collections {
        for s in store.bin(c)? {
            let Some(at) = s.deleted_at.filter(|at| fresh(*at, now)) else {
                continue;
            };
            items.push(json!({
                "collection": s.collection,
                "id": s.id,
                "deleted_at": at,
                "data": s.data,
            }));
        }
    }
    serde_json::to_vec(&json!({ "version": VERSION, "bin": items }))
        .map_err(|_| StoreError::Damaged)
}

/// Puts a backup's `bin.json` back into the bin: each thing in one of `collections` (others are left out) that the
/// store hasn't got, live or binned, goes into the bin with its own deletion day; anything binned 30 days or more
/// before `now` stays out. Returns how many went in. A file that isn't a bin entry is [`StoreError::Damaged`];
/// an item missing its id, collection, day or data is passed over.
pub fn restore(
    store: &Store,
    bytes: &[u8],
    collections: &[&str],
    now: i64,
) -> Result<usize, StoreError> {
    let v: Value = serde_json::from_slice(bytes).map_err(|_| StoreError::Damaged)?;
    let Some(items) = v.get("bin").and_then(Value::as_array) else {
        return Err(StoreError::Damaged);
    };
    let mut put = 0;
    for item in items {
        let (Some(c), Some(id), Some(at), Some(data)) = (
            item.get("collection").and_then(Value::as_str),
            item.get("id").and_then(Value::as_str),
            item.get("deleted_at").and_then(Value::as_i64),
            item.get("data").filter(|d| d.is_object()),
        ) else {
            continue;
        };
        if id.is_empty() || !collections.contains(&c) || !fresh(at, now) {
            continue;
        }
        if store.get(c, id)?.is_some() {
            continue;
        }
        store.put(c, id, data.clone(), now)?;
        store.delete(c, id, at)?;
        put += 1;
    }
    Ok(put)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path()).unwrap();
        (dir, s)
    }

    #[test]
    fn the_bin_goes_in_the_backup_and_comes_back_to_the_bin() {
        let now = 100 * DAY_MS;
        let (_a, old) = store();
        old.put("notes", "live", json!({ "t": "kept" }), 1).unwrap();
        old.put(
            "notes",
            "binned",
            json!({ "t": "binned", "extra": [1, 2] }),
            1,
        )
        .unwrap();
        old.delete("notes", "binned", now - 2 * DAY_MS).unwrap();
        old.put("notes", "old", json!({ "t": "too old" }), 1)
            .unwrap();
        old.delete("notes", "old", now - 30 * DAY_MS).unwrap();
        old.put("tags", "t1", json!({ "name": "home" }), 1).unwrap();
        old.delete("tags", "t1", now - DAY_MS).unwrap();
        old.put("other", "o1", json!({}), 1).unwrap();
        old.delete("other", "o1", now - DAY_MS).unwrap();

        let bytes = write(&old, &["notes", "tags"], now).unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["version"], 1);
        // only the bin, only these collections, only within 30 days
        assert_eq!(v["bin"].as_array().unwrap().len(), 2);

        let (_b, new) = store();
        // already here, live: left as it is
        new.put("tags", "t1", json!({ "name": "mine" }), 1).unwrap();
        assert_eq!(restore(&new, &bytes, &["notes", "tags"], now).unwrap(), 1);
        let back = new.get("notes", "binned").unwrap().unwrap();
        assert!(back.deleted);
        assert_eq!(back.deleted_at, Some(now - 2 * DAY_MS));
        assert_eq!(back.data, json!({ "t": "binned", "extra": [1, 2] }));
        assert!(new.list("notes").unwrap().is_empty(), "never live");
        let t = new.get("tags", "t1").unwrap().unwrap();
        assert!(!t.deleted);
        assert_eq!(t.data["name"], "mine");
        // again: nothing doubled
        assert_eq!(restore(&new, &bytes, &["notes", "tags"], now).unwrap(), 0);
        // later, past its 30 days: stays out
        let (_c, late) = store();
        assert_eq!(
            restore(&late, &bytes, &["notes"], now + 29 * DAY_MS).unwrap(),
            0
        );
    }

    #[test]
    fn outside_input_never_crashes() {
        let (_d, s) = store();
        assert!(matches!(
            restore(&s, b"not json", &["notes"], 1),
            Err(StoreError::Damaged)
        ));
        assert!(matches!(
            restore(&s, b"[]", &["notes"], 1),
            Err(StoreError::Damaged)
        ));
        let odd = json!({ "version": 1, "bin": [
            { "collection": "notes", "id": "", "deleted_at": 1, "data": {} },
            { "collection": "notes", "id": "a", "deleted_at": "x", "data": {} },
            { "collection": "notes", "id": "b", "deleted_at": 1, "data": "text" },
            { "collection": "secrets", "id": "c", "deleted_at": 1, "data": {} },
            7
        ]});
        assert_eq!(
            restore(&s, &serde_json::to_vec(&odd).unwrap(), &["notes"], 1).unwrap(),
            0
        );
        // an empty bin is a good entry
        let (_e, empty) = store();
        let bytes = write(&empty, &["notes"], 1).unwrap();
        assert_eq!(restore(&s, &bytes, &["notes"], 1).unwrap(), 0);
    }
}
