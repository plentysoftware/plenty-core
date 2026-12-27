//! Where an app's data meets the sync engine (`docs/PLENTY-CORE.md` §10). The app (or `plenty-store`, for any app
//! that uses it) implements [`SyncSource`] and [`Ledger`]; `plenty-sync` drives the conversation with the server.
//! They live here, beside the record types, so `plenty-store` and `plenty-sync` both depend only downwards (§4).
//!
//! ```
//! use plenty_model::source::FileHash;
//! assert!(FileHash::parse("47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU").is_some());
//! assert!(FileHash::parse("../etc").is_none());
//! ```

use std::io::Read;

use serde_json::Value;

use crate::record::{Change, Record};

/// A file's SHA-256, base64url without padding (43 characters): how files are named everywhere.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileHash(String);

impl FileHash {
    /// A hash, if the text is one (43 characters of A-Z a-z 0-9 _ -). Never a path.
    pub fn parse(text: &str) -> Option<FileHash> {
        (text.len() == 43
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
        .then(|| FileHash(text.to_string()))
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Something went wrong reading or writing the app's own data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError(pub String);

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the app's data couldn't be read or written: {}", self.0)
    }
}

impl std::error::Error for SourceError {}

/// A change waiting to be sent, with the source's own mark for it (handed back to [SyncSource::sent], so a change
/// made while it was on its way still counts as waiting).
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// The change, with `base` set to the server's rev the phone has (0 if new).
    pub change: Change,
    /// The source's mark for this version of it.
    pub mark: u64,
}

/// The app's own records, however it stores them.
pub trait SyncSource: Send + Sync {
    /// The collections this app syncs.
    fn collections(&self) -> Vec<String>;
    /// Everything in a collection changed on this phone and not yet sent (never anything "on this phone only").
    fn pending(&self, collection: &str) -> Result<Vec<Pending>, SourceError>;
    /// The server kept a change at `rev`: it's sent, unless it changed again after `mark`.
    fn sent(&self, collection: &str, id: &str, rev: i64, mark: u64) -> Result<(), SourceError>;
    /// A change from the server to apply here. Deletes go to the app's recycle bin; something no longer shared with
    /// this person (`gone: "unshared"`) goes from the phone. A change waiting to be sent from here wins.
    fn apply(&self, record: &Record) -> Result<(), SourceError>;
    /// A change from the server that wins over one waiting here (Plenty Core 0.34.0: a `Single` record's first pull,
    /// and the round's merges): applied like [`SyncSource::apply`], and the waiting change is dropped. The default
    /// applies as usual; a source that keeps waiting changes should drop them here (`plenty-store` does).
    fn take(&self, record: &Record) -> Result<(), SourceError> {
        self.apply(record)
    }
    /// Opens a file to send (streamed).
    fn open_file(&self, hash: &FileHash) -> Result<Box<dyn Read + Send>, SourceError>;
    /// Saves a file that arrived (streamed).
    fn save_file(&self, hash: &FileHash, data: &mut dyn Read) -> Result<(), SourceError>;
    /// True for anything marked "on this phone only": it never leaves.
    fn stays_here(&self, change: &Change) -> bool;
    /// How many things of a collection are here, not counting the bin (Plenty Core 0.35.0: the brake on mass
    /// deletes measures a phone's deletes against it). `None`, the default, when the source can't say: then only
    /// the server's brake applies.
    fn count(&self, _collection: &str) -> Option<usize> {
        None
    }
    /// The server kept a thing whose delete waited here (Plenty Core 0.35.0: the person said Keep them): it comes
    /// back on this phone as it was (out of the bin) and its delete is no longer waiting to be sent, unless it
    /// changed again after `mark`. True when it came back. The default does nothing and says false, so the delete
    /// stays waiting (nothing is lost); a source with a bin brings it back (`plenty-store` does).
    fn keep_back(&self, _collection: &str, _id: &str, _mark: u64) -> Result<bool, SourceError> {
        Ok(false)
    }
    /// Writes a version of a thing back as the app would (Plenty Core 0.35.0, K8: a sync clash's Keep theirs, or
    /// Keep both's copy under a new id): it's marked to be sent. True when it was written; the default writes
    /// nothing and says false (the app then settles the clash itself); `plenty-store` writes it.
    fn write_back(&self, _collection: &str, _id: &str, _data: &Value) -> Result<bool, SourceError> {
        Ok(false)
    }
}

/// Small durable key-value storage for Core's own bookkeeping (marks, the server's key, addresses).
pub trait Ledger: Send + Sync {
    /// A value, if there is one.
    fn get(&self, key: &str) -> Result<Option<String>, SourceError>;
    /// Sets a value.
    fn put(&self, key: &str, value: &str) -> Result<(), SourceError>;
    /// Removes a value.
    fn remove(&self, key: &str) -> Result<(), SourceError>;
}

/// What an app does with its own things coming back after a reinstall or on a new phone (`plenty-sync`'s restore).
pub trait RestoreApp: Send + Sync {
    /// The collections this app's own things are in, parents first (`calendars`, `events`).
    fn restore_collections(&self) -> Vec<String>;
    /// Whether a record of this install's own name is on the phone already (`local_id`: after this install's prefix).
    fn is_here(&self, record: &Record, local_id: &str) -> bool;
    /// Makes this thing again on the phone; returns its local id (what comes after this install's prefix), or `None`
    /// to leave it out. References to a parent already name the parent's new id.
    fn restore(&self, record: &Record) -> Option<String>;
    /// The server moved it onto this install's name (`id`) at `rev`: it's this phone's own now, already on the server.
    fn moved(&self, collection: &str, id: &str, rev: i64);
    /// The server said no to moving it: take back what [RestoreApp::restore] made.
    fn discard(&self, record: &Record, local_id: &str);
}
