//! Removed on this phone only (Plenty Core 0.34.6; Declan, 24 Dec 2026): a delete on the phone stays on the phone
//! unless the person turns on "Deletes reach Plenty Connect" for that kind (off by default, in every synced app; the
//! Standard 4.9.0 §6.7b). The app takes the thing off the phone without telling the server (its store's `forget`,
//! or Talk's own stores) and keeps its id here, so the round never brings it down again; a delete that comes from the
//! server still goes through. [`bring_back`] takes ids off the list, and the next round brings them down again.

use std::collections::{BTreeMap, BTreeSet};

use crate::client::Client;
use crate::error::SyncError;
use crate::round::SyncApp;

const KEY: &str = "connect.removed_here.";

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

/// The ids of a collection removed on this phone only.
pub fn ids(client: &Client, collection: &str) -> BTreeSet<String> {
    read(client, collection)
}

/// Whether one record was removed on this phone only.
pub fn has(client: &Client, collection: &str, id: &str) -> bool {
    read(client, collection).contains(id)
}

/// Keeps these ids as removed on this phone only: the round never brings them down again.
pub fn remove_here(client: &Client, collection: &str, removed: &[String]) -> Result<(), SyncError> {
    let mut set = read(client, collection);
    set.extend(removed.iter().cloned());
    write(client, collection, &set)
}

/// Takes ids off the list; the next round brings everything of the app's down again once, so they come back (what
/// hasn't changed is only written again). Whether any was on it.
pub fn bring_back(app: &dyn SyncApp, collection: &str, back: &[String]) -> Result<bool, SyncError> {
    let client = app.client();
    let mut set = read(client, collection);
    let before = set.len();
    for id in back {
        set.remove(id);
    }
    if set.len() == before {
        return Ok(false);
    }
    write(client, collection, &set)?;
    let names = crate::kinds::in_order(&app.collections());
    crate::engine::Engine::new(client, app.source()).reset_pull(&names)?;
    Ok(true)
}

/// Every collection's list, for a round.
pub(crate) fn all(client: &Client, collections: &[String]) -> BTreeMap<String, BTreeSet<String>> {
    collections
        .iter()
        .map(|c| (c.clone(), read(client, c)))
        .filter(|(_, set)| !set.is_empty())
        .collect()
}

/// Takes ids the server deleted off the list (nothing is left to keep away).
pub(crate) fn gone(client: &Client, gone: &[(String, String)]) -> Result<(), SyncError> {
    let mut by: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (c, id) in gone {
        by.entry(c.as_str()).or_default().push(id.as_str());
    }
    for (c, ids) in by {
        let mut set = read(client, c);
        for id in ids {
            set.remove(id);
        }
        write(client, c, &set)?;
    }
    Ok(())
}
