//! The kept sync state (Plenty Core 0.34.0, plan 1.3 and 1.6): one small file per app, `plenty-sync-state.json` in the
//! app's folder, written by every round and read by the screen, the background job and the family door alike. It is
//! the only source of "Synced", "Syncing…" and "Not synced": nothing else in an app keeps a last-sync time or problem.
//!
//! "Syncing" is believed only while a round really runs in this process: a round cut off by Android (the app swiped
//! away while it joined) leaves `syncing` in the file, and the next read says it stopped.
//!
//! ```
//! use plenty_sync::state::SyncState;
//! let dir = std::env::temp_dir().join(format!("plenty-state-doc-{}", std::process::id()));
//! let s = SyncState::read(&dir);
//! assert!(!s.syncing && s.last_ok == 0 && s.every == 0);
//! ```

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};

/// The file's name in the app's folder.
pub const FILE: &str = "plenty-sync-state.json";

/// What the last round did, in counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Changes the server kept.
    pub sent: usize,
    /// Deletes the server kept.
    pub deleted: usize,
    /// Changes brought down and applied here.
    pub received: usize,
    /// Changes the server didn't keep.
    pub failed: usize,
    /// Things taken back from an old install.
    pub restored: usize,
    /// Things that couldn't be taken back yet.
    pub restore_failed: usize,
}

impl Counts {
    /// What came down to this phone: fetched and taken back.
    pub fn brought_down(&self) -> usize {
        self.received + self.restored
    }
}

/// How far this install's first pull after joining has got (Plenty Core 0.35.4, the join-progress hook): kept by
/// the round while it runs, and answered through the family door, so the Plenty Connect app shows "3 of 4 apps
/// joined" and "1,204 of 1,330 things" over every app on the phone (`join_progress`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Getting {
    /// Things brought down so far.
    pub so_far: usize,
    /// How many there are in all, once the server counts them (None from an older server).
    pub of: Option<usize>,
    /// The first pull has finished: `so_far` is what came down.
    pub done: bool,
}

/// The kept state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncState {
    /// A round is running now, in this process.
    pub syncing: bool,
    /// When the running (or last) round started (ms).
    pub since: i64,
    /// When a round last ended without a problem reaching the server (ms; 0 never).
    pub last_ok: i64,
    /// When a round was last tried (ms; 0 never).
    pub last_try: i64,
    /// What the last finished round did.
    pub last: Option<Counts>,
    /// Why the last round stopped, in words ("Can't reach the server at 192.168.1.20:8787…"); None when it finished.
    pub problem: Option<String>,
    /// Each record the server refused in the last round, in words.
    pub refused: Vec<String>,
    /// Bringing back your things from an old install didn't work yet, in words.
    pub restore_problem: Option<String>,
    /// How often to sync in the background, in minutes (0: not chosen, so the default).
    pub every: i64,
    /// An app's own old choice was moved here once ([`crate::schedule::adopt`]).
    pub adopted: bool,
    /// The server said this install was taken off it (`removed`) or another install took its place (`replaced`): the
    /// app opens on "Join again?" (plan 1.5), never on its first-open screen.
    pub removed: bool,
    /// The install (device id) whose first pull has finished: until it matches the joined device, `Single` and
    /// `Merged` collections never push.
    pub first_pull_for: Option<String>,
    /// What came down but can't go into the phone yet, in the app's words (Plenty Core 0.34.6;
    /// `round::SyncApp::waiting`).
    pub waiting: Option<String>,
    /// How far the first pull after joining has got (Plenty Core 0.35.4); None before joining, and for an install
    /// that joined before 0.35.4.
    pub getting: Option<Getting>,
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

fn running() -> &'static Mutex<Vec<PathBuf>> {
    static R: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Vec::new()))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether a round for the app kept in `dir` is running in this process now.
pub fn is_running(dir: &Path) -> bool {
    lock(running()).iter().any(|d| d == dir)
}

/// A running round: while it lives, [`is_running`] says so. Dropped (even by a panic's unwinding), it stops.
#[derive(Debug)]
pub struct Running(PathBuf);

