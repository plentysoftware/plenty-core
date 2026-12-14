//! One sync's work, the same for every way of syncing (the Kotlin `SyncCore`): reads what the app has now into the
//! ledger, takes what other phones send, and gives them what changed. The app is behind [Store].

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::PathBuf;

use serde_json::{Map, Value};

use super::ledger::{rename_refs, Decision, Item, Ledger, Local};
use super::wire::{Files, Link, Side, Want, MAX_FILE};

/// Deletes everyone has had half a year to hear about are forgotten.
pub const PRUNE_MS: i64 = 180 * 24 * 60 * 60 * 1000;

/// A file a record refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRef {
    /// Its SHA-256, base64url.
    pub hash: String,
    /// Its size, if known (-1: not).
    pub size: i64,
    /// The app's own name for it (a path, an id).
    pub name: String,
}

/// Every record in a collection, by this phone's id.
pub type Records = Vec<(String, Map<String, Value>)>;

/// The app's records.
pub trait Store: Send + Sync {
    /// Every record in a collection, by this phone's id.
    fn records(&self, collection: &str) -> Result<Records, String>;
    /// Whether a record goes to other phones at all.
    fn include(&self, _collection: &str, _local: &str, _data: &Map<String, Value>) -> bool {
        true
    }
    /// When it changed, if the app knows. Default (as the Kotlin `PlentySyncSource.changedOf`): its `changed`,
    /// `updated` or `modified` field, the first that's a number above 0.
    fn changed_of(&self, _collection: &str, data: &Map<String, Value>) -> Option<i64> {
        changed_field(data)
    }
    /// The id other phones already know it by, if any.
    fn shared_id_of(
        &self,
        _collection: &str,
        _local: &str,
        _data: &Map<String, Value>,
    ) -> Option<String> {
        None
    }
    /// Writes a record (`local`: its id here, if it's here); returns its id here.
    fn write(
        &self,
        collection: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String>;
    /// Deletes a record here.
    fn delete(&self, collection: &str, local: &str) -> Result<(), String>;
    /// The files a record refers to.
    fn files(&self, _collection: &str, _data: &Map<String, Value>) -> Vec<FileRef> {
        Vec::new()
    }
    /// A file that's here.
    fn open_file(&self, _collection: &str, _file: &FileRef) -> Option<Box<dyn Read>> {
        None
    }
    /// A file that came whole and checked: the app keeps it (moves or copies `path`).
    fn save_file(&self, _collection: &str, _file: &FileRef, _path: &std::path::Path) -> bool {
        false
    }
}

/// A record's `changed`, `updated` or `modified` number (the first there that's a whole number), when above 0.
pub fn changed_field(data: &Map<String, Value>) -> Option<i64> {
    ["changed", "updated", "modified"]
        .iter()
        .find_map(|k| data.get(*k).and_then(Value::as_i64))
        .filter(|&t| t > 0)
}

fn is_container(d: &Map<String, Value>) -> bool {
    matches!(
        d.get("kind").and_then(Value::as_str),
        Some("list" | "folder" | "group" | "calendar" | "home")
    )
}

/// One sync's work.
pub struct Core<'a> {
    /// The ledger (saved by the caller afterwards).
    pub ledger: Ledger,
    collections: Vec<String>,
    refs: Vec<&'static str>,
    store: &'a dyn Store,
    parts: Option<PathBuf>,
    current: HashMap<String, BTreeMap<String, Map<String, Value>>>,
    /// How many things on this phone this run changed.
    pub changed: usize,
    /// What went wrong, in plain words.
    pub problem: Option<String>,
    writing: Option<(String, std::fs::File)>,
}

