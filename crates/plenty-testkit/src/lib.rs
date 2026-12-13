//! Test vectors and a pretend server, for tests only.
//!
//! A vector is a JSON file of inputs and exact right outputs, written by today's Node server code or the
//! Kotlin shared code (guide §13). Each crate's tests load the vectors they need from here. If Rust
//! disagrees with a vector, Rust is wrong: vectors are never edited by hand.
//!
//! ```
//! let file = plenty_testkit::load("box", plenty_testkit::Writer::Node)?;
//! assert!(file.json.get("cases").is_some());
//! # Ok::<(), plenty_testkit::Error>(())
//! ```

use std::fs;
use std::path::{Path, PathBuf};

/// The folders under `vectors/`, one per subject (guide §13). Only the ones written so far are listed.
pub const FOLDERS: &[&str] = &[
    "box",
    "signing",
    "errors",
    "share",
    "rights",
    "ids",
    "sealing",
    "phone-sync",
    "backup",
    "parcels",
    "mail-settings",
    "region",
    "applock",
];

/// Which old code base wrote a vector file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writer {
    /// Today's Node server (`plenty-connect`), through `tools/make-vectors/node/make.mjs`.
    Node,
    /// Today's Kotlin shared code (`plenty-apps`), through its `CoreVectorsTest`.
    Kotlin,
}

impl Writer {
    /// Both writers, Node first.
    ///
    /// ```
    /// assert_eq!(plenty_testkit::Writer::ALL.len(), 2);
    /// ```
    pub const ALL: [Writer; 2] = [Writer::Node, Writer::Kotlin];

    /// The file name this writer uses in each folder.
    ///
    /// ```
    /// assert_eq!(plenty_testkit::Writer::Kotlin.file_name(), "kotlin.json");
    /// ```
    pub fn file_name(self) -> &'static str {
        match self {
            Writer::Node => "node.json",
            Writer::Kotlin => "kotlin.json",
        }
    }
}

/// Something went wrong loading a vector. Only tests use this crate, so the words are for whoever reads the test output.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file couldn't be read.
    #[error("couldn't read the vector file {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// The file isn't valid JSON.
    #[error("the vector file {path} isn't valid JSON: {source}")]
    Json {
        /// The file.
        path: PathBuf,
        /// Where the JSON went wrong.
        source: serde_json::Error,
    },
    /// The file is JSON, but not shaped like a vector file.
    #[error("the vector file {path} is missing {what}")]
    Shape {
        /// The file.
        path: PathBuf,
        /// What's missing.
        what: &'static str,
    },
}

/// One vector file, read and checked for the parts every vector file has.
#[derive(Debug, Clone)]
pub struct VectorFile {
    /// Where it was read from.
    pub path: PathBuf,
    /// Which code base wrote it.
    pub writer: Writer,
    /// The whole file.
    pub json: serde_json::Value,
}

impl VectorFile {
    /// The commit of the old code that wrote it: `plenty_connect` for Node; for Kotlin, `plenty_apps` (the shared
    /// code), or `plenty_files` / `plenty_mail` (an app's own code).
    ///
    /// ```
    /// let file = plenty_testkit::load("signing", plenty_testkit::Writer::Node)?;
    /// assert!(file.source_commit().is_some());
    /// # Ok::<(), plenty_testkit::Error>(())
    /// ```
    pub fn source_commit(&self) -> Option<&str> {
        let keys: &[&str] = match self.writer {
            Writer::Node => &["plenty_connect"],
            Writer::Kotlin => &["plenty_apps", "plenty_files", "plenty_mail"],
        };
        let source = self.json.get("source")?;
        keys.iter().find_map(|k| source.get(*k)?.as_str())
    }
}

/// The `vectors/` folder at the top of this repo.
///
/// ```
/// assert!(plenty_testkit::vectors_dir().ends_with("vectors"));
/// ```
pub fn vectors_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vectors")
}

/// Reads one folder's file from one writer.
///
/// ```
/// let file = plenty_testkit::load("box", plenty_testkit::Writer::Node)?;
/// assert_eq!(file.writer, plenty_testkit::Writer::Node);
/// # Ok::<(), plenty_testkit::Error>(())
/// ```
pub fn load(folder: &str, writer: Writer) -> Result<VectorFile, Error> {
    let path = vectors_dir().join(folder).join(writer.file_name());
    let text = fs::read_to_string(&path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|source| Error::Json {
        path: path.clone(),
        source,
    })?;
    for (key, what) in [
        ("about", "its \"about\" line"),
        ("source", "its \"source\""),
    ] {
        if json.get(key).is_none() {
            return Err(Error::Shape { path, what });
        }
    }
    Ok(VectorFile { path, writer, json })
}

/// Every vector file that exists, across all folders and both writers.
///
/// ```
/// assert!(!plenty_testkit::load_all()?.is_empty());
/// # Ok::<(), plenty_testkit::Error>(())
/// ```
pub fn load_all() -> Result<Vec<VectorFile>, Error> {
    let mut out = Vec::new();
    for folder in FOLDERS {
        for writer in Writer::ALL {
            if vectors_dir().join(folder).join(writer.file_name()).exists() {
                out.push(load(folder, writer)?);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_has_vectors_with_their_source() {
        // Server-only rules have only Node's file, phone-only formats only Kotlin's; most have both.
        for folder in FOLDERS {
            let files: Vec<VectorFile> = Writer::ALL
                .into_iter()
                .filter(|w| vectors_dir().join(folder).join(w.file_name()).exists())
                .map(|w| load(folder, w).unwrap())
                .collect();
            assert!(!files.is_empty(), "{folder}: no vectors");
            for f in files {
                assert!(
                    f.source_commit().is_some(),
                    "{folder}: no source commit in {:?}",
                    f.writer
                );
            }
        }
    }

    #[test]
    fn every_vector_file_loads() {
        let all = load_all().unwrap();
        assert!(all.len() >= FOLDERS.len());
    }

    #[test]
    fn the_keys_file_loads() {
        let text = fs::read_to_string(vectors_dir().join("keys.json")).unwrap();
        let keys: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(keys.get("server_box").is_some());
    }

    #[test]
    fn a_missing_folder_is_an_error_not_a_panic() {
        assert!(matches!(
            load("no-such-folder", Writer::Node),
            Err(Error::Read { .. })
        ));
    }
}
