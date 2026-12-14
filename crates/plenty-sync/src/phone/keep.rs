//! Where Other ways to sync keeps things on this phone (the Kotlin `SyncStore`), in the same folder and files, so a
//! Kotlin app's pairings, folder password and ledger carry over to its rewrite: `<no-backup>/plenty_sync/` with
//! `me` (this phone's sync id for the app), `pairs`, `folderpw` and `folderkeys` (sealed by the phone's Keystore,
//! behind [Sealer]), `ledger.json` (ids, hashes and times, no data). The Kotlin kept its status (last synced,
//! problems, the folder's address) in a settings file (`plenty_connect_othersync`); here it's `status.json` in the
//! same folder, taken over once from the Kotlin's ([Keep::take_over]). All of it is "this phone only".

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use plenty_crypto::encoding::{b64u, unb64u};
use plenty_crypto::keys::{random_bytes, Key};
use serde_json::{json, Map, Value};

use super::ledger::Ledger;
use super::wire::ok_id;

/// How long an unpaired phone is looked for, to tell it (14 days).
pub const TELL_MS: i64 = 14 * 24 * 60 * 60 * 1000;

/// Seals and opens small secrets with a key that never leaves the phone (the Keystore's `plenty_sync_keys`, as the
/// Kotlin: 12-byte IV then AES-GCM).
pub trait Sealer: Send + Sync {
    /// Seals `plain`.
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    /// Opens what [Sealer::seal] made, or `None`.
    fn open(&self, sealed: &[u8]) -> Option<Vec<u8>>;
}

/// A phone this app syncs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    /// The pair's id: the same on both phones, and in every Plenty app that uses the pairing.
    pub id: String,
    /// The other phone's sync id for this app, if known ("" for a pairing taken from another Plenty app).
    pub peer: String,
    /// Its name.
    pub name: String,
    /// The pair's root key (32 bytes).
    pub root: Vec<u8>,
    /// When it was made (ms).
    pub created: i64,
    /// The address that worked last time.
    pub addr: Option<String>,
    /// Which end of the pairing this phone was: 0 showed the code, 1 scanned it.
    pub side: i32,
    /// Unpaired here and the other phone not told yet (ms), or 0.
    pub gone_at: i64,
}

impl Paired {
    /// Unpaired here, kept only to tell the other phone.
    pub fn gone(&self) -> bool {
        self.gone_at > 0
    }
}

/// How the folder's files are locked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    /// With the backup password (the default).
    Backup,
    /// With a password of their own.
    Own,
    /// Not locked.
    None,
}

impl Lock {
    /// Its name as kept ("backup", "own", "none").
    pub fn name(self) -> &'static str {
        match self {
            Lock::Backup => "backup",
            Lock::Own => "own",
            Lock::None => "none",
        }
    }
    /// From its kept name (anything else is the backup password, as the Kotlin).
    pub fn from_name(s: &str) -> Lock {
        match s {
            "own" => Lock::Own,
            "none" => Lock::None,
            _ => Lock::Backup,
        }
    }
}

/// What's kept about the last syncs and the folder (no secrets).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// The last sync's problem.
    pub problem: Option<String>,
    /// Each pair's last sync (ms).
    pub pair_sync: BTreeMap<String, i64>,
    /// Each pair's last problem.
    pub pair_problem: BTreeMap<String, String>,
    /// The folder's address (the shell's), if one is chosen.
    pub folder: Option<String>,
    /// Its name as shown.
    pub folder_name: Option<String>,
    /// How its files are locked.
    pub lock: Option<String>,
    /// This phone's salt for its own file (base64url).
    pub folder_salt: Option<String>,
    /// The ledger count this phone's own file was written at.
    pub folder_written: Option<i64>,
    /// Each other phone's file as last read (`modified:len`).
    pub folder_seen: BTreeMap<String, String>,
    /// The folder's last sync (ms).
    pub folder_sync: i64,
    /// Its last problem.
    pub folder_problem: Option<String>,
}

fn s(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::to_string)
}

fn i(v: Option<&Value>) -> Option<i64> {
    v.and_then(Value::as_i64)
}

