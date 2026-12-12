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

/// The app's own records, however it stores them.
pub trait SyncSource: Send + Sync {
    /// The collections this app syncs.
    fn collections(&self) -> Vec<String>;
    /// Everything changed on this phone since `mark` (Core keeps the mark), with the mark to keep next.
    fn changed_since(&self, collection: &str, mark: u64)
        -> Result<(Vec<Change>, u64), SourceError>;
    /// A change from the server to apply here. Deletes go to the app's recycle bin.
    fn apply(&self, record: &Record) -> Result<(), SourceError>;
    /// The server's rev for a record this phone holds (0 if new here), to send as `base`.
    fn base_rev(&self, collection: &str, id: &str) -> Result<i64, SourceError>;
    /// Opens a file to send (streamed).
    fn open_file(&self, hash: &FileHash) -> Result<Box<dyn Read + Send>, SourceError>;
    /// Saves a file that arrived (streamed).
    fn save_file(&self, hash: &FileHash, data: &mut dyn Read) -> Result<(), SourceError>;
    /// True for anything marked "on this phone only": it never leaves.
    fn stays_here(&self, change: &Change) -> bool;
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
