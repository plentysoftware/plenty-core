//! The one sync path (Plenty Core 0.34.0, plan 1.1): every round an app runs (after joining, on the schedule, on Sync
//! now, on Resync, when opened) is [`run`]. An app describes its data once, as a [`SyncApp`], and never talks to
//! `/api/v1/sync` itself (`Client::call` refuses it).
//!
//! A round, in order:
//! 1. **Takes your things back** from removed or replaced installs of the same person and app (`Client::restore`),
//!    every [`Kind::Things`] collection the app restores.
//! 2. **Sends** what's waiting: [`Kind::Things`] always; [`Kind::Single`] and [`Kind::Merged`] only once this
//!    install's first pull has finished; never [`Kind::Local`]; never a collection whose restore failed.
//! 3. **Fetches** what's new, applying each record by its kind: a `Single` record's first pull lets the server's copy
//!    win (or the app's merge); a `Merged` set is merged by item id, never replaced whole. A first pull straight
//!    after a restore starts from what the restore already brought down, so nothing comes down twice.
//! 4. After the first pull, sends what `Single` and `Merged` collections still have waiting.
//!
//! **A failed restore** never stops the pull: the person sees what's on the server, the collections being restored
//! hold their sends (nothing goes up under the wrong ids), other collections sync, the status says why in words,
//! and the next round tries again.
//!
//! The kept state ([`crate::state::SyncState`]) is written at the start and end of every round; it is what every
//! screen, the background job and the family door read.

use std::collections::BTreeMap;
use std::path::PathBuf;

use plenty_model::record::Record;
use plenty_model::source::{Pending, RestoreApp, SyncSource};

use crate::client::Client;
use crate::engine::{Engine, Report};
use crate::error::SyncError;
use crate::kinds::{in_order, merge_sets, Collection, Kind};
use crate::restore::Restored;
use crate::state::{Counts, SyncState};

/// An app's data, described once for the round.
pub trait SyncApp: Send + Sync + 'static {
    /// Every collection the app syncs (and the ones that stay here), each with its kind.
    fn collections(&self) -> Vec<Collection>;
    /// Where its records live (`plenty_store::Store` for store apps).
    fn source(&self) -> &dyn SyncSource;
    /// Its restore for this install, made fresh each round (the install's prefix changes when it joins again):
    /// `plenty_store::StoreRestore::new(&store, &prefix, &collections)` for store apps.
    fn restore(&self) -> Box<dyn RestoreApp + '_>;
    /// Its Plenty Connect client.
    fn client(&self) -> &Client;
    /// The app's own folder, where Core keeps the sync state (`plenty-sync-state.json`).
    fn dir(&self) -> PathBuf;
    /// App-only steps before sending (Calendar's bridge, Notes' shared folders). Default: none.
    fn before_push(&self) -> Result<(), SyncError> {
        Ok(())
    }
    /// App-only steps after fetching. Default: none.
    fn after_pull(&self, _report: &Report) -> Result<(), SyncError> {
        Ok(())
    }
    /// Whether records made before joining still carry this phone's old ids (`plenty_store::rekey::due`): then the
    /// first pull comes down before anything is sent, and [`SyncApp::rekey`] renames them.
    fn rekey_due(&self) -> bool {
        false
    }
    /// Renames records made before joining (`plenty_store::rekey::on_join`); Err: what went wrong, in words.
    fn rekey(&self) -> Result<(), String> {
        Ok(())
    }
    /// Pair once for the whole phone: this app's pairings, for the family door. None for an app without
    /// phone-to-phone sync.
    fn pairings(&self) -> Vec<crate::family::Pairing> {
        Vec::new()
    }
    /// Removes a pairing another Plenty app unpaired everywhere; true when there was one.
    fn unpair(&self, _id: &str) -> bool {
        false
    }
    /// The app left the server (from its own Settings or another app through the door): forget anything it keeps
    /// about it. Default: nothing (Core's own state is cleared by the leave).
    fn left(&self) {}
    /// The family store this app holds for the other apps of its family on the phone, answered through Core's door
    /// to its members only (Plenty Core 0.34.3; Talk's TALK-05). Default: none.
    fn family_store(&self) -> Option<crate::family_store::Shared<'_>> {
        None
    }
    /// The person's My card, for the other Plenty apps on the phone to read through Core's door (Plenty Core 0.35.2;
    /// one My card across the apps, kept by Contacts: T24, outside review CODE-S-01). Default: none; Talk answers it.
    fn my_card(&self) -> Option<crate::family::MyCard> {
        None
    }
    /// What came down but can't go into the phone yet, in the app's words (Plenty Core 0.34.6; Talk: "120 texts from
    /// Plenty Connect are waiting. Make Talk your texting app to bring them in."). Read after every round and by
    /// [`refresh_waiting`]; the join's Got it page and the Plenty Connect page show it until it's None. Default: none.
    fn waiting(&self) -> Option<String> {
        None
    }
    /// How many things the round has brought down so far, every [`PROGRESS_EVERY`] (Plenty Core 0.34.6), for the
    /// join page's line while a new phone's things come down. Default: nothing.
    fn progress(&self, _brought_down: usize) {}
    /// The same, with how many there are in all once the server counts them (Plenty Core 0.34.7, Plenty Connect
    /// 0.35.5's `sync-totals`; None from an older server), for "1,240 of 5,120" (`join_start::getting_of`). The
    /// default tells [`SyncApp::progress`].
    fn progress_of(&self, brought_down: usize, _of: Option<usize>) {
        self.progress(brought_down);
    }
}