impl Drop for Running {
    fn drop(&mut self) {
        lock(running()).retain(|d| d != &self.0);
    }
}

/// Starts a round for `dir`, or None when one is running there already (one round at a time per app).
pub fn begin(dir: &Path) -> Option<Running> {
    let mut r = lock(running());
    if r.iter().any(|d| d == dir) {
        return None;
    }
    r.push(dir.to_path_buf());
    Some(Running(dir.to_path_buf()))
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn count(v: &Value, k: &str) -> usize {
    usize::try_from(num(v, k)).unwrap_or(0)
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl SyncState {
    /// The state kept in `dir` (an app's folder); the default when there's none or it can't be read.
    pub fn read(dir: &Path) -> SyncState {
        let v: Value = std::fs::read(path(dir))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        let mut s = SyncState::from_json(&v);
        // only a round running in this process is syncing: one cut off by Android left the word behind
        s.syncing = s.syncing && is_running(dir);
        s
    }

    /// From the file's JSON.
    pub fn from_json(v: &Value) -> SyncState {
        SyncState {
            syncing: v.get("syncing").and_then(Value::as_bool) == Some(true),
            since: num(v, "since"),
            last_ok: num(v, "lastOk"),
            last_try: num(v, "lastTry"),
            last: v.get("last").filter(|l| l.is_object()).map(|l| Counts {
                sent: count(l, "sent"),
                deleted: count(l, "deleted"),
                received: count(l, "received"),
                failed: count(l, "failed"),
                restored: count(l, "restored"),
                restore_failed: count(l, "restoreFailed"),
            }),
            problem: text(v, "problem"),
            refused: v
                .get("refused")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            restore_problem: text(v, "restoreProblem"),
            every: num(v, "every"),
            adopted: v.get("adopted").and_then(Value::as_bool) == Some(true),
            first_pull_for: text(v, "firstPullFor"),
            removed: v.get("removed").and_then(Value::as_bool) == Some(true),
            waiting: text(v, "waiting"),
            getting: v.get("getting").filter(|g| g.is_object()).map(|g| Getting {
                so_far: count(g, "soFar"),
                of: g
                    .get("of")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok()),
                done: g.get("done").and_then(Value::as_bool) == Some(true),
            }),
        }
    }

    /// As the file's JSON.
    pub fn to_json(&self) -> Value {
        json!({
            "syncing": self.syncing,
            "since": self.since,
            "lastOk": self.last_ok,
            "lastTry": self.last_try,
            "last": self.last.map(|c| json!({
                "sent": c.sent, "deleted": c.deleted, "received": c.received, "failed": c.failed,
                "restored": c.restored, "restoreFailed": c.restore_failed,
            })),
            "problem": self.problem,
            "refused": self.refused,
            "restoreProblem": self.restore_problem,
            "every": self.every,
            "adopted": self.adopted,
            "firstPullFor": self.first_pull_for,
            "removed": self.removed,
            "waiting": self.waiting,
            "getting": self.getting.map(|g| json!({ "soFar": g.so_far, "of": g.of, "done": g.done })),
        })
    }

    /// Keeps it in `dir` (a new file moved into place, so a reader never sees half of one).
    pub fn write(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.new"));
        std::fs::write(&tmp, self.to_json().to_string())?;
        std::fs::rename(&tmp, path(dir))
    }

    /// Changes the kept state in `dir` and keeps it; returns the new state. Rounds, the schedule and the door all
    /// change it this way, so none loses what another wrote.
    pub fn update(dir: &Path, change: impl FnOnce(&mut SyncState)) -> SyncState {
        static WRITING: Mutex<()> = Mutex::new(());
        let _one = lock(&WRITING);
        let mut s = SyncState::read(dir);
        change(&mut s);
        let _ = s.write(dir);
        s.syncing = s.syncing && is_running(dir);
        s
    }

    /// Forgets everything about the server (after leaving), keeping this phone's choice of how often.
    pub fn forget_server(&mut self) {
        *self = SyncState {
            every: self.every,
            adopted: self.adopted,
            ..SyncState::default()
        };
    }

    /// Whether this install's first pull has finished (`device`: the joined device id).
    pub fn first_pull_done(&self, device: Option<&str>) -> bool {
        device.is_some() && self.first_pull_for.as_deref() == device
    }
}

/// Something to tell when a round brought anything down (the open window redraws; plan 1.1's "data changed").
pub type Watcher = Box<dyn Fn(&Path, &SyncState) + Send + Sync>;

fn watchers() -> &'static Mutex<Vec<Watcher>> {
    static W: OnceLock<Mutex<Vec<Watcher>>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(Vec::new()))
}

