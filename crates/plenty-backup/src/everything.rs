//! The Export everything file (the Kotlin `PlentyEverything` and `PlentyEverythingZip`): a zip with the app's data
//! under `data/`, `settings.json`, `connect.json` and `manifest.json`, written a part at a time so one part going
//! wrong never stops the rest (the manifest lists what was left out, and why).
//!
//! ```
//! use plenty_backup::everything::{write, open, Entry, Info, Part};
//! let info = Info { app: "org.plentysoftware.notes".into(), app_name: "Plenty Notes".into(), version: Some("1.0".into()), made: 1 };
//! let parts = vec![Part::new("settings", &["settings"], || Ok(Entry::bytes("settings.json", b"{}".to_vec())))];
//! let mut zip = std::io::Cursor::new(Vec::new());
//! assert!(write(&mut zip, parts, &info).unwrap().is_empty());
//! let opened = open(std::io::Cursor::new(zip.into_inner()), &mut std::io::sink()).unwrap().unwrap();
//! assert_eq!(opened.parts(), vec!["settings"]);
//! ```

use std::collections::BTreeMap;
use std::io::{Read, Seek, Write};

use serde_json::{json, Value};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::BackupError;

/// The file's version.
pub const VERSION: i64 = 1;
/// The app's own data, as a part id.
pub const DATA: &str = "data";
/// The settings, as a part id.
pub const SETTINGS: &str = "settings";
/// The Plenty Connect details, as a part id.
pub const CONNECT: &str = "connect";
/// An app's own part in the parts list: `data:calls`.
pub const PART: &str = "data:";
/// The manifest's name in the zip.
pub const MANIFEST: &str = "manifest.json";
/// The recycle bin's entry (Declan, 17 December 2026: every app's backup carries the bin): made by
/// `plenty_store::binfile::write`, put back by `plenty_store::binfile::restore`, written with [`bin_part`].
pub const BIN_FILE: &str = "bin.json";
/// The most a small part (settings, connect, manifest, the bin) may be when read back.
const SMALL_MAX: u64 = 16 * 1024 * 1024;

/// What a part writes into its entry.
pub type Writer<'a> = Box<dyn FnOnce(&mut dyn Write) -> std::io::Result<()> + 'a>;

/// One entry in the file, made when it's written.
pub struct Entry<'a> {
    /// Its name in the zip (`data/notes.json`, `settings.json`).
    pub name: String,
    /// Writes it.
    pub write: Writer<'a>,
}

impl<'a> Entry<'a> {
    /// An entry from bytes in memory.
    pub fn bytes(name: &str, bytes: Vec<u8>) -> Entry<'a> {
        Entry {
            name: name.to_string(),
            write: Box::new(move |w| w.write_all(&bytes)),
        }
    }
}

/// What makes a part's entry; `Err` with a short reason skips the part.
pub type Maker<'a> = Box<dyn FnOnce() -> Result<Entry<'a>, String> + 'a>;

/// A part: its id, the ids it adds to the manifest's parts when it goes in, and how to make its entry.
pub struct Part<'a> {
    /// `data`, `settings`, `connect`.
    pub id: String,
    /// Added to the manifest's parts when it goes in.
    pub included: Vec<String>,
    /// Makes its entry.
    pub make: Maker<'a>,
}

impl<'a> Part<'a> {
    /// A part.
    pub fn new(
        id: &str,
        included: &[&str],
        make: impl FnOnce() -> Result<Entry<'a>, String> + 'a,
    ) -> Part<'a> {
        Part {
            id: id.to_string(),
            included: included.iter().map(|s| s.to_string()).collect(),
            make: Box::new(make),
        }
    }
}

/// The bin's part: `make` gives `plenty_store::binfile::write`'s bytes. It adds nothing to the manifest's parts, so
/// Choose what to bring back offers the same ticks as before and the bin comes back with the app's data; a file
/// without it (an older app's) simply has no bin to bring back.
///
/// ```
/// use plenty_backup::everything::{bin_part, open, write, Info, BIN_FILE};
/// let info = Info { app: "org.plentysoftware.notes".into(), app_name: "Plenty Notes".into(), version: None, made: 1 };
/// let mut zip = std::io::Cursor::new(Vec::new());
/// write(&mut zip, vec![bin_part(|| Ok(br#"{"version":1,"bin":[]}"#.to_vec()))], &info).unwrap();
/// let opened = open(std::io::Cursor::new(zip.into_inner()), &mut std::io::sink()).unwrap().unwrap();
/// assert!(opened.parts().is_empty());
/// assert_eq!(opened.bin(), Some(&br#"{"version":1,"bin":[]}"#[..]));
/// assert!(opened.files.contains_key(BIN_FILE));
/// ```
pub fn bin_part<'a>(make: impl FnOnce() -> Result<Vec<u8>, String> + 'a) -> Part<'a> {
    Part::new("bin", &[], move || {
        make().map(|bytes| Entry::bytes(BIN_FILE, bytes))
    })
}