/// How often a round tells [`SyncApp::progress`] how far it's got.
pub const PROGRESS_EVERY: usize = 200;

/// Reads [`SyncApp::waiting`] again and keeps it (Plenty Core 0.34.6): after the app was given what it needed (a
/// default-app role, a permission) and wrote what was waiting, so the Plenty Connect page stops saying so at once.
/// The watchers are told only when the words changed (Plenty Core 0.34.9), and never from inside one.
pub fn refresh_waiting(app: &dyn SyncApp) {
    let dir = app.dir();
    let before = SyncState::read(&dir).waiting;
    let waiting = keep_waiting(app);
    if waiting != before {
        let state = SyncState::read(&dir);
        crate::state::changed(&dir, &state);
    }
}

/// What's waiting, asked of the app now and kept, telling nobody (Plenty Core 0.34.9): for a page that shows it as
/// it's drawn (`plenty_ui::sync_status::fill_connect_live`), so drawing it never makes it draw again. Written only
/// when it changed.
pub fn keep_waiting(app: &dyn SyncApp) -> Option<String> {
    let waiting = app.waiting();
    let dir = app.dir();
    if SyncState::read(&dir).waiting != waiting {
        SyncState::update(&dir, |s| s.waiting.clone_from(&waiting));
    }
    waiting
}

/// Why a round runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Straight after joining (the join runner).
    Joined,
    /// The background repeat.
    Scheduled,
    /// Sync now (Settings, the door).
    SyncNow,
    /// Fetch everything again and send everything waiting.
    Resync,
    /// The app was opened.
    Opened,
}

impl Why {
    /// As the log says it.
    pub fn word(self) -> &'static str {
        match self {
            Why::Joined => "joined",
            Why::Scheduled => "scheduled",
            Why::SyncNow => "sync-now",
            Why::Resync => "resync",
            Why::Opened => "opened",
        }
    }
}

/// What a round did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Sent, deleted, received, failed, and the refused records' problems.
    pub report: Report,
    /// Taken back from old installs.
    pub restored: Restored,
    /// Bringing things back didn't work, in words; the collections being restored held their sends.
    pub restore_problem: Option<String>,
    /// This install's first pull has finished.
    pub first_pull_done: bool,
    /// What came down but can't go into the phone yet ([`SyncApp::waiting`]).
    pub waiting: Option<String>,
}

impl Outcome {
    /// As the kept counts.
    pub fn counts(&self) -> Counts {
        Counts {
            sent: self.report.sent,
            deleted: self.report.deleted,
            received: self.report.received,
            failed: self.report.failed,
            restored: self.restored.restored,
            restore_failed: self.restored.failed,
        }
    }
}

/// Words for a restore that didn't work yet.
fn restore_words(why: &str) -> String {
    format!("Couldn't bring back your things from your old phone: {why} Trying again next sync.")
}

/// Runs one round for `app`. Err when it couldn't run at all (not joined, the server couldn't be reached, another
/// round running): the kept state then says why, in words, and when it was tried.
pub fn run(app: &dyn SyncApp, why: Why) -> Result<Outcome, SyncError> {
    let Some(running) = claim(app) else {
        return Err(SyncError::new("busy", "A sync is running already."));
    };
    run_claimed(app, why, running)
}

/// Claims the next round for `app` and marks the kept state syncing, or None when a round runs already. The door's
/// Sync now claims first, so its answer comes only once "Syncing…" is true, then runs the round on a thread
/// ([`run_claimed`]).
pub fn claim(app: &dyn SyncApp) -> Option<crate::state::Running> {
    let dir = app.dir();
    let running = crate::state::begin(&dir)?;
    let start = app.client().clock().now_ms();
    SyncState::update(&dir, |s| {
        s.syncing = true;
        s.since = start;
        s.last_try = start;
    });
    Some(running)
}

/// Runs the round claimed with [`claim`]; the claim ends with it.
pub fn run_claimed(
    app: &dyn SyncApp,
    why: Why,
    running: crate::state::Running,
) -> Result<Outcome, SyncError> {
    let dir = app.dir();
    let clock = app.client().clock();
    let result = round(app, why);
    let end = clock.now_ms();
    let device = app.client().device_id();
    let state = SyncState::update(&dir, |s| {
        s.syncing = false;
        match &result {
            Ok(out) => {
                s.last_ok = end;
                s.problem = None;
                s.last = Some(out.counts());
                s.refused = out.report.problems.iter().map(|p| p.words()).collect();
                s.restore_problem.clone_from(&out.restore_problem);
                s.waiting.clone_from(&out.waiting);
                if out.first_pull_done {
                    s.first_pull_for.clone_from(&device);
                    // the first pull after joining is done: what came down is kept, for "Joined · 212 contacts"
                    if let Some(g) = s.getting.as_mut().filter(|g| !g.done) {
                        g.so_far = g.so_far.max(out.counts().brought_down());
                        g.of = Some(g.so_far);
                        g.done = true;
                    }
                }
            }
            Err(e) => {
                s.problem = Some(e.message.clone());
            }
        }
        s.removed = matches!(&result, Err(e) if e.code == "removed" || e.code == "replaced");
    });
    drop(running);
    crate::state::changed(&dir, &state);
    result
}

/// Whether this install has joined but its first pull never finished (the app was swiped away while it joined, or
/// the phone lost its signal): the app runs a round when it next opens, and its screen shows it coming down.
pub fn first_pull_due(app: &dyn SyncApp) -> bool {
    let c = app.client();
    c.is_joined() && !SyncState::read(&app.dir()).first_pull_done(c.device_id().as_deref())
}

