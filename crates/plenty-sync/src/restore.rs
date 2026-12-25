//! Your own things back on the phone after a reinstall, the new app ID or a new phone (the Kotlin `ConnectRestore`,
//! protocol.md "Move"). The server says where this app can take things back from; everything of yours from there is
//! made again on the phone (parents first), then moved onto this install's name on the server with its history,
//! sharing and what's inside it. It also puts back things of this install's own name that aren't on the phone.
//!
//! Every app that syncs its own things runs it at the start of each sync, before sending: it does nothing unless
//! there's something to take back.

use std::collections::{BTreeMap, HashMap, HashSet};

use plenty_model::record::Record;
use plenty_model::source::RestoreApp;
use serde_json::{json, Map, Value};

use crate::client::Client;
use crate::error::SyncError;

/// How many syncs a source with failures is looked at again before it's left.
pub const MAX_TRIES: i64 = 5;
const OWN: &str = "own";
/// The fields that name another record (the server's `REFERS`).
const REFS: &[&str] = &[
    "calendar", "listId", "folder", "group", "recipe", "homeId", "parentId",
];

/// What came back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restored {
    /// Things taken back.
    pub restored: usize,
    /// Things that couldn't be.
    pub failed: usize,
}

/// Everything the restore brought down to look through, for the round's first pull (Plenty Core 0.34.6): the pull
/// then starts where the restore stopped, so a new phone's things come down once, not twice.
#[derive(Debug, Clone, Default)]
pub(crate) struct Fetched {
    /// The newest of each record, but the ones moved onto this install's name (they come down again under it).
    pub records: Vec<Record>,
    /// The server's mark after the last page.
    pub until: i64,
    /// Every page came (none was left for later).
    pub complete: bool,
    /// The collections asked for.
    pub collections: Vec<String>,
}

fn keys(client: &Client, app: &dyn RestoreApp) -> (String, String) {
    let d = client.device_id().unwrap_or_default();
    let c = app.restore_collections().join(",");
    (
        format!("connect.restore.own_{d}_{c}"),
        format!("connect.restore.done_{d}_{c}"),
    )
}