/// A part that was left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The part's id.
    pub id: String,
    /// A short reason.
    pub problem: String,
}

/// Who made the file.
#[derive(Debug, Clone)]
pub struct Info {
    /// The app's id (`org.plentysoftware.notes`, without `.debug`).
    pub app: String,
    /// Its name (`Plenty Notes`).
    pub app_name: String,
    /// Its version.
    pub version: Option<String>,
    /// When the file was made (ms).
    pub made: i64,
}

/// The manifest for what went in and what was skipped.
pub fn manifest(info: &Info, included: &[String], skipped: &[Skipped]) -> Vec<u8> {
    let m = json!({
        "plenty_everything": VERSION,
        "app": info.app,
        "appName": info.app_name,
        "version": info.version,
        "made": info.made,
        "parts": included,
        "skipped": skipped.iter().map(|s| json!({ "part": s.id, "problem": s.problem })).collect::<Vec<_>>(),
    });
    serde_json::to_vec_pretty(&m).unwrap_or_default()
}

/// A short reason, never a stack trace: the first line, at most 200 characters.
pub fn problem(message: &str) -> String {
    let line = message.lines().next().unwrap_or("").trim();
    let short: String = line.chars().take(200).collect();
    if short.is_empty() {
        "something went wrong".to_string()
    } else {
        short
    }
}

/// The file's name: `plenty-<kind>-everything-<yyyy-MM-dd>.plenty`.
pub fn file_name(kind: &str, day: &str) -> String {
    format!("plenty-{kind}-everything-{day}.plenty")
}

/// Writes `parts` into `out`, then the manifest. Returns the parts left out. A part failing while it's written (no
/// room) stops everything, because the zip would be damaged. `Nothing` when every part asked for was left out.
pub fn write<W: Write + Seek>(
    out: W,
    parts: Vec<Part<'_>>,
    info: &Info,
) -> Result<Vec<Skipped>, BackupError> {
    let asked = parts.len();
    let mut included: Vec<String> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    let mut zip = ZipWriter::new(out);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for part in parts {
        let entry = match (part.make)() {
            Ok(e) => e,
            Err(why) => {
                skipped.push(Skipped {
                    id: part.id,
                    problem: problem(&why),
                });
                continue;
            }
        };
        zip.start_file(entry.name.as_str(), opts)
            .map_err(|_| BackupError::Write)?;
        (entry.write)(&mut zip).map_err(|_| BackupError::Write)?;
        included.extend(part.included);
    }
    zip.start_file(MANIFEST, opts)
        .map_err(|_| BackupError::Write)?;
    zip.write_all(&manifest(info, &included, &skipped))
        .map_err(|_| BackupError::Write)?;
    zip.finish().map_err(|_| BackupError::Write)?;
    if asked > 0 && skipped.len() == asked {
        return Err(BackupError::Nothing);
    }
    Ok(skipped)
}

/// An opened Export everything file: the small parts in `files`; the app's data went to the sink, under `data_name`.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The manifest.
    pub manifest: Value,
    /// `manifest.json`, `settings.json`, `connect.json`, `bin.json`.
    pub files: BTreeMap<String, Vec<u8>>,
    /// The app's data entry's name (`data/notes.json`), if it had one.
    pub data_name: Option<String>,
}

impl Opened {
    /// The manifest's parts.
    pub fn parts(&self) -> Vec<String> {
        self.manifest
            .get("parts")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The recycle bin's entry ([`BIN_FILE`]), for `plenty_store::binfile::restore`; None in a file without one.
    pub fn bin(&self) -> Option<&[u8]> {
        self.files.get(BIN_FILE).map(Vec::as_slice)
    }

    /// Whether the other phone left a part out.
    pub fn had_skipped(&self) -> bool {
        self.manifest
            .get("skipped")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
    }
}

/// The parts a bring-in offers from `opened` ("Choose what to bring back"): every part the file has, except Plenty
/// Connect's details in an app that has no Plenty Connect (Calculator handover §12 #5: a Move never opens a Connect
/// join in an app without Connect).
///
/// ```
/// use plenty_backup::everything::{offered, CONNECT, DATA, SETTINGS};
/// let parts = vec![DATA.to_string(), SETTINGS.to_string(), CONNECT.to_string()];
/// assert_eq!(offered(&parts, false), vec![DATA, SETTINGS]);
/// assert_eq!(offered(&parts, true).len(), 3);
/// ```
pub fn offered(parts: &[String], has_connect: bool) -> Vec<String> {
    parts
        .iter()
        .filter(|p| has_connect || p.as_str() != CONNECT)
        .cloned()
        .collect()
}

/// What to do with the file's Plenty Connect details once they're brought in (the Kotlin `PlentyEverything`'s
/// import): never a join screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConnectAfter {
    /// The other phone's sync interval in minutes, when it's one this phone accepts.
    pub interval: Option<i32>,
    /// The other phone was joined and this one isn't: the household's name, for "To sync with … again, scan its QR
    /// code" (`plenty_everything_did_connect`; "Plenty Connect" when the file has no name).
    pub say_rejoin: Option<String>,
}