impl Status {
    fn to_json(&self) -> Value {
        json!({
            "problem": self.problem,
            "pair_sync": self.pair_sync,
            "pair_problem": self.pair_problem,
            "folder": self.folder,
            "folder_name": self.folder_name,
            "lock": self.lock,
            "folder_salt": self.folder_salt,
            "folder_written": self.folder_written,
            "folder_seen": self.folder_seen,
            "folder_sync": self.folder_sync,
            "folder_problem": self.folder_problem,
        })
    }

    fn from_json(v: &Value) -> Status {
        let map_i = |k: &str| -> BTreeMap<String, i64> {
            v.get(k)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_i64()?)))
                        .collect()
                })
                .unwrap_or_default()
        };
        let map_s = |k: &str| -> BTreeMap<String, String> {
            v.get(k)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default()
        };
        Status {
            problem: s(v.get("problem")),
            pair_sync: map_i("pair_sync"),
            pair_problem: map_s("pair_problem"),
            folder: s(v.get("folder")),
            folder_name: s(v.get("folder_name")),
            lock: s(v.get("lock")),
            folder_salt: s(v.get("folder_salt")),
            folder_written: i(v.get("folder_written")),
            folder_seen: map_s("folder_seen"),
            folder_sync: i(v.get("folder_sync")).unwrap_or(0),
            folder_problem: s(v.get("folder_problem")),
        }
    }

    /// The Kotlin's status settings (`plenty_connect_othersync`, read by `plenty_store::takeover::read_prefs` and
    /// given as JSON values), as kept here.
    pub fn from_kotlin(prefs: &Map<String, Value>) -> Status {
        let mut st = Status {
            problem: s(prefs.get("problem")),
            folder: s(prefs.get("folder_uri")),
            lock: s(prefs.get("folder_lock")),
            folder_salt: s(prefs.get("folder_salt")),
            folder_written: i(prefs.get("folder_written")),
            folder_sync: i(prefs.get("folder_sync")).unwrap_or(0),
            folder_problem: s(prefs.get("folder_problem")),
            ..Status::default()
        };
        for (k, v) in prefs {
            if let Some(id) = k.strip_prefix("pair_sync_") {
                if let Some(t) = v.as_i64() {
                    st.pair_sync.insert(id.to_string(), t);
                }
            } else if let Some(id) = k.strip_prefix("pair_problem_") {
                if let Some(p) = v.as_str() {
                    st.pair_problem.insert(id.to_string(), p.to_string());
                }
            } else if let Some(phone) = k.strip_prefix("folder_seen_") {
                if let Some(p) = v.as_str() {
                    st.folder_seen.insert(phone.to_string(), p.to_string());
                }
            }
        }
        st
    }
}

/// The folder and the Keystore's sealing, for one app.
pub struct Keep {
    dir: PathBuf,
    sealer: Box<dyn Sealer>,
    lock: Mutex<()>,
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

impl Keep {
    /// Kept in `dir` (the app's `<no-backup>/plenty_sync`), secrets sealed by `sealer`.
    pub fn new(dir: PathBuf, sealer: Box<dyn Sealer>) -> Keep {
        let _ = std::fs::create_dir_all(&dir);
        Keep {
            dir,
            sealer,
            lock: Mutex::new(()),
        }
    }

    /// The folder (files on their way in go in its `parts`).
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn read_sealed(&self, name: &str) -> Option<Vec<u8>> {
        let bytes = std::fs::read(self.dir.join(name)).ok()?;
        if bytes.len() < 28 {
            return None;
        }
        self.sealer.open(&bytes)
    }

    fn write_sealed(&self, name: &str, plain: &[u8]) -> Result<(), String> {
        let sealed = self.sealer.seal(plain)?;
        write_atomic(&self.dir.join(name), &sealed)
            .map_err(|_| "This phone's sync settings couldn't be saved.".to_string())
    }

    /// This phone's sync id for this app: made once.
    pub fn me(&self) -> String {
        let _g = self.guard();
        let f = self.dir.join("me");
        if let Ok(t) = std::fs::read_to_string(&f) {
            let t = t.trim();
            if ok_id(t) {
                return t.to_string();
            }
        }
        let id = b64u(&random_bytes(12));
        let _ = write_atomic(&f, id.as_bytes());
        id
    }

