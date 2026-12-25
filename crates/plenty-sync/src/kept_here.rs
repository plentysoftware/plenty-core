//! Kept on this phone after a delete from Plenty Connect only (Plenty Core 0.34.7; Plenty Connect 0.35.5's
//! `delete-kept`): the person deleted things on the web page "From Plenty Connect only", so each phone keeps its
//! copy. The round asks with `kept=1`, and such a delete comes down as `deleted: true, gone: "kept"`: the phone keeps
//! its copy as it is (the delete's rev is never taken), keeps the id here, and never sends it again. A send the
//! server answers with `dropped: true` (an older Core's, or one made before the delete came down) lands here too.
//! When the thing comes back to life on the server (put back from Recently deleted), it comes down as an ordinary
//! change: it goes off this list and syncs as before.
//!
//! The other way round from [`crate::removed_here`]: there the phone lets go and the server keeps it; here the
//! server let go and the phone keeps it.

use std::collections::{BTreeMap, BTreeSet};

use plenty_model::record::Record;

use crate::client::Client;
use crate::error::SyncError;

const KEY: &str = "connect.kept_here.";

/// What the server says for a delete made from Plenty Connect only.
pub const GONE_KEPT: &str = "kept";

fn read(client: &Client, collection: &str) -> BTreeSet<String> {
    client
        .ledger()
        .get(&format!("{KEY}{collection}"))
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write(client: &Client, collection: &str, set: &BTreeSet<String>) -> Result<(), SyncError> {
    let key = format!("{KEY}{collection}");
    let ledger = client.ledger();
    if set.is_empty() {
        return ledger.remove(&key).map_err(SyncError::store);
    }
    let text = serde_json::to_string(set).unwrap_or_else(|_| "[]".into());
    ledger.put(&key, &text).map_err(SyncError::store)
}

/// Whether a change from the server is a delete made from Plenty Connect only (`gone: "kept"`).
pub fn is_kept_delete(record: &Record) -> bool {
    record.deleted && record.gone.as_deref() == Some(GONE_KEPT)
}

/// The ids of a collection kept on this phone only after a delete from Plenty Connect only.
pub fn ids(client: &Client, collection: &str) -> BTreeSet<String> {
    read(client, collection)
}

/// Whether one record is kept on this phone only after a delete from Plenty Connect only.
pub fn has(client: &Client, collection: &str, id: &str) -> bool {
    read(client, collection).contains(id)
}

/// Every collection's list, for a round.
pub(crate) fn all(client: &Client, collections: &[String]) -> BTreeMap<String, BTreeSet<String>> {
    collections
        .iter()
        .map(|c| (c.clone(), read(client, c)))
        .filter(|(_, set)| !set.is_empty())
        .collect()
}

/// What a pull found, in the order it came: each id to keep here (`true`), or back to life on the server (`false`).
#[derive(Debug, Default)]
pub(crate) struct Found {
    seen: Vec<(String, String, bool)>,
}

impl Found {
    /// Notes one change from the server; true when it's a delete made from Plenty Connect only (not to be applied).
    pub(crate) fn note(&mut self, record: &Record) -> bool {
        let kept = is_kept_delete(record);
        if kept || !record.deleted {
            self.seen.push((record.c.clone(), record.id.clone(), kept));
        }
        kept
    }

    /// Writes what was found, a collection at a time (the last word on each id wins).
    pub(crate) fn save(&self, client: &Client) -> Result<(), SyncError> {
        let mut by: BTreeMap<&str, Vec<(&str, bool)>> = BTreeMap::new();
        for (c, id, keep) in &self.seen {
            by.entry(c.as_str()).or_default().push((id.as_str(), *keep));
        }
        for (c, ids) in by {
            let mut set = read(client, c);
            let mut changed = false;
            for (id, keep) in ids {
                changed |= if keep {
                    set.insert(id.to_string())
                } else {
                    set.remove(id)
                };
            }
            if changed {
                write(client, c, &set)?;
            }
        }
        Ok(())
    }
}

/// Keeps these ids here: the server answered their send with `dropped: true`.
pub(crate) fn keep(client: &Client, kept: &[(String, String)]) -> Result<(), SyncError> {
    let mut found = Found::default();
    for (c, id) in kept {
        found.seen.push((c.clone(), id.clone(), true));
    }
    found.save(client)
}