fn done_set(client: &Client, key: &str) -> Vec<String> {
    client
        .ledger()
        .get(key)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Parents before what's in them: the app's collections in order, and in each, lists, folders and groups first.
fn order(app_collections: &[String], r: &Record) -> usize {
    let kind = r.data.get("kind").and_then(Value::as_str);
    let container = matches!(kind, Some("list" | "folder" | "group"));
    app_collections.iter().position(|c| *c == r.c).unwrap_or(0) * 2 + usize::from(!container)
}

/// The data with references to moved records naming their new ids.
fn renamed(data: &Value, moved: &BTreeMap<String, String>) -> Value {
    let Value::Object(map) = data else {
        return data.clone();
    };
    if moved.is_empty() {
        return data.clone();
    }
    let out: Map<String, Value> = map
        .iter()
        .map(|(k, v)| {
            let to = v
                .as_str()
                .filter(|_| REFS.contains(&k.as_str()))
                .and_then(|s| moved.get(s));
            (
                k.clone(),
                to.map(|t| Value::String(t.clone()))
                    .unwrap_or_else(|| v.clone()),
            )
        })
        .collect();
    Value::Object(out)
}

/// Brings a Kotlin app's restore notes across (its `plenty_connect_restore` preferences, each as
/// `plenty_store::takeover::Pref::plain` gives it): `own_…` done becomes "1", `done_…` the list of old installs
/// already taken back. So a takeover never takes back again what the old app already did. Returns how many came.
pub fn take_over(
    ledger: &dyn plenty_model::source::Ledger,
    old: &BTreeMap<String, Value>,
) -> Result<usize, SyncError> {
    let mut n = 0;
    for (k, v) in old {
        let text = if k.starts_with("own_") {
            if v.as_bool() != Some(true) {
                continue;
            }
            "1".to_string()
        } else if k.starts_with("done_") {
            let Some(list) = v.as_array() else { continue };
            let list: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
            serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
        } else {
            continue;
        };
        ledger
            .put(&format!("connect.restore.{k}"), &text)
            .map_err(SyncError::store)?;
        n += 1;
    }
    Ok(n)
}

impl Client {
    /// Whether [Client::restore] has anything to do.
    pub fn restore_needed(&self, app: &dyn RestoreApp) -> bool {
        if !self.is_joined() {
            return false;
        }
        let (own, done) = keys(self, app);
        if self.ledger().get(&own).ok().flatten().is_none() {
            return true;
        }
        let done = done_set(self, &done);
        self.restore_sources()
            .iter()
            .any(|s| !done.contains(&s.prefix))
    }

    /// Takes your things back if there's anything to take.
    pub fn restore(&self, app: &dyn RestoreApp) -> Result<Restored, SyncError> {
        self.restore_keeping(app).map(|(r, _)| r)
    }

    /// [`Client::restore`], keeping what it brought down for the round's first pull.
    pub(crate) fn restore_keeping(
        &self,
        app: &dyn RestoreApp,
    ) -> Result<(Restored, Option<Fetched>), SyncError> {
        // an app with nothing it restores asks for nothing (the server refuses an empty list of collections)
        if app.restore_collections().is_empty() || !self.restore_needed(app) {
            return Ok((Restored::default(), None));
        }
        let (Some(me), Some(own)) = (self.person_id(), self.prefix()) else {
            return Ok((Restored::default(), None));
        };
        let sources: HashSet<String> = self
            .restore_sources()
            .into_iter()
            .map(|s| s.prefix)
            .collect();
        let (own_key, done_key) = keys(self, app);
        let check_own = self.ledger().get(&own_key).ok().flatten().is_none();
        let cols = app.restore_collections();

        // 1. everything of yours in this app's collections, from the start; the newest of each record (found by a
        // map: looking through the list for each one took minutes for a phone's twenty thousand texts)
        let mut latest: Vec<Record> = Vec::new();
        let mut at: HashMap<(String, String), usize> = HashMap::new();
        let mut since = 0i64;
        let mut complete = false;
        for _ in 0..200 {
            // as the round's pull asks (Plenty Core 0.34.7): a delete made from Plenty Connect only comes too
            let path = crate::engine::page_path(&cols, since);
            let a = self.call_sync("GET", &path, None)?;
            for ch in a
                .get("changes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let Ok(r) = serde_json::from_value::<Record>(ch.clone()) else {
                    continue;
                };
                match at.get(&(r.c.clone(), r.id.clone())) {
                    Some(&i) => {
                        if let Some(slot) = latest.get_mut(i) {
                            *slot = r;
                        }
                    }
                    None => {
                        at.insert((r.c.clone(), r.id.clone()), latest.len());
                        latest.push(r);
                    }
                }
            }
            let until = a.get("until").and_then(Value::as_i64).unwrap_or(since);
            if a.get("more").and_then(Value::as_bool) != Some(true) || until <= since {
                complete = true;
                since = until.max(since);
                break;
            }
            since = until;
        }
        let source_of = |id: &str| {
            id.get(..13)
                .filter(|p| sources.contains(*p))
                .map(str::to_string)
        };
        let mut todo: Vec<Record> = latest
            .iter()
            .filter(|r| {
                if r.deleted || !r.data.is_object() || r.owner != me {
                    return false;
                }
                if source_of(&r.id).is_some() {
                    return true;
                }
                check_own
                    && r.id
                        .strip_prefix(&own)
                        .is_some_and(|local| !app.is_here(r, local))
            })
            .cloned()
            .collect();
        todo.sort_by_key(|r| (order(&cols, r), r.rev));

        // 2. each made again (parents first), then moved onto this install's name
        let mut moved: BTreeMap<String, String> = BTreeMap::new();
        let mut result = Restored::default();
        let mut failed_from: HashSet<String> = HashSet::new();
        let mut batch: Vec<(Record, String, String)> = Vec::new();
        let flush = |batch: &mut Vec<(Record, String, String)>,
                     moved: &mut BTreeMap<String, String>,
                     result: &mut Restored,
                     failed_from: &mut HashSet<String>| {
            if batch.is_empty() {
                return;
            }
            let moves: Vec<Value> = batch
                .iter()
                .map(|(r, _, to)| json!({ "c": r.c, "from": r.id, "to": to }))
                .collect();
            // the server couldn't be reached part way: every one is taken back and tried again next time
            let results = self
                .call("POST", "/api/v1/move", Some(&json!({ "moves": moves })))
                .ok()
                .and_then(|a| a.get("results").and_then(Value::as_array).cloned())
                .unwrap_or_default();
            for (i, (r, local, to)) in batch.drain(..).enumerate() {
                let res = results.get(i);
                if res.and_then(|x| x.get("ok")).and_then(Value::as_bool) == Some(true) {
                    app.moved(
                        &r.c,
                        &to,
                        res.and_then(|x| x.get("rev"))
                            .and_then(Value::as_i64)
                            .unwrap_or(0),
                    );
                    moved.insert(r.id.clone(), to);
                    result.restored += 1;
                } else {
                    result.failed += 1;
                    failed_from.insert(source_of(&r.id).unwrap_or_else(|| OWN.to_string()));
                    app.discard(&r, &local);
                }
            }
        };
        let mut last_order = usize::MAX;
        for r0 in todo {
            let o = order(&cols, &r0);
            if o != last_order {
                flush(&mut batch, &mut moved, &mut result, &mut failed_from);
            }
            last_order = o;
            let mut r = r0.clone();
            r.data = renamed(&r0.data, &moved);
            let Some(local) = app.restore(&r) else {
                result.failed += 1;
                failed_from.insert(source_of(&r0.id).unwrap_or_else(|| OWN.to_string()));
                continue;
            };
            let to = format!("{own}{local}");
            batch.push((r, local, to));
            if batch.len() >= 500 {
                flush(&mut batch, &mut moved, &mut result, &mut failed_from);
            }
        }
        flush(&mut batch, &mut moved, &mut result, &mut failed_from);

        // 3. each source once; one with failures again next sync, up to MAX_TRIES times
        let ledger = self.ledger();
        let mut done = done_set(self, &done_key);
        let mut all: Vec<String> = sources.into_iter().collect();
        if check_own {
            all.push(OWN.to_string());
        }
        for src in all {
            let tries_key = format!("connect.restore.tries_{done_key}_{src}");
            let tries: i64 = ledger
                .get(&tries_key)
                .ok()
                .flatten()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            if !failed_from.contains(&src) || tries + 1 >= MAX_TRIES {
                if src == OWN {
                    ledger.put(&own_key, "1").map_err(SyncError::store)?;
                } else if !done.contains(&src) {
                    done.push(src);
                }
                ledger.remove(&tries_key).map_err(SyncError::store)?;
            } else {
                ledger
                    .put(&tries_key, &(tries + 1).to_string())
                    .map_err(SyncError::store)?;
            }
        }
        ledger
            .put(&done_key, &serde_json::to_string(&done).unwrap_or_default())
            .map_err(SyncError::store)?;
        if result.restored > 0 {
            let _ = self.hello();
        }
        let fetched = Fetched {
            records: latest
                .into_iter()
                .filter(|r| !moved.contains_key(&r.id))
                .collect(),
            until: since,
            complete,
            collections: cols,
        };
        Ok((result, Some(fetched)))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn references_follow_moved_records() {
        let moved =
            BTreeMap::from([("dev_old00000.c1".to_string(), "dev_new00000.c1".to_string())]);
        let d = renamed(
            &json!({ "calendar": "dev_old00000.c1", "title": "dev_old00000.c1" }),
            &moved,
        );
        assert_eq!(
            d,
            json!({ "calendar": "dev_new00000.c1", "title": "dev_old00000.c1" })
        );
    }
}