fn round(app: &dyn SyncApp, why: Why) -> Result<Outcome, SyncError> {
    let client = app.client();
    if !client.is_joined() {
        return Err(SyncError::not_joined());
    }
    let all = app.collections();
    let names = in_order(&all);
    let kind_of = |c: &str| {
        all.iter()
            .find(|x| x.name == c)
            .map(|x| x.kind)
            .unwrap_or(Kind::Things)
    };
    let engine = Engine::new(client, app.source());
    // sync clashes are kept for the person on things only (K8): Single and Merged records are merged already
    let things: Vec<String> = names
        .iter()
        .filter(|c| matches!(kind_of(c.as_str()), Kind::Things))
        .cloned()
        .collect();
    engine.watch_clashes(&things);
    if why == Why::Resync {
        engine.reset_pull(&names)?;
    }
    if matches!(why, Why::Opened | Why::Resync) {
        // fresh "take back from" sources and names; a round goes on without them
        let _ = client.hello();
    }
    let mut out = Outcome::default();

    // 1. your things back from old installs
    let mut held: Vec<String> = Vec::new();
    let mut fetched = None;
    {
        let restore = app.restore();
        let restoring: Vec<String> = restore
            .restore_collections()
            .into_iter()
            .filter(|c| kind_of(c).restores() && names.contains(c))
            .collect();
        // nothing this app restores (no collections, or only ones that stay here or aren't restored): no restore,
        // so a first join says "Nothing to bring back yet", not that your old phone's things couldn't come back
        let result = if restoring.is_empty() {
            Ok(Restored::default())
        } else {
            client.restore_keeping(restore.as_ref()).map(|(r, f)| {
                fetched = f;
                r
            })
        };
        match result {
            Ok(r) => {
                out.restored = r;
                if r.failed > 0 {
                    out.restore_problem = Some(restore_words(&format!(
                        "{} {} couldn't come back yet.",
                        r.failed,
                        if r.failed == 1 { "thing" } else { "things" }
                    )));
                }
            }
            // the server can't be reached: nothing else can run either
            Err(e) if e.code == "unreachable" || e.code == "removed" || e.code == "replaced" => {
                return Err(e)
            }
            Err(e) => {
                out.restore_problem = Some(restore_words(&e.message));
                held = restoring;
            }
        }
    }

    // 2. records made before joining get their ids first
    engine.ready(app.rekey_due(), || app.rekey())?;
    app.before_push()?;

    let device = client.device_id();
    let first_done = SyncState::read(&app.dir()).first_pull_done(device.as_deref());
    // the join-progress hook (Plenty Core 0.35.4): a first pull says it's getting things from its start, so the
    // Plenty Connect app's "Getting your things" counts this app in at once
    let dir = app.dir();
    if !first_done {
        SyncState::update(&dir, |s| {
            if s.getting.is_none_or(|g| g.done) {
                s.getting = Some(crate::state::Getting::default());
            }
        });
    }
    // Things go before the pull; Single after this install's first pull; Merged only after each pull, merged
    let sends_before_pull = |c: &str| match kind_of(c) {
        Kind::Things => true,
        Kind::Single { .. } => first_done,
        Kind::Merged { .. } | Kind::Local => false,
    };
    let now_list: Vec<String> = names
        .iter()
        .filter(|c| !held.contains(*c) && sends_before_pull(c.as_str()))
        .cloned()
        .collect();
    engine.push_these(&now_list, &mut out.report)?;

    // 3. what's new, each by its kind
    let source = app.source();
    let mut mine: BTreeMap<(String, String), Pending> = BTreeMap::new();
    for c in &names {
        if matches!(kind_of(c), Kind::Single { .. } | Kind::Merged { .. }) {
            for p in source.pending(c).map_err(SyncError::store)? {
                mine.insert((p.change.c.clone(), p.change.id.clone()), p);
            }
        }
    }
    let mut again: Vec<Pending> = Vec::new();
    let mut brought = 0usize;
    // the restore's records applied here, and how many there are in all when nothing else comes (Plenty Core 0.34.7)
    let direct = std::cell::Cell::new(0usize);
    let direct_of: std::cell::Cell<Option<usize>> = std::cell::Cell::new(None);
    // removed on this phone only (Plenty Core 0.34.6): never brought down again; the server's own delete still is
    let removed_here = crate::removed_here::all(client, &names);
    let mut gone_here: Vec<(String, String)> = Vec::new();
    let mut apply = |r: &Record| -> Result<(), SyncError> {
        brought += 1;
        if brought.is_multiple_of(PROGRESS_EVERY) {
            // "N of M": M is the server's count from the engine's pages, after what the restore brought down
            let (seen, of) = engine.so_far();
            let n = direct.get() + seen;
            let of = of.map(|m| m + direct.get()).or(direct_of.get());
            let of = of.map(|m| m.max(n));
            app.progress_of(n, of);
            // and keeps how far it's got, for the family door's `state` (the join-progress hook)
            if !first_done {
                SyncState::update(&dir, |s| {
                    s.getting = Some(crate::state::Getting {
                        so_far: n,
                        of,
                        done: false,
                    });
                });
            }
        }
        if removed_here
            .get(&r.c)
            .is_some_and(|ids| ids.contains(&r.id))
        {
            if !r.deleted {
                return Ok(());
            }
            gone_here.push((r.c.clone(), r.id.clone()));
        }
        let waiting = mine.get(&(r.c.clone(), r.id.clone()));
        let theirs_wins =
            |data: serde_json::Value| -> Result<Option<serde_json::Value>, SyncError> {
                let mut taken = r.clone();
                taken.data = data.clone();
                source.take(&taken).map_err(SyncError::store)?;
                Ok((data != r.data).then_some(data))
            };
        let send_back = match (kind_of(&r.c), waiting) {
            (Kind::Local, _) => None,
            (Kind::Single { merge }, Some(p)) if !first_done => {
                let merged = match (merge, &p.change.data) {
                    (Some(m), Some(my)) => m(my, &r.data),
                    _ => r.data.clone(),
                };
                theirs_wins(merged)?
            }
            (Kind::Merged { item_id }, Some(p)) if !r.deleted => {
                let my = p.change.data.clone().unwrap_or(serde_json::Value::Null);
                theirs_wins(merge_sets(&my, &r.data, item_id))?
            }
            _ => {
                source.apply(r).map_err(SyncError::store)?;
                None
            }
        };
        if let Some(data) = send_back {
            let mut change =
                waiting
                    .map(|p| p.change.clone())
                    .unwrap_or_else(|| plenty_model::record::Change {
                        c: r.c.clone(),
                        id: r.id.clone(),
                        base: None,
                        share: None,
                        deleted: false,
                        data: None,
                        owner: None,
                        other: serde_json::Map::new(),
                    });
            change.base = Some(r.rev);
            change.data = Some(data);
            change.deleted = false;
            again.push(Pending { change, mark: 0 });
        }
        Ok(())
    };
    // a first pull straight after a restore starts from what the restore brought down (Plenty Core 0.34.6): a new
    // phone's things came down twice before, once to look through and once to keep
    if let Some(f) = fetched {
        let fits = f.complete && f.collections.iter().all(|c| names.contains(c));
        if fits && engine.pull_mark(&names)? == 0 {
            let rest: Vec<String> = names
                .iter()
                .filter(|c| !f.collections.contains(c))
                .cloned()
                .collect();
            if rest.is_empty() {
                direct_of.set(Some(f.records.len()));
            }
            // a delete made from Plenty Connect only: the copy here is kept, never sent again (Plenty Core 0.34.7)
            let mut found = crate::kept_here::Found::default();
            for r in &f.records {
                direct.set(direct.get() + 1);
                if found.note(r) {
                    continue;
                }
                apply(r)?;
                out.report.received += 1;
            }
            found.save(client)?;
            let mut mark = f.until;
            if !rest.is_empty() {
                let (until, any, complete) =
                    engine.pull_pages(&rest, 0, &mut out.report, &mut apply)?;
                // nothing there yet: anything of theirs from now on comes after the restore's mark anyway
                if any || !complete {
                    mark = mark.min(until);
                }
            }
            engine.set_pull_mark(&names, mark)?;
        }
    }
    engine.pull_these(&names, &mut out.report, &mut apply)?;
    if !gone_here.is_empty() {
        crate::removed_here::gone(client, &gone_here)?;
    }
    if !again.is_empty() {
        let prefix = client.prefix().ok_or_else(SyncError::not_joined)?;
        engine.send_all(&again, &prefix, &mut out.report)?;
    }
    out.first_pull_done = true;

    // 4. after the pull, what Single (after the first pull) and Merged collections still have waiting goes up
    let later: Vec<String> = names
        .iter()
        .filter(|c| {
            !held.contains(*c)
                && !now_list.contains(*c)
                && matches!(
                    kind_of(c.as_str()),
                    Kind::Single { .. } | Kind::Merged { .. }
                )
        })
        .cloned()
        .collect();
    engine.push_these(&later, &mut out.report)?;
    app.after_pull(&out.report)?;
    out.waiting = app.waiting();
    Ok(out)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;
    use crate::fake::{client, FakeServer, MemSource, TestClock};
    use serde_json::json;
    use std::sync::Arc;

    struct App {
        client: Client,
        source: MemSource,
        cols: Vec<Collection>,
        dir: tempfile::TempDir,
        /// What the round told `progress_of`.
        heard: std::sync::Mutex<Vec<(usize, Option<usize>)>>,
    }

    impl SyncApp for App {
        fn collections(&self) -> Vec<Collection> {
            self.cols.clone()
        }
        fn source(&self) -> &dyn SyncSource {
            &self.source
        }
        fn restore(&self) -> Box<dyn RestoreApp + '_> {
            Box::new(
                self.source
                    .restore_for(&self.client.prefix().unwrap_or_default()),
            )
        }
        fn client(&self) -> &Client {
            &self.client
        }
        fn dir(&self) -> PathBuf {
            self.dir.path().to_path_buf()
        }
        fn progress_of(&self, brought_down: usize, of: Option<usize>) {
            self.heard.lock().unwrap().push((brought_down, of));
        }
    }

    fn app(server: &Arc<FakeServer>, phone: &str, cols: Vec<Collection>) -> App {
        let names: Vec<&str> = cols
            .iter()
            .filter(|c| c.kind.syncs())
            .map(|c| c.name)
            .collect();
        App {
            client: client(server, "notes", phone, Arc::new(TestClock::default())),
            source: MemSource::new(&names),
            cols,
            dir: tempfile::tempdir().unwrap(),
            heard: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn joined(server: &Arc<FakeServer>, phone: &str, cols: Vec<Collection>) -> App {
        let a = app(server, phone, cols);
        a.client.join(&server.invite(), "Pixel 9a", None).unwrap();
        a.client.hello().unwrap();
        a
    }

    /// An app with something waiting (Talk's "2 texts from Plenty Connect are waiting.").
    struct Waits(App);

    impl SyncApp for Waits {
        fn collections(&self) -> Vec<Collection> {
            self.0.collections()
        }
        fn source(&self) -> &dyn SyncSource {
            self.0.source()
        }
        fn restore(&self) -> Box<dyn RestoreApp + '_> {
            self.0.restore()
        }
        fn client(&self) -> &Client {
            self.0.client()
        }
        fn dir(&self) -> PathBuf {
            self.0.dir()
        }
        fn waiting(&self) -> Option<String> {
            Some("2 texts from Plenty Connect are waiting.".into())
        }
    }

    #[test]
    fn a_watcher_that_draws_the_page_again_settles_after_one_pass() {
        // Talk's Settings › Plenty Connect (Plenty Core 0.34.9): its watcher draws the page, which asks what's
        // waiting; that told the watchers again, without end
        thread_local! {
            static APP: std::cell::RefCell<Option<std::rc::Rc<Waits>>> = const { std::cell::RefCell::new(None) };
            static PASSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        let server = FakeServer::new("Declan");
        let a = std::rc::Rc::new(Waits(app(&server, "pixel", notes())));
        let dir = a.dir();
        APP.with(|k| *k.borrow_mut() = Some(a.clone()));
        let mine = dir.clone();
        crate::state::watch(Box::new(move |at, _| {
            if at != mine.as_path() {
                return;
            }
            PASSES.with(|p| p.set(p.get() + 1));
            if let Some(a) = APP.with(|k| k.borrow().clone()) {
                // what drawing the page does
                keep_waiting(a.as_ref());
                refresh_waiting(a.as_ref());
            }
        }));
        refresh_waiting(a.as_ref());
        assert_eq!(
            PASSES.with(std::cell::Cell::get),
            1,
            "told once, as the words changed"
        );
        refresh_waiting(a.as_ref());
        assert_eq!(
            keep_waiting(a.as_ref()).as_deref(),
            Some("2 texts from Plenty Connect are waiting.")
        );
        assert_eq!(
            PASSES.with(std::cell::Cell::get),
            1,
            "the same words tell nobody"
        );
        APP.with(|k| *k.borrow_mut() = None);
    }

    fn notes() -> Vec<Collection> {
        vec![Collection::things("notes")]
    }

    #[test]
    fn things_come_back_on_a_fresh_install_under_its_own_name() {
        let server = FakeServer::new("Declan");
        let old = joined(&server, "pixel", notes());
        let p = old.client.prefix().unwrap();
        old.source.put(
            "notes",
            &format!("{p}1"),
            json!({"title": "From your old phone"}),
        );
        old.source
            .put("notes", &format!("{p}2"), json!({"title": "Shopping"}));
        let o = run(&old, Why::SyncNow).unwrap();
        assert_eq!(o.report.sent, 2);
        // the app is removed on the server and installed again
        server.remove(&old.client.device_id().unwrap(), false);
        let new = joined(&server, "pixel", notes());
        let o = run(&new, Why::Joined).unwrap();
        assert_eq!(o.restored.restored, 2, "{o:?}");
        let q = new.client.prefix().unwrap();
        let mut titles: Vec<String> = new
            .source
            .all("notes")
            .into_iter()
            .filter(|(id, _)| id.starts_with(&q))
            .map(|(_, d)| d["title"].as_str().unwrap().to_string())
            .collect();
        titles.sort();
        assert_eq!(titles, ["From your old phone", "Shopping"]);
        // and they're this install's on the server now
        assert!(server
            .records("notes")
            .iter()
            .all(|(id, _)| id.starts_with(&q)));
        let s = SyncState::read(new.dir.path());
        assert_eq!(s.last.unwrap().brought_down(), 2 + o.report.received);
        assert!(s.problem.is_none() && !s.syncing);
    }

    #[test]
    fn a_new_phone_brings_things_down_once() {
        // Declan's new phone (24 Dec 2026), with the old one still joined: nothing to move, and every record came
        // down twice, once for the restore to look through and again for the pull
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        let pa = a.client.prefix().unwrap();
        for i in 0..5 {
            a.source.put(
                "notes",
                &format!("{pa}{i}"),
                json!({"title": format!("Note {i}")}),
            );
        }
        run(&a, Why::SyncNow).unwrap();
        let b = joined(&server, "tablet", notes());
        let before = server.sent_down();
        let o = run(&b, Why::Joined).unwrap();
        assert_eq!(server.sent_down() - before, 5, "{o:?}");
        assert_eq!(o.report.received, 5);
        assert_eq!(b.source.all("notes").len(), 5);
        // the next round starts after them
        let before = server.sent_down();
        run(&b, Why::SyncNow).unwrap();
        assert_eq!(server.sent_down(), before);
    }

    #[test]
    fn a_first_pull_after_a_restore_still_brings_the_other_collections() {
        let server = FakeServer::new("Declan");
        let cols = vec![Collection::things("notes"), Collection::things("folders")];
        let a = joined(&server, "pixel", cols.clone());
        let pa = a.client.prefix().unwrap();
        a.source
            .put("notes", &format!("{pa}1"), json!({"title": "Bins"}));
        a.source
            .put("folders", &format!("{pa}2"), json!({"name": "Home"}));
        run(&a, Why::SyncNow).unwrap();
        let b = joined(&server, "tablet", cols);
        let o = run(&b, Why::Joined).unwrap();
        assert_eq!(o.report.received, 2, "{o:?}");
        assert_eq!(b.source.all("notes").len(), 1);
        assert_eq!(b.source.all("folders").len(), 1);
    }

    #[test]
    fn a_delete_on_one_device_is_gone_on_the_other() {
        // Declan, 26 Dec 2026: it's all one big sync; a delete reaches every device (the Standard 5.0.0 §6.7b point 4)
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        let b = joined(&server, "tablet", notes());
        let pa = a.client.prefix().unwrap();
        let id = format!("{pa}1");
        a.source.put("notes", &id, json!({"title": "Bins"}));
        run(&a, Why::SyncNow).unwrap();
        run(&b, Why::SyncNow).unwrap();
        assert!(b.source.all("notes").iter().any(|(i, _)| *i == id));
        // deleted on the tablet, not where it was made: it goes from the server and the pixel too
        b.source.delete("notes", &id);
        run(&b, Why::SyncNow).unwrap();
        run(&a, Why::SyncNow).unwrap();
        assert!(server.records("notes").iter().all(|(i, _)| *i != id));
        assert!(a.source.all("notes").iter().all(|(i, _)| *i != id));
    }

    #[test]
    fn a_thing_removed_here_by_an_older_version_stays_away_until_brought_back() {
        // Plenty Core 0.34.6 to 0.34.8 kept a delete on the phone; what it kept away stays away after 0.34.9
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        let b = joined(&server, "tablet", notes());
        let pa = a.client.prefix().unwrap();
        a.source
            .put("notes", &format!("{pa}1"), json!({"title": "Bins"}));
        run(&a, Why::SyncNow).unwrap();
        run(&b, Why::SyncNow).unwrap();
        let id = format!("{pa}1");
        // b takes it off itself only
        crate::removed_here::remove_here(&b.client, "notes", std::slice::from_ref(&id)).unwrap();
        b.source.forget("notes", &id);
        // a changes it: b still doesn't bring it down, and the server still has it
        a.source
            .put("notes", &id, json!({"title": "Bins on Tuesday"}));
        run(&a, Why::SyncNow).unwrap();
        run(&b, Why::SyncNow).unwrap();
        assert!(b.source.get("notes", &id).is_none());
        assert!(server.records("notes").iter().any(|(i, _)| *i == id));
        // brought back: the next round brings it down
        assert!(crate::removed_here::bring_back(&b, "notes", std::slice::from_ref(&id)).unwrap());
        run(&b, Why::SyncNow).unwrap();
        assert_eq!(
            b.source.get("notes", &id).unwrap()["title"],
            "Bins on Tuesday"
        );
        assert!(!crate::removed_here::has(&b.client, "notes", &id));
    }

    #[test]
    fn another_live_installs_things_are_applied_and_editable() {
        // Notes' case: two phones of one person stay in step
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        let b = joined(&server, "tablet", notes());
        let pa = a.client.prefix().unwrap();
        a.source
            .put("notes", &format!("{pa}1"), json!({"title": "Bins"}));
        run(&a, Why::SyncNow).unwrap();
        run(&b, Why::SyncNow).unwrap();
        assert_eq!(
            b.source.get("notes", &format!("{pa}1")).unwrap()["title"],
            "Bins"
        );
        // b edits it, a sees the edit
        b.source.put(
            "notes",
            &format!("{pa}1"),
            json!({"title": "Bins on Tuesday"}),
        );
        run(&b, Why::SyncNow).unwrap();
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(
            a.source.get("notes", &format!("{pa}1")).unwrap()["title"],
            "Bins on Tuesday"
        );
    }

    #[test]
    fn a_single_record_never_goes_up_over_the_servers_before_the_first_pull() {
        // Weather's case: the server keeps three places; a new phone adds one before its first pull
        let server = FakeServer::new("Declan");
        server.put(
            "weather",
            "p_1.places",
            json!({"places": [{"id": "syd"}, {"id": "mel"}, {"id": "bne"}]}),
        );
        let cols = vec![Collection::single("weather")];
        let a = joined(&server, "pixel", cols);
        a.source
            .put("weather", "p_1.places", json!({"places": [{"id": "drw"}]}));
        let o = run(&a, Why::Joined).unwrap();
        assert!(o.first_pull_done);
        // the server's copy won on the phone, and the server still has its three
        assert_eq!(
            a.source.get("weather", "p_1.places").unwrap()["places"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            server.records("weather")[0].1["places"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        // after the first pull, a change goes up as usual
        a.source
            .put("weather", "p_1.places", json!({"places": [{"id": "syd"}]}));
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(
            server.records("weather")[0].1["places"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn a_single_record_new_here_goes_up_after_the_first_pull() {
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", vec![Collection::single("settings")]);
        a.source
            .put("settings", "p_1.copy", json!({"theme": "dark"}));
        let o = run(&a, Why::Joined).unwrap();
        assert_eq!(o.report.sent, 1);
        assert_eq!(server.records("settings").len(), 1);
    }

    #[test]
    fn merged_sets_merge_by_id_and_a_delete_survives() {
        let server = FakeServer::new("Declan");
        server.put(
            "plan",
            "p_1.plan",
            json!({"items": [{"id": "mon"}, {"id": "tue", "deleted": true}]}),
        );
        let a = joined(&server, "pixel", vec![Collection::merged("plan", "id")]);
        a.source.put(
            "plan",
            "p_1.plan",
            json!({"items": [{"id": "tue"}, {"id": "wed"}]}),
        );
        run(&a, Why::Joined).unwrap();
        let kept = &server.records("plan")[0].1;
        let items = kept["items"].as_array().unwrap();
        assert_eq!(items.len(), 3, "{kept}");
        let tue = items.iter().find(|i| i["id"] == "tue").unwrap();
        assert_eq!(tue["deleted"], true);
        assert_eq!(a.source.get("plan", "p_1.plan").unwrap(), *kept);
    }

    #[test]
    fn local_collections_never_leave() {
        let server = FakeServer::new("Declan");
        let a = joined(
            &server,
            "pixel",
            vec![Collection::things("notes"), Collection::local("sounds")],
        );
        a.source.put("sounds", "x", json!({"file": "bell"}));
        run(&a, Why::SyncNow).unwrap();
        assert!(server.records("sounds").is_empty());
        assert_eq!(a.source.waiting("sounds"), 1);
    }

    #[test]
    fn refused_records_are_reported_in_words_and_never_synced_quietly() {
        let server = FakeServer::new("Declan");
        server
            .refuse_big
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let a = joined(&server, "pixel", notes());
        let p = a.client.prefix().unwrap();
        a.source.put(
            "notes",
            &format!("{p}1"),
            json!({"title": "Huge", "tooBig": true}),
        );
        let o = run(&a, Why::SyncNow).unwrap();
        assert_eq!(o.report.failed, 1);
        let s = SyncState::read(a.dir.path());
        assert_eq!(s.refused.len(), 1);
        assert!(s.refused[0].contains("too big"), "{:?}", s.refused);
        assert_eq!(
            a.source.waiting("notes"),
            1,
            "still waiting, for the next round"
        );
    }

    #[test]
    fn a_server_that_cant_be_reached_is_said_with_its_address() {
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        server.down.store(true, std::sync::atomic::Ordering::SeqCst);
        let e = run(&a, Why::Scheduled).unwrap_err();
        assert_eq!(e.code, "unreachable");
        let s = SyncState::read(a.dir.path());
        assert!(!s.syncing);
        assert!(s.problem.unwrap().contains("192.168.1.2:8787"));
        assert!(s.last_try >= s.last_ok);
    }

    #[test]
    fn not_joined_says_so_and_one_round_at_a_time() {
        let server = FakeServer::new("Declan");
        let a = app(&server, "pixel", notes());
        assert_eq!(run(&a, Why::SyncNow).unwrap_err().code, "not-joined");
        let a = joined(&server, "pixel", notes());
        let held = crate::state::begin(a.dir.path()).unwrap();
        assert_eq!(run(&a, Why::SyncNow).unwrap_err().code, "busy");
        drop(held);
        assert!(run(&a, Why::SyncNow).is_ok());
    }

    #[test]
    fn every_pull_asks_for_totals_and_for_deletes_kept_here() {
        // Plenty Connect 0.35.5: `totals=1` for "N of M", `kept=1` for deletes made from Plenty Connect only
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        run(&a, Why::SyncNow).unwrap();
        let fetches = server.fetches();
        assert!(!fetches.is_empty());
        let asks = |p: &String| p.contains("&totals=1") && p.contains("&kept=1");
        assert!(fetches.iter().all(asks), "{fetches:?}");
    }

    #[test]
    fn a_long_first_pull_says_how_many_of_how_many() {
        // 450 of another phone's notes: the round tells the app 200 and 400 of 450 (the Getting page's line)
        let server = FakeServer::new("Declan");
        for i in 0..450 {
            server.put("notes", &format!("other.{i}"), json!({ "n": i }));
        }
        let a = joined(&server, "pixel", notes());
        let o = run(&a, Why::Joined).unwrap();
        assert_eq!(a.source.all("notes").len(), 450, "{o:?}");
        let heard = a.heard.lock().unwrap().clone();
        assert_eq!(heard, [(200, Some(450)), (400, Some(450))]);
    }

    #[test]
    fn the_first_pull_keeps_how_far_it_has_got_for_the_door() {
        // the join-progress hook (Plenty Core 0.35.4): the kept state says how far the first pull has got, and once
        // it's done, what came down; a later round leaves it as it is
        let server = FakeServer::new("Declan");
        for i in 0..450 {
            server.put("notes", &format!("other.{i}"), json!({ "n": i }));
        }
        let a = joined(&server, "pixel", notes());
        assert_eq!(
            SyncState::read(&a.dir()).getting,
            None,
            "not before the first round"
        );
        run(&a, Why::Joined).unwrap();
        let done = crate::state::Getting {
            so_far: 450,
            of: Some(450),
            done: true,
        };
        assert_eq!(SyncState::read(&a.dir()).getting, Some(done));
        server.put("notes", "other.new", json!({ "n": 451 }));
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(SyncState::read(&a.dir()).getting, Some(done));
    }

    #[test]
    fn a_delete_from_plenty_connect_only_keeps_the_copy_here() {
        // the web page's "From Plenty Connect only" (Plenty Connect 0.35.5): the phone keeps its copy, never takes
        // the delete's rev, never sends it again; put back on the server, it syncs as before
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        let id = format!("{}1", a.client.prefix().unwrap());
        a.source.put("notes", &id, json!({ "title": "Keep me" }));
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(server.sends_of(&id), 1);
        server.delete_here_only("notes", &id);
        let o = run(&a, Why::SyncNow).unwrap();
        assert_eq!(o.report.received, 0, "{o:?}");
        let kept = a.source.get("notes", &id);
        assert_eq!(kept, Some(json!({ "title": "Keep me" })));
        assert_eq!(a.source.all("notes").len(), 1);
        assert!(crate::kept_here::has(&a.client, "notes", &id));
        // an edit here goes on the server's rev from before the delete (1), and is never sent
        a.source
            .put("notes", &id, json!({ "title": "Changed here" }));
        let base = a.source.pending("notes").unwrap()[0].change.base;
        assert_eq!(base, Some(1));
        run(&a, Why::SyncNow).unwrap();
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(server.sends_of(&id), 1);
        assert!(server.records("notes").is_empty());
        // put back on the server: it comes down, goes off the list, and the edit here goes up next round
        server.put("notes", &id, json!({ "title": "Put back" }));
        run(&a, Why::SyncNow).unwrap();
        assert!(!crate::kept_here::has(&a.client, "notes", &id));
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(server.sends_of(&id), 2);
        let want = [(id, json!({ "title": "Changed here" }))];
        assert_eq!(server.records("notes"), want);
    }

    #[test]
    fn a_send_the_server_dropped_is_never_sent_again() {
        // changed here before the delete from Plenty Connect only came down: the server takes it (`dropped: true`)
        // and stores nothing, and the phone keeps it from then on
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        let id = format!("{}1", a.client.prefix().unwrap());
        a.source.put("notes", &id, json!({ "title": "Mine" }));
        run(&a, Why::SyncNow).unwrap();
        server.delete_here_only("notes", &id);
        a.source.put("notes", &id, json!({ "title": "Changed" }));
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(server.sends_of(&id), 2);
        assert!(server.records("notes").is_empty());
        assert!(crate::kept_here::has(&a.client, "notes", &id));
        a.source.put("notes", &id, json!({ "title": "Again" }));
        run(&a, Why::SyncNow).unwrap();
        assert_eq!(server.sends_of(&id), 2);
        let here = a.source.get("notes", &id);
        assert_eq!(here, Some(json!({ "title": "Again" })));
    }

    #[test]
    fn the_sync_paths_are_refused_outside_the_round() {
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        for (m, p) in [
            ("POST", "/api/v1/sync"),
            ("GET", "/api/v1/sync?c=notes&since=0"),
            ("GET", "/api/v1/changes"),
        ] {
            assert_eq!(
                a.client.call(m, p, None).unwrap_err().code,
                "use-round",
                "{p}"
            );
        }
        assert!(a
            .client
            .call("GET", "/api/v1/hello?app=notes", None)
            .is_ok());
    }

    #[test]
    fn an_app_with_nothing_to_sync_asks_the_server_for_nothing() {
        // a first join of an app whose kinds list holds no collections (Talk's helper, on the Pixel 3a): the server
        // refuses an empty list, so the round must not ask, and nothing is said about an old phone
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", Vec::new());
        let o = run(&a, Why::Joined).unwrap();
        assert_eq!(o.restore_problem, None, "{o:?}");
        assert_eq!(o.restored.restored, 0);
        assert_eq!(o.report.sent, 0);
        let s = SyncState::read(a.dir.path());
        assert_eq!(s.restore_problem, None);
        // and again on the schedule
        let o = run(&a, Why::Scheduled).unwrap();
        assert_eq!(o.restore_problem, None);

        // an app whose restore names a collection its kinds list doesn't hold: still nothing asked
        struct Unlisted(App);
        impl SyncApp for Unlisted {
            fn collections(&self) -> Vec<Collection> {
                Vec::new()
            }
            fn source(&self) -> &dyn SyncSource {
                &self.0.source
            }
            fn restore(&self) -> Box<dyn RestoreApp + '_> {
                Box::new(Failing)
            }
            fn client(&self) -> &Client {
                &self.0.client
            }
            fn dir(&self) -> PathBuf {
                self.0.dir()
            }
        }
        let b = Unlisted(joined(&server, "tablet", Vec::new()));
        let o = run(&b, Why::Joined).unwrap();
        assert_eq!(o.restore_problem, None, "{o:?}");
        assert_eq!(o.restored.failed, 0);
    }

    #[test]
    fn a_removed_phone_hears_removed() {
        let server = FakeServer::new("Declan");
        let a = joined(&server, "pixel", notes());
        server.remove(&a.client.device_id().unwrap(), true);
        let e = run(&a, Why::Scheduled).unwrap_err();
        assert_eq!(e.code, "removed");
    }

    struct Failing;
    impl RestoreApp for Failing {
        fn restore_collections(&self) -> Vec<String> {
            vec!["notes".into()]
        }
        fn is_here(&self, _r: &Record, _l: &str) -> bool {
            false
        }
        fn restore(&self, _r: &Record) -> Option<String> {
            None
        }
        fn moved(&self, _c: &str, _id: &str, _rev: i64) {}
        fn discard(&self, _r: &Record, _l: &str) {}
    }

    #[test]
    fn a_failed_restore_is_said_and_tried_again_while_the_pull_runs() {
        let server = FakeServer::new("Declan");
        let old = joined(&server, "pixel", notes());
        let p = old.client.prefix().unwrap();
        old.source
            .put("notes", &format!("{p}1"), json!({"title": "Old"}));
        run(&old, Why::SyncNow).unwrap();
        server.remove(&old.client.device_id().unwrap(), false);

        struct Broken(App);
        impl SyncApp for Broken {
            fn collections(&self) -> Vec<Collection> {
                self.0.collections()
            }
            fn source(&self) -> &dyn SyncSource {
                &self.0.source
            }
            fn restore(&self) -> Box<dyn RestoreApp + '_> {
                Box::new(Failing)
            }
            fn client(&self) -> &Client {
                &self.0.client
            }
            fn dir(&self) -> PathBuf {
                self.0.dir()
            }
        }
        let new = Broken(joined(&server, "pixel", notes()));
        let o = run(&new, Why::Joined).unwrap();
        assert_eq!(o.restored.failed, 1);
        let s = SyncState::read(new.0.dir.path());
        assert!(s
            .restore_problem
            .unwrap()
            .contains("Trying again next sync"));
        // the pull still ran: the old phone's note is on screen
        assert_eq!(new.0.source.all("notes").len(), 1);
    }
}
