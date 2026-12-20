//! The round on Android (Plenty Core 0.34.0, plans 1.1 and 1.6): the app hands Core its
//! [`plenty_sync::round::SyncApp`] once, and Core runs every round for it. The repeat is one WorkManager periodic
//! job, [`plenty_sync::schedule::JOB`], every 15 minutes unless the person chose otherwise (kept in Core's state
//! file, per phone); the first round after joining, Sync now and the door's sync run on a thread at once, never as a
//! one-off job Android runs when it likes (SYNC-04).
//!
//! The app's part, in its hooks and at start:
//!
//! ```ignore
//! plenty_shell::app_hooks! { background: jobs::run, door: plenty_shell::family::core_door, notification: notes::tap,
//!     sync: sync_app }   // fn sync_app(phone: &Phone) -> Option<Arc<dyn SyncApp>>
//! // at start, with the app's screen:
//! plenty_shell::sync_job::register(app.clone());
//! plenty_shell::sync_job::ensure(phone);
//! ```

use std::sync::{Arc, OnceLock, RwLock};

use plenty_sync::family::Started;
pub use plenty_sync::round::{SyncApp, Why};

use crate::background::{cancel, schedule, When};
use crate::phone::Phone;

extern "Rust" {
    /// The app's data for the round, made from the phone (its `sync:` hook in [`crate::app_hooks!`]), or `None` for
    /// an app that doesn't sync. Called when the app's screen didn't register one (a background job, another app
    /// asking through the door).
    fn plenty_sync_app(phone: &Phone) -> Option<Arc<dyn SyncApp>>;
}

fn registered() -> &'static RwLock<Option<Arc<dyn SyncApp>>> {
    static APP: OnceLock<RwLock<Option<Arc<dyn SyncApp>>>> = OnceLock::new();
    APP.get_or_init(|| RwLock::new(None))
}

/// The app's `sync:` hook for an app that doesn't sync.
pub fn none(_phone: &Phone) -> Option<Arc<dyn SyncApp>> {
    None
}

/// Hands Core the app's data, once at start (the screen, the job and the door then share one copy).
pub fn register(app: Arc<dyn SyncApp>) {
    if let Ok(mut a) = registered().write() {
        *a = Some(app);
    }
}

/// The app's data: the one registered, else made from the phone by the app's hook (kept for the process after).
pub fn app(phone: &Phone) -> Option<Arc<dyn SyncApp>> {
    if let Some(a) = registered().read().ok().and_then(|a| a.clone()) {
        return Some(a);
    }
    // SAFETY (reviewed, docs/SHELL.md "The app's hooks"): app_hooks! defines this function with exactly this
    // signature in every app.
    #[allow(unsafe_code)]
    let made = unsafe { plenty_sync_app(phone) }?;
    register(made.clone());
    Some(made)
}

/// Schedules the repeat from the kept choice (the family's 15 minutes by default), or stops it when the app isn't
/// joined. The join runner and the app's start call it.
pub fn ensure(phone: &Phone) -> Result<(), String> {
    let Some(a) = app(phone) else {
        return Ok(());
    };
    if !a.client().is_joined() {
        return cancel(phone, plenty_sync::schedule::JOB);
    }
    let every = plenty_sync::schedule::minutes(&a.dir());
    schedule(phone, plenty_sync::schedule::JOB, When::every(every), true)
}

/// How often the repeat runs, in minutes.
pub fn minutes(phone: &Phone) -> i64 {
    app(phone)
        .map(|a| plenty_sync::schedule::minutes(&a.dir()))
        .unwrap_or(plenty_sync::schedule::DEFAULT_SYNC_MINUTES)
}

/// Keeps a new choice (Settings' "How often", the door's `interval`) and schedules the repeat again.
pub fn set_minutes(phone: &Phone, minutes: i64) -> i64 {
    let Some(a) = app(phone) else {
        return plenty_sync::schedule::chosen(minutes);
    };
    let m = plenty_sync::schedule::set_minutes(&a.dir(), minutes);
    let _ = ensure(phone);
    m
}

/// Moves the app's own old choice into Core, once (`old_default`: the app's own default then, which wasn't a
/// choice: Notes' and Voice Recorder's 60 become 15).
pub fn adopt(phone: &Phone, old: Option<i64>, old_default: i64) -> i64 {
    let Some(a) = app(phone) else {
        return plenty_sync::schedule::DEFAULT_SYNC_MINUTES;
    };
    let m = plenty_sync::schedule::adopt_once(&a.dir(), old, old_default);
    let _ = ensure(phone);
    m
}

/// Starts a round on a thread now (Sync now, Resync, the app opened); returns once the state says syncing.
pub fn run_now(phone: &Phone, why: Why) -> Started {
    let Some(a) = app(phone) else {
        return Started::Already;
    };
    let p = phone.without_screen().ok().map(Arc::new);
    plenty_sync::door::CoreDoor::start(
        &a,
        why,
        Arc::new(move |line: &str| {
            if let Some(p) = &p {
                p.log(line);
            }
        }),
    )
}

/// The background repeat (the shell's `PlentyWorker` with [`plenty_sync::schedule::JOB`]): one round, on
/// WorkManager's own thread. True when it ran (a problem is kept in the state; WorkManager doesn't retry).
pub fn run_job(phone: &Phone) -> bool {
    let Some(a) = app(phone) else {
        phone.log("sync job: this app doesn't sync");
        return true;
    };
    match plenty_sync::round::run(a.as_ref(), Why::Scheduled) {
        Ok(o) => phone.log(&format!(
            "sync job: sent {}, brought down {}, refused {}",
            o.report.sent + o.report.deleted,
            o.counts().brought_down(),
            o.report.failed
        )),
        Err(e) => phone.log(&format!("sync job: stopped, {}", e.code)),
    }
    true
}