/// Reads `connect.json` after a bring-in. Nothing at all for an app without Plenty Connect. `intervals` are the ones
/// this phone accepts (`plenty_sync::family::INTERVALS`). A file that isn't JSON gives nothing.
pub fn connect_after(
    opened: &Opened,
    has_connect: bool,
    joined_here: bool,
    intervals: &[i32],
) -> ConnectAfter {
    if !has_connect {
        return ConnectAfter::default();
    }
    let Some(v) = opened
        .files
        .get("connect.json")
        .and_then(|b| serde_json::from_slice::<Value>(b).ok())
    else {
        return ConnectAfter::default();
    };
    let interval = v
        .get("interval")
        .and_then(Value::as_i64)
        .and_then(|m| i32::try_from(m).ok())
        .filter(|m| intervals.contains(m));
    let joined = v.get("joined").and_then(Value::as_bool).unwrap_or(false);
    let say_rejoin = (joined && !joined_here).then(|| {
        let house: String = v
            .get("house")
            .and_then(Value::as_str)
            .filter(|h| !h.trim().is_empty() && *h != "null")
            .unwrap_or("Plenty Connect")
            .chars()
            .take(80)
            .collect();
        house
    });
    ConnectAfter {
        interval,
        say_rejoin,
    }
}

/// Reads an Export everything file. The first `data/` entry is copied into `data_out` (any size). `None` if it isn't
/// one; `Newer` if a newer version of the app made it.
pub fn open<R: Read + Seek>(
    input: R,
    data_out: &mut dyn Write,
) -> Result<Option<Opened>, BackupError> {
    let Ok(mut zip) = ZipArchive::new(input) else {
        return Ok(None);
    };
    let mut files = BTreeMap::new();
    let mut data_name = None;
    let mut has_manifest = false;
    for i in 0..zip.len() {
        let Ok(mut e) = zip.by_index(i) else {
            return Ok(None);
        };
        let Ok(name) = e.name().map(|n| n.to_string()) else {
            continue;
        };
        if e.is_dir() || name.contains("..") {
            continue;
        }
        if name.starts_with("data/") {
            if data_name.is_some() {
                continue;
            }
            std::io::copy(&mut e, data_out).map_err(|_| BackupError::Write)?;
            data_name = Some(name);
        } else if name == MANIFEST
            || name == "settings.json"
            || name == "connect.json"
            || name == BIN_FILE
        {
            has_manifest |= name == MANIFEST;
            let mut buf = Vec::new();
            let Ok(n) = (&mut e).take(SMALL_MAX + 1).read_to_end(&mut buf) else {
                return Ok(None);
            };
            if n as u64 > SMALL_MAX {
                // a bin too big to read back is left out; the rest of the file still comes in
                if name == BIN_FILE {
                    continue;
                }
                return Ok(None);
            }
            files.insert(name, buf);
        }
    }
    if !has_manifest {
        return Ok(None);
    }
    let Some(m) = files
        .get(MANIFEST)
        .and_then(|b| serde_json::from_slice::<Value>(b).ok())
    else {
        return Ok(None);
    };
    let v = m
        .get("plenty_everything")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    if v > VERSION {
        return Err(BackupError::Newer);
    }
    if !(1..=VERSION).contains(&v) {
        return Ok(None);
    }
    Ok(Some(Opened {
        manifest: m,
        files,
        data_name,
    }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    //! The Kotlin `PlentyEverythingZipTest`'s cases, and reading back.
    use super::*;
    use std::io::Cursor;

    fn info() -> Info {
        Info {
            app: "org.plentysoftware.notes".into(),
            app_name: "Plenty Notes".into(),
            version: Some("2.0".into()),
            made: 5,
        }
    }

    #[test]
    fn a_part_that_fails_is_left_out_and_the_rest_goes_in() {
        let parts = vec![
            Part::new(DATA, &[DATA], || {
                Err("it couldn't be read\nat line 4".to_string())
            }),
            Part::new(SETTINGS, &[SETTINGS], || {
                Ok(Entry::bytes("settings.json", br#"{"Prefs":{}}"#.to_vec()))
            }),
            Part::new(CONNECT, &[CONNECT], || {
                Ok(Entry::bytes(
                    "connect.json",
                    br#"{"joined":false}"#.to_vec(),
                ))
            }),
        ];
        let mut out = Cursor::new(Vec::new());
        let skipped = write(&mut out, parts, &info()).unwrap();
        assert_eq!(
            skipped,
            vec![Skipped {
                id: DATA.into(),
                problem: "it couldn't be read".into()
            }]
        );
        let mut data = Vec::new();
        let o = open(Cursor::new(out.into_inner()), &mut data)
            .unwrap()
            .unwrap();
        assert_eq!(o.parts(), vec![SETTINGS, CONNECT]);
        assert!(o.had_skipped());
        assert!(o.data_name.is_none() && data.is_empty());
        assert_eq!(o.manifest["skipped"][0]["part"], DATA);
        assert_eq!(o.manifest["appName"], "Plenty Notes");
    }

    #[test]
    fn nothing_that_was_asked_for_is_an_error() {
        let parts = vec![Part::new(DATA, &[DATA], || Err(String::new()))];
        assert!(matches!(
            write(Cursor::new(Vec::new()), parts, &info()),
            Err(BackupError::Nothing)
        ));
    }

    #[test]
    fn the_apps_data_comes_out_whole_and_odd_entries_are_ignored() {
        let big: Vec<u8> = (0..3_000_000u32).map(|i| (i % 253) as u8).collect();
        let b2 = big.clone();
        let parts = vec![
            Part::new(DATA, &[DATA, "data:calls"], move || {
                Ok(Entry::bytes("data/talk.zip", b2))
            }),
            Part::new("x", &[], || Ok(Entry::bytes("../evil", b"no".to_vec()))),
        ];
        let mut out = Cursor::new(Vec::new());
        write(&mut out, parts, &info()).unwrap();
        let mut data = Vec::new();
        let o = open(Cursor::new(out.into_inner()), &mut data)
            .unwrap()
            .unwrap();
        assert_eq!(o.data_name.as_deref(), Some("data/talk.zip"));
        assert!(data == big);
        assert_eq!(o.parts(), vec![DATA, "data:calls"]);
        assert!(!o.files.contains_key("../evil"));
    }

    #[test]
    fn not_a_file_newer_files_and_rubbish() {
        assert!(open(Cursor::new(b"not a zip".to_vec()), &mut Vec::new())
            .unwrap()
            .is_none());
        let mut out = Cursor::new(Vec::new());
        {
            let mut z = ZipWriter::new(&mut out);
            z.start_file(MANIFEST, SimpleFileOptions::default())
                .unwrap();
            z.write_all(br#"{"plenty_everything": 2}"#).unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(
            open(Cursor::new(out.into_inner()), &mut Vec::new()),
            Err(BackupError::Newer)
        ));
        assert_eq!(
            file_name("notes", "2026-12-13"),
            "plenty-notes-everything-2026-12-13.plenty"
        );
        assert_eq!(problem(""), "something went wrong");
    }

    #[test]
    fn no_connect_takes_nothing_of_it() {
        let mut files = BTreeMap::new();
        files.insert(
            "connect.json".to_string(),
            br#"{"joined":true,"house":"The Smiths","interval":60}"#.to_vec(),
        );
        let o = Opened {
            manifest: serde_json::json!({"parts": ["data", "connect"]}),
            files,
            data_name: None,
        };
        let iv = [15, 30, 60];
        assert_eq!(offered(&o.parts(), false), vec!["data".to_string()]);
        assert_eq!(
            connect_after(&o, false, false, &iv),
            ConnectAfter::default()
        );
        assert_eq!(
            connect_after(&o, true, false, &iv),
            ConnectAfter {
                interval: Some(60),
                say_rejoin: Some("The Smiths".into())
            }
        );
        assert_eq!(connect_after(&o, true, true, &iv).say_rejoin, None);
        let mut bad = o.clone();
        bad.files
            .insert("connect.json".into(), b"not json".to_vec());
        assert_eq!(
            connect_after(&bad, true, false, &iv),
            ConnectAfter::default()
        );
        bad.files.insert(
            "connect.json".into(),
            br#"{"joined":true,"house":null,"interval":7}"#.to_vec(),
        );
        assert_eq!(
            connect_after(&bad, true, false, &iv),
            ConnectAfter {
                interval: None,
                say_rejoin: Some("Plenty Connect".into())
            }
        );
    }
}