/// Tells `f` after every round that changed the state (each round's end, whatever it did; `state.last` says what
/// came down). The app's window registers one that reloads its lists on the screen's thread.
pub fn watch(f: Watcher) {
    lock(watchers()).push(f);
}

thread_local! {
    /// A watcher is being told on this thread now.
    static TELLING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tells every watcher, never from inside a watcher (Plenty Core 0.34.9; Talk's Settings › Plenty Connect redrew
/// without end: a watcher that draws the page asked what's waiting, which told the watchers again).
pub(crate) fn changed(dir: &Path, s: &SyncState) {
    if TELLING.with(std::cell::Cell::get) {
        return;
    }
    TELLING.with(|t| t.set(true));
    for w in lock(watchers()).iter() {
        w(dir, s);
    }
    TELLING.with(|t| t.set(false));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_read_back() {
        let d = tempfile::tempdir().unwrap();
        let s = SyncState {
            syncing: false,
            since: 5,
            last_ok: 7,
            last_try: 9,
            last: Some(Counts {
                received: 14,
                restored: 2,
                ..Counts::default()
            }),
            problem: Some("Can't reach the server.".into()),
            refused: vec!["Too big.".into()],
            restore_problem: None,
            every: 30,
            adopted: true,
            first_pull_for: Some("dev_12345678".into()),
            removed: true,
            waiting: Some("3 texts are waiting.".into()),
            getting: Some(Getting {
                so_far: 1204,
                of: Some(1330),
                done: false,
            }),
        };
        s.write(d.path()).unwrap();
        assert_eq!(SyncState::read(d.path()), s);
        assert_eq!(s.last.unwrap().brought_down(), 16);
        assert!(s.first_pull_done(Some("dev_12345678")));
        assert!(!s.first_pull_done(Some("dev_other")) && !s.first_pull_done(None));
    }

    #[test]
    fn syncing_is_believed_only_while_a_round_runs_here() {
        // the app was swiped away during a round: the file still says syncing
        let d = tempfile::tempdir().unwrap();
        SyncState {
            syncing: true,
            since: 1,
            ..SyncState::default()
        }
        .write(d.path())
        .unwrap();
        assert!(!SyncState::read(d.path()).syncing);
        // a round running now
        let r = begin(d.path()).unwrap();
        assert!(SyncState::read(d.path()).syncing);
        // and only one at a time
        assert!(begin(d.path()).is_none());
        drop(r);
        assert!(!SyncState::read(d.path()).syncing);
        assert!(begin(d.path()).is_some());
    }

    #[test]
    fn a_damaged_file_reads_as_never_synced() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(FILE), b"{half").unwrap();
        assert_eq!(SyncState::read(d.path()), SyncState::default());
    }

    #[test]
    fn a_file_from_before_the_join_progress_has_none() {
        // Plenty Core 0.35.3's file: no "getting"; and one whose total isn't known yet
        let old = SyncState::from_json(&json!({ "lastOk": 5, "firstPullFor": "dev_1" }));
        assert_eq!(old.getting, None);
        let s = SyncState::from_json(
            &json!({ "getting": { "soFar": 400, "of": null, "done": false } }),
        );
        assert_eq!(
            s.getting,
            Some(Getting {
                so_far: 400,
                of: None,
                done: false
            })
        );
        assert_eq!(SyncState::from_json(&s.to_json()), s);
    }
}