impl<'a> Core<'a> {
    /// A run for `collections` (parents first), with `refs` naming other records; `parts` keeps files on their way
    /// in (`None`: records only).
    pub fn new(
        ledger: Ledger,
        collections: Vec<String>,
        refs: Vec<&'static str>,
        store: &'a dyn Store,
        parts: Option<PathBuf>,
    ) -> Core<'a> {
        Core {
            ledger,
            collections,
            refs,
            store,
            parts,
            current: HashMap::new(),
            changed: 0,
            problem: None,
            writing: None,
        }
    }

    /// Reads the app's records into the ledger. False if the app couldn't be read.
    pub fn scan(&mut self, now: i64) -> bool {
        for c in self.collections.clone() {
            let all = match self.store.records(&c) {
                Ok(a) => a,
                Err(e) => {
                    self.problem = Some(if e.is_empty() {
                        "The app's things couldn't be read.".into()
                    } else {
                        e
                    });
                    return false;
                }
            };
            let mut sorted = all;
            // containers first, so a new folder has its sync id before the notes in it name it
            sorted.sort_by_key(|(_, d)| !is_container(d));
            let mut included = Vec::new();
            let mut left = Vec::new();
            for (id, data) in sorted {
                if !self.store.include(&c, &id, &data) {
                    left.push(id);
                    continue;
                }
                let shared = self.store.shared_id_of(&c, &id, &data);
                let changed = self.store.changed_of(&c, &data);
                included.push((
                    id,
                    Local {
                        data,
                        changed,
                        shared_id: shared,
                    },
                ));
            }
            let refs = self.refs.clone();
            let cols = self.collections.clone();
            let cc = c.clone();
            let to_sync = move |l: &Ledger, d: &Map<String, Value>| {
                rename_refs(d, &refs, &|v| {
                    l.by_local(&cc, v).map(|e| e.id.clone()).or_else(|| {
                        cols.iter()
                            .filter(|x| **x != cc)
                            .find_map(|x| l.by_local(x, v).map(|e| e.id.clone()))
                    })
                })
            };
            let cur = self.ledger.scan(&c, &included, now, &left, &to_sync);
            self.current.insert(c, cur);
        }
        self.tidy_parts(now);
        self.ledger.prune(now - PRUNE_MS);
        true
    }

    /// A record's data in sync form.
    pub fn data(&self, collection: &str, id: &str) -> Option<&Map<String, Value>> {
        self.current.get(collection).and_then(|m| m.get(id))
    }

    /// Everything here (for this phone's folder file).
    pub fn snapshot(&self) -> Vec<Item> {
        let cur = &self.current;
        self.ledger.snapshot(&self.collections, &|c, id| {
            cur.get(c).and_then(|m| m.get(id)).cloned()
        })
    }

    fn to_local(&self, collection: &str, data: &Map<String, Value>) -> Map<String, Value> {
        let l = &self.ledger;
        rename_refs(data, &self.refs, &|v| {
            l.entry(collection, v)
                .and_then(|e| e.local.clone())
                .or_else(|| {
                    self.collections
                        .iter()
                        .filter(|x| *x != collection)
                        .find_map(|x| l.entry(x, v).and_then(|e| e.local.clone()))
                })
        })
    }

    /// Takes what came from `origin`. False if something couldn't be taken (it comes again).
    pub fn take_from(&mut self, origin: &str, items: Vec<Item>) -> bool {
        let mut ok = true;
        // only the collections this app syncs: a paired phone can't write anything else here
        let mut mine: Vec<Item> = items
            .into_iter()
            .filter(|i| self.collections.contains(&i.collection))
            .collect();
        let pos = |c: &str| self.collections.iter().position(|x| x == c).unwrap_or(0);
        mine.sort_by_key(|i| {
            (
                pos(&i.collection),
                !i.data.as_ref().is_some_and(is_container),
            )
        });
        for item in mine {
            let here = self
                .ledger
                .entry(&item.collection, &item.id)
                .filter(|e| !e.deleted)
                .and_then(|e| e.local.clone());
            let local_any = self
                .ledger
                .entry(&item.collection, &item.id)
                .and_then(|e| e.local.clone());
            let result: Result<(), String> = match self.ledger.decide(&item) {
                Decision::Create | Decision::Update => {
                    let Some(data) = item.data.clone() else {
                        continue;
                    };
                    let local_data = self.to_local(&item.collection, &data);
                    self.store
                        .write(&item.collection, here.as_deref(), &local_data)
                        .map(|id| {
                            let has = id.is_some();
                            self.ledger.record(&item, id, origin);
                            if has {
                                self.current
                                    .entry(item.collection.clone())
                                    .or_default()
                                    .insert(item.id.clone(), data);
                            }
                            self.changed += 1;
                        })
                }
                Decision::Delete => {
                    let r = match &local_any {
                        Some(l) => self.store.delete(&item.collection, l),
                        None => Ok(()),
                    };
                    r.map(|_| {
                        self.ledger.record(&item, None, origin);
                        if let Some(m) = self.current.get_mut(&item.collection) {
                            m.remove(&item.id);
                        }
                        self.changed += 1;
                    })
                }
                Decision::Tombstone => {
                    self.ledger.record(&item, None, origin);
                    Ok(())
                }
                Decision::Same => {
                    self.ledger.touch(&item);
                    Ok(())
                }
                Decision::Keep => Ok(()),
            };
            if let Err(e) = result {
                ok = false;
                self.problem = Some(if e.is_empty() {
                    "Something from the other phone couldn't be saved.".into()
                } else {
                    e
                });
            }
        }
        ok
    }

    /// hash to (collection, file) for every file the synced records here refer to.
    pub fn referenced(&self) -> BTreeMap<String, (String, FileRef)> {
        let mut out = BTreeMap::new();
        for c in &self.collections {
            for data in self.current.get(c).into_iter().flat_map(|m| m.values()) {
                for f in self.store.files(c, data) {
                    if f.hash.len() == 43 && !out.contains_key(&f.hash) {
                        out.insert(f.hash.clone(), (c.clone(), f));
                    }
                }
            }
        }
        out
    }

    fn is_here(&self, hash: &str) -> bool {
        self.referenced()
            .get(hash)
            .and_then(|(c, f)| self.store.open_file(c, f))
            .is_some()
    }

    fn part(&self, hash: &str) -> Option<PathBuf> {
        self.parts.as_ref().map(|p| p.join(format!("{hash}.part")))
    }

    fn tidy_parts(&self, now: i64) {
        let Some(dir) = &self.parts else { return };
        let wanted = self.referenced();
        let Ok(list) = std::fs::read_dir(dir) else {
            return;
        };
        for f in list.flatten() {
            let name = f
                .file_name()
                .to_string_lossy()
                .trim_end_matches(".part")
                .to_string();
            let age = f
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| now - d.as_millis() as i64)
                .unwrap_or(0);
            if (!wanted.contains_key(&name) && age > 2 * 86_400_000) || age > 30 * 86_400_000 {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
}

impl Side for Core<'_> {
    fn outgoing(&mut self, pair: &Link) -> (Vec<Item>, i64) {
        let cur = &self.current;
        self.ledger
            .outgoing(&pair.peer(), &self.collections, &|c, id| {
                cur.get(c).and_then(|m| m.get(id)).cloned()
            })
    }

    fn delivered(&mut self, pair: &Link, mark: i64) {
        let p = pair.peer();
        if mark > self.ledger.sent_to.get(&p).copied().unwrap_or(0) {
            self.ledger.sent_to.insert(p, mark);
        }
    }

    fn take(&mut self, pair: &Link, items: Vec<Item>) -> bool {
        self.take_from(&pair.peer(), items)
    }

    fn files(&mut self) -> Option<&mut dyn Files> {
        if self.parts.is_some() {
            Some(self)
        } else {
            None
        }
    }
}