    // ------------------------------------------------------------------ pairs

    fn all_pairs(&self, now: i64) -> Vec<Paired> {
        let Some(bytes) = self.read_sealed("pairs") else {
            return Vec::new();
        };
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return Vec::new();
        };
        v.get("pairs")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|o| {
                        Some(Paired {
                            id: s(o.get("id"))?,
                            peer: s(o.get("peer")).unwrap_or_default(),
                            name: s(o.get("name")).unwrap_or_default(),
                            root: unb64u(o.get("root")?.as_str()?)
                                .ok()
                                .filter(|r| r.len() == 32)?,
                            created: i(o.get("created")).unwrap_or(0),
                            addr: s(o.get("addr")),
                            side: i(o.get("side"))
                                .and_then(|x| i32::try_from(x).ok())
                                .unwrap_or(0),
                            gone_at: i(o.get("gone")).unwrap_or(0),
                        })
                    })
                    .filter(|p| !p.gone() || now - p.gone_at < TELL_MS)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn save_pairs(&self, list: &[Paired]) -> Result<(), String> {
        let arr: Vec<Value> = list
            .iter()
            .map(|p| {
                let mut o = json!({ "id": p.id, "peer": p.peer, "name": p.name, "root": b64u(&p.root), "created": p.created });
                if let (Some(a), Some(m)) = (&p.addr, o.as_object_mut()) {
                    m.insert("addr".into(), json!(a));
                }
                if let Some(m) = o.as_object_mut() {
                    m.insert("side".into(), json!(p.side));
                    if p.gone() {
                        m.insert("gone".into(), json!(p.gone_at));
                    }
                }
                o
            })
            .collect();
        self.write_sealed("pairs", json!({ "pairs": arr }).to_string().as_bytes())
    }

    /// The phones this app is paired with.
    pub fn pairs(&self, now: i64) -> Vec<Paired> {
        let _g = self.guard();
        self.all_pairs(now)
            .into_iter()
            .filter(|p| !p.gone())
            .collect()
    }

    /// Phones unpaired here that haven't been told yet.
    pub fn unpaired(&self, now: i64) -> Vec<Paired> {
        let _g = self.guard();
        self.all_pairs(now)
            .into_iter()
            .filter(Paired::gone)
            .collect()
    }

    /// Adds a pair (replacing one with the same id or other phone: pairing again starts afresh).
    pub fn add_pair(&self, p: Paired, now: i64) -> Result<(), String> {
        let _g = self.guard();
        let mut all: Vec<Paired> = self
            .all_pairs(now)
            .into_iter()
            .filter(|o| o.id != p.id && (p.peer.is_empty() || o.peer != p.peer || o.gone()))
            .collect();
        all.push(p);
        self.save_pairs(&all)
    }

    /// Unpairs `id`. `tell`: keep a note to tell the other phone at the next contact (false when the other phone said
    /// so). Gives the pair that went.
    pub fn remove_pair(&self, id: &str, tell: bool, now: i64) -> Option<Paired> {
        let gone = {
            let _g = self.guard();
            let all = self.all_pairs(now);
            let gone = all.iter().find(|p| p.id == id && !p.gone())?.clone();
            let mut keep: Vec<Paired> = all.into_iter().filter(|p| p.id != id).collect();
            if tell {
                keep.push(Paired {
                    gone_at: now.max(1),
                    ..gone.clone()
                });
            }
            self.save_pairs(&keep).ok()?;
            gone
        };
        self.change_status(|st| {
            st.pair_sync.remove(id);
            st.pair_problem.remove(id);
        });
        if let Some(mut l) = self.ledger() {
            l.forget(&format!("p:{id}"));
            let _ = self.save_ledger(&l);
        }
        Some(gone)
    }

    /// The other phone has heard it was unpaired: the note goes.
    pub fn told(&self, id: &str, now: i64) {
        let _g = self.guard();
        let all = self.all_pairs(now);
        if all.iter().any(|p| p.id == id && p.gone()) {
            let keep: Vec<Paired> = all
                .into_iter()
                .filter(|p| !(p.id == id && p.gone()))
                .collect();
            let _ = self.save_pairs(&keep);
        }
    }

