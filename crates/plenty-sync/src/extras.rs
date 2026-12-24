//! Syncing a family store (Plenty Core 0.34.3; Talk's TALK-05): an app's extras collection (`talk-extras`) goes
//! through the one round like any other, as a [`Kind::Things`](crate::kinds::Kind) collection. Its records are the
//! person's own (`<person id>.<key>`), so every phone of the person keeps the same ones; the store's own rule keeps
//! the newest change (`plenty_store::extras`). A server that doesn't keep the collection yet is never asked for it,
//! so the rest of the app syncs as before.
//!
//! ```
//! assert!(plenty_sync::extras::is_extras("talk-extras"));
//! ```

pub use plenty_model::extras::{is_extras, Extra, FamilyStore, SUFFIX};

use crate::client::Client;
use crate::kinds::Collection;

/// The family store's collection for the round, once the server's last hello listed it
/// ([`Client::heard_collection`]); `None` until then (the extras wait on the phone). An app adds it to its
/// [`crate::round::SyncApp::collections`] and its source's collections when it's `Some`.
pub fn collection(client: &Client, name: &'static str) -> Option<Collection> {
    (is_extras(name) && client.heard_collection(name)).then(|| Collection::things(name))
}