impl Files for Core<'_> {
    fn wanted(&mut self) -> Vec<Want> {
        if self.parts.is_none() {
            return Vec::new();
        }
        self.referenced()
            .into_values()
            .filter(|(_, f)| f.size <= MAX_FILE as i64 && !self.is_here(&f.hash))
            .map(|(_, f)| {
                let have = self
                    .part(&f.hash)
                    .and_then(|p| std::fs::metadata(p).ok())
                    .map(|m| m.len())
                    .unwrap_or(0);
                Want { hash: f.hash, have }
            })
            .collect()
    }

    fn sendable(&mut self, hash: &str) -> Option<u64> {
        self.parts.as_ref()?;
        let (c, f) = self.referenced().get(hash)?.clone();
        let mut input = self.store.open_file(&c, &f)?;
        if f.size >= 0 {
            return u64::try_from(f.size).ok().filter(|&s| s <= MAX_FILE);
        }
        // the app didn't say how big it is: count it
        let n = std::io::copy(&mut input, &mut std::io::sink()).ok()?;
        (n <= MAX_FILE).then_some(n)
    }

    fn open(&mut self, hash: &str, from: u64) -> Option<Box<dyn Read>> {
        let (c, f) = self.referenced().get(hash)?.clone();
        let mut input = self.store.open_file(&c, &f)?;
        let skipped = std::io::copy(&mut (&mut input).take(from), &mut std::io::sink()).ok()?;
        (skipped == from).then_some(input)
    }

    fn begin(&mut self, hash: &str, from: u64) -> std::io::Result<()> {
        self.writing = None;
        let dir = self
            .parts
            .clone()
            .ok_or_else(|| std::io::Error::other("no files here"))?;
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{hash}.part"));
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        if from == 0 || len != from {
            f.set_len(from.min(len))?;
        }
        self.writing = Some((hash.to_string(), f));
        Ok(())
    }

    fn append(&mut self, hash: &str, bytes: &[u8]) -> std::io::Result<()> {
        match &mut self.writing {
            Some((h, f)) if h == hash => f.write_all(bytes),
            _ => Err(std::io::Error::other("not started")),
        }
    }

    fn finish(&mut self, hash: &str, size: u64) -> bool {
        self.writing = None;
        let Some(path) = self.part(hash) else {
            return false;
        };
        let entry = self.referenced().get(hash).cloned();
        let len = std::fs::metadata(&path)
            .map(|m| m.len())
            .unwrap_or(u64::MAX);
        let ok = entry
            .as_ref()
            .is_some_and(|(_, f)| len == size && (f.size < 0 || f.size as u64 == size))
            && std::fs::File::open(&path)
                .ok()
                .and_then(|mut r| crate::files::sha256_of(&mut r).ok())
                .as_deref()
                == Some(hash);
        if !ok {
            let _ = std::fs::remove_file(&path);
            self.problem =
                Some("A file from the other phone came damaged. It's sent again next time.".into());
            return false;
        }
        let saved = entry.is_some_and(|(c, f)| self.store.save_file(&c, &f, &path));
        let _ = std::fs::remove_file(&path);
        saved
    }
}