    /// Remembers where a paired phone was found.
    pub fn set_address(&self, id: &str, address: &str, now: i64) {
        let _g = self.guard();
        let all = self.all_pairs(now);
        if !all
            .iter()
            .any(|p| p.id == id && p.addr.as_deref() != Some(address))
        {
            return;
        }
        let all: Vec<Paired> = all
            .into_iter()
            .map(|p| {
                if p.id == id {
                    Paired {
                        addr: Some(address.to_string()),
                        ..p
                    }
                } else {
                    p
                }
            })
            .collect();
        let _ = self.save_pairs(&all);
    }

    // ------------------------------------------------------------------ the folder's password and keys

    /// The folder's own password, if one is set.
    pub fn folder_password(&self) -> Option<String> {
        self.read_sealed("folderpw")
            .and_then(|b| String::from_utf8(b).ok())
    }

    /// Sets the folder's own password (or forgets it).
    pub fn set_folder_password(&self, password: Option<&str>) -> Result<(), String> {
        self.clear_folder_keys();
        match password {
            None => {
                let _ = std::fs::remove_file(self.dir.join("folderpw"));
                Ok(())
            }
            Some(p) => self.write_sealed("folderpw", p.as_bytes()),
        }
    }

    /// A key already made from the password for this salt and rounds (making one takes a second or two).
    pub fn folder_key(&self, salt: &[u8], rounds: u32) -> Option<Key> {
        let _g = self.guard();
        let v: Value = serde_json::from_slice(&self.read_sealed("folderkeys")?).ok()?;
        let k = v.get(format!("{}:{rounds}", b64u(salt)))?.as_str()?;
        Key::from_slice(&unb64u(k).ok()?).ok()
    }

    /// Keeps a key made from the password (the newest 16).
    pub fn keep_folder_key(&self, salt: &[u8], rounds: u32, key: &Key) {
        let _g = self.guard();
        let mut kept: Vec<(String, Value)> = self
            .read_sealed("folderkeys")
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v.as_object().cloned())
            .map(|m| m.into_iter().collect())
            .unwrap_or_default();
        let name = format!("{}:{rounds}", b64u(salt));
        kept.retain(|(k, _)| *k != name);
        let skip = kept.len().saturating_sub(15);
        let mut m: Map<String, Value> = kept.into_iter().skip(skip).collect();
        m.insert(name, json!(b64u(key.bytes())));
        let _ = self.write_sealed("folderkeys", Value::Object(m).to_string().as_bytes());
    }

    /// Forgets the keys made from the password, and this phone's salt.
    pub fn clear_folder_keys(&self) {
        let _ = std::fs::remove_file(self.dir.join("folderkeys"));
        self.change_status(|st| {
            st.folder_salt = None;
            st.folder_written = None;
        });
    }

    /// This phone's salt for its own file: made once per password.
    pub fn own_salt(&self) -> Vec<u8> {
        if let Some(s) = self
            .status()
            .folder_salt
            .and_then(|s| unb64u(&s).ok())
            .filter(|s| s.len() == 16)
        {
            return s;
        }
        let salt = random_bytes(16);
        let kept = b64u(&salt);
        self.change_status(|st| st.folder_salt = Some(kept.clone()));
        salt
    }

    // ------------------------------------------------------------------ the folder

    /// How the folder's files are locked.
    pub fn lock(&self) -> Lock {
        Lock::from_name(self.status().lock.as_deref().unwrap_or(""))
    }

    /// Sets how they're locked (the keys made from the old password go; a password of their own only for `Own`).
    pub fn set_lock(&self, lock: Lock) {
        self.change_status(|st| st.lock = Some(lock.name().into()));
        self.clear_folder_keys();
        if lock != Lock::Own {
            let _ = self.set_folder_password(None);
        }
    }

    /// Chooses the folder (or none): every file in it is read afresh, and this phone's written.
    pub fn set_folder(&self, address: Option<&str>, name: Option<&str>) {
        self.change_status(|st| {
            st.folder = address.map(str::to_string);
            st.folder_name = name.map(str::to_string);
            st.folder_seen.clear();
            st.folder_written = None;
            st.folder_sync = 0;
            st.folder_problem = None;
        });
    }

    // ------------------------------------------------------------------ status

    /// What's kept about the last syncs and the folder.
    pub fn status(&self) -> Status {
        let _g = self.guard();
        std::fs::read(self.dir.join("status.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map(|v| Status::from_json(&v))
            .unwrap_or_default()
    }

    /// Changes it.
    pub fn change_status(&self, f: impl FnOnce(&mut Status)) {
        let mut st = self.status();
        f(&mut st);
        let _g = self.guard();
        let _ = write_atomic(
            &self.dir.join("status.json"),
            st.to_json().to_string().as_bytes(),
        );
    }

    /// Whether the status is kept here yet (a Kotlin app's is taken over once, [Keep::take_over]).
    pub fn has_status(&self) -> bool {
        self.dir.join("status.json").exists()
    }

    /// Takes over the Kotlin's status settings, once (nothing happens when the status is kept here already).
    pub fn take_over(&self, prefs: &Map<String, Value>) {
        if self.has_status() {
            return;
        }
        let st = Status::from_kotlin(prefs);
        self.change_status(|s| *s = st);
    }

    // ------------------------------------------------------------------ the ledger

    /// The ledger (a fresh one if there's none, or it's another phone's).
    pub fn ledger(&self) -> Option<Ledger> {
        let me = self.me();
        let _g = self.guard();
        let f = self.dir.join("ledger.json");
        let l = std::fs::read(&f)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| Ledger::from_json(&v))
            .filter(|l| l.me == me);
        Some(l.unwrap_or_else(|| Ledger::new(&me)))
    }

    /// Saves the ledger.
    pub fn save_ledger(&self, ledger: &Ledger) -> Result<(), String> {
        let _g = self.guard();
        write_atomic(
            &self.dir.join("ledger.json"),
            ledger.to_json().to_string().as_bytes(),
        )
        .map_err(|_| "What was synced couldn't be noted on this phone.".to_string())
    }

    /// Everything forgotten (nothing paired and no folder any more): next time starts afresh.
    pub fn forget_ledger(&self) {
        let _g = self.guard();
        let _ = std::fs::remove_file(self.dir.join("ledger.json"));
    }

    /// Whether anything is set up: a paired phone (or one still to tell) or a folder.
    pub fn is_set_up(&self, now: i64) -> bool {
        let _g = self.guard();
        !self.all_pairs(now).is_empty() || self.status_unlocked().folder.is_some()
    }

    fn status_unlocked(&self) -> Status {
        std::fs::read(self.dir.join("status.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map(|v| Status::from_json(&v))
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
pub(crate) mod tests {
    use super::*;

    /// A stand-in for the Keystore: XOR with a fixed byte after a 12-byte IV (enough to show sealing happens).
    pub struct FakeSealer;
    impl Sealer for FakeSealer {
        fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
            let mut out = vec![7u8; 12];
            out.extend(plain.iter().map(|b| b ^ 0x5a));
            out.extend([0u8; 16]);
            Ok(out)
        }
        fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
            let body = sealed.get(12..sealed.len().checked_sub(16)?)?;
            Some(body.iter().map(|b| b ^ 0x5a).collect())
        }
    }

    fn keep() -> (tempfile::TempDir, Keep) {
        let d = tempfile::tempdir().unwrap();
        let k = Keep::new(d.path().join("plenty_sync"), Box::new(FakeSealer));
        (d, k)
    }

    fn pair(id: &str, peer: &str) -> Paired {
        Paired {
            id: id.into(),
            peer: peer.into(),
            name: "Bob's phone".into(),
            root: vec![1; 32],
            created: 5,
            addr: None,
            side: 1,
            gone_at: 0,
        }
    }

    #[test]
    fn the_kotlin_pairs_file_reads_and_writes_the_same() {
        let (_d, k) = keep();
        // what the Kotlin SyncStore.savePairs writes (sealed)
        let kotlin = r#"{"pairs":[{"id":"pairA","peer":"PeerPhone01","name":"Bob","root":"AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE","created":7,"addr":"192.168.1.9","side":1}]}"#;
        std::fs::write(
            k.dir().join("pairs"),
            FakeSealer.seal(kotlin.as_bytes()).unwrap(),
        )
        .unwrap();
        let p = k.pairs(10);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].addr.as_deref(), Some("192.168.1.9"));
        assert_eq!(p[0].side, 1);
        assert_eq!(p[0].root, vec![1; 32]);
        k.set_address("pairA", "192.168.1.10", 10);
        let back: Value = serde_json::from_slice(&k.read_sealed("pairs").unwrap()).unwrap();
        assert_eq!(back["pairs"][0]["addr"], "192.168.1.10");
        assert_eq!(back["pairs"][0]["peer"], "PeerPhone01");
        assert!(back["pairs"][0].get("gone").is_none());
    }

    #[test]
    fn unpairing_keeps_a_note_to_tell_the_other_phone_for_14_days() {
        let (_d, k) = keep();
        k.add_pair(pair("a", "PeerPhone01"), 1).unwrap();
        k.change_status(|s| {
            s.pair_sync.insert("a".into(), 3);
        });
        assert!(k.remove_pair("a", true, 100).is_some());
        assert!(k.pairs(100).is_empty());
        assert_eq!(k.unpaired(100).len(), 1);
        assert!(k.status().pair_sync.is_empty());
        assert!(k.is_set_up(100));
        assert!(k.unpaired(100 + TELL_MS).is_empty());
        k.told("a", 200);
        assert!(k.unpaired(200).is_empty());
        // pairing again with the same phone replaces the old pair
        k.add_pair(pair("b", "PeerPhone01"), 1).unwrap();
        k.add_pair(pair("c", "PeerPhone01"), 1).unwrap();
        assert_eq!(k.pairs(300).len(), 1);
    }

    #[test]
    fn this_phones_id_is_made_once() {
        let (_d, k) = keep();
        let a = k.me();
        assert!(ok_id(&a));
        assert_eq!(k.me(), a);
        assert_eq!(k.ledger().unwrap().me, a);
    }

    #[test]
    fn the_kotlin_status_is_taken_over_once() {
        let (_d, k) = keep();
        let prefs = json!({
            "folder_uri": "content://tree/x", "folder_lock": "own", "folder_salt": "AAAAAAAAAAAAAAAAAAAAAA",
            "folder_written": 4, "folder_seen_PeerPhone01": "9:10", "pair_sync_pairA": 77,
            "pair_problem_pairA": "Not found", "folder_sync": 8, "problem": "x"
        });
        k.take_over(prefs.as_object().unwrap());
        let st = k.status();
        assert_eq!(st.folder.as_deref(), Some("content://tree/x"));
        assert_eq!(k.lock(), Lock::Own);
        assert_eq!(st.folder_written, Some(4));
        assert_eq!(st.folder_seen["PeerPhone01"], "9:10");
        assert_eq!(st.pair_sync["pairA"], 77);
        assert_eq!(st.pair_problem["pairA"], "Not found");
        assert_eq!(k.own_salt(), vec![0; 16]);
        // a second time changes nothing
        k.change_status(|s| s.folder_sync = 99);
        k.take_over(prefs.as_object().unwrap());
        assert_eq!(k.status().folder_sync, 99);
    }

    #[test]
    fn folder_keys_and_password() {
        let (_d, k) = keep();
        k.set_lock(Lock::Own);
        k.set_folder_password(Some("correct horse")).unwrap();
        assert_eq!(k.folder_password().as_deref(), Some("correct horse"));
        let key = Key::from_slice(&[9; 32]).unwrap();
        for n in 0..20u8 {
            k.keep_folder_key(&[n; 16], 1000, &key);
        }
        assert!(k.folder_key(&[19; 16], 1000).is_some());
        assert!(k.folder_key(&[0; 16], 1000).is_none(), "the newest 16 kept");
        k.set_lock(Lock::Backup);
        assert!(k.folder_password().is_none());
        assert!(k.folder_key(&[19; 16], 1000).is_none());
    }
}
