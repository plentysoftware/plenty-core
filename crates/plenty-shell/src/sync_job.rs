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

use crate::background::{cancel, schedule_needing, Needs, When};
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
///
/// Plenty Core 0.35.0: the repeat follows Only on Wi-Fi and Only while charging (C13, both off by default), and
/// instant sync is registered with the phone's push app, or stopped (C1, [`crate::push`]); Settings › Plenty
/// Connect's switches for both are answered by Core from here on.
pub fn ensure(phone: &Phone) -> Result<(), String> {
    let Some(a) = app(phone) else {
        return Ok(());
    };
    answer_switches(phone);
    let instant = crate::push::start(phone, &a);
    show_settings(&a, Some(instant));
    if !a.client().is_joined() {
        return cancel(phone, plenty_sync::schedule::JOB);
    }
    let dir = a.dir();
    let every = plenty_sync::schedule::minutes(&dir);
    schedule_needing(
        phone,
        plenty_sync::schedule::JOB,
        When::every(every),
        needs(&dir),
    )
}

/// The repeat's and a ping's needs: a connection, and Wi-Fi or charging when the person chose them.
fn needs(dir: &std::path::Path) -> Needs {
    let n = plenty_sync::schedule::needs(dir);
    Needs {
        network: true,
        wifi: n.wifi_only,
        charging: n.charging_only,
    }
}

/// What Settings › Plenty Connect's Instant sync, Only on Wi-Fi and Only while charging rows show
/// ([`plenty_ui::sync_needs`]).
fn show_settings(a: &Arc<dyn SyncApp>, instant: Option<plenty_sync::push::Instant>) {
    let dir = a.dir();
    let before = plenty_ui::sync_needs::get();
    plenty_ui::sync_needs::set(plenty_ui::sync_needs::SyncExtras {
        instant_on: plenty_sync::push::PushState::read(&dir).on,
        instant: instant.or(before.and_then(|b| b.instant)),
        needs: plenty_sync::schedule::needs(&dir),
    });
}

/// Draws Settings' instant sync line again from what's kept (after the push app or the server answered).
pub fn refresh_settings(phone: &Phone) {
    let Some(a) = app(phone) else {
        return;
    };
    let dir = a.dir();
    let c = a.client();
    let instant = plenty_sync::push::status(
        &plenty_sync::push::PushState::read(&dir),
        crate::push::distributors(phone).len(),
        c.is_joined(),
        c.heard_feature(plenty_sync::push::FEATURE),
    );
    show_settings(&a, Some(instant));
}

/// Core answers the Instant sync, Only on Wi-Fi and Only while charging switches (once per process).
fn answer_switches(phone: &Phone) {
    static SET: OnceLock<()> = OnceLock::new();
    if SET.get().is_some() {
        return;
    }
    let Ok(p) = phone.without_screen() else {
        return;
    };
    let _ = SET.set(());
    plenty_ui::sync_needs::set_hook(move |key, on| switched(&p, key, on));
}

/// One of the switches changed.
pub fn switched(phone: &Phone, key: &str, on: bool) {
    let Some(a) = app(phone) else {
        return;
    };
    let dir = a.dir();
    match key {
        plenty_ui::sync_needs::INSTANT => {
            plenty_sync::push::set_on(&dir, on);
        }
        plenty_ui::sync_needs::WIFI_ONLY | plenty_ui::sync_needs::CHARGING_ONLY => {
            let mut n = plenty_sync::schedule::needs(&dir);
            if key == plenty_ui::sync_needs::WIFI_ONLY {
                n.wifi_only = on;
            } else {
                n.charging_only = on;
            }
            plenty_sync::schedule::set_needs(&dir, n);
        }
        _ => return,
    }
    if let Err(e) = ensure(phone) {
        phone.log(&format!("sync: the new choice couldn't be scheduled ({e})"));
    }
}

/// Whether the phone is charging now.
pub fn charging(phone: &Phone) -> bool {
    crate::jcall::yes(
        phone,
        "org.plentysoftware.shell.PlentyNetwork",
        "charging",
        true,
        &[],
    )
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
///
/// Plenty Core 0.35.0 (C13): Sync now and Resync always run; any other round (the app opened, the join's first
/// round) waits, as a one-off job, until Only on Wi-Fi and Only while charging allow it (`Started::Queued`).
pub fn run_now(phone: &Phone, why: Why) -> Started {
    let Some(a) = app(phone) else {
        return Started::Already;
    };
    let dir = a.dir();
    let allowed = plenty_sync::schedule::may_run(
        plenty_sync::schedule::needs(&dir),
        why,
        plenty_sync::addresses::network_now(),
        charging(phone),
    );
    if !allowed {
        return match schedule_needing(phone, plenty_sync::push::JOB, When::Once(0), needs(&dir)) {
            Ok(()) => Started::Queued,
            Err(e) => {
                phone.log(&format!("sync: the round couldn't be queued ({e})"));
                Started::Already
            }
        };
    }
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

/// The background repeat (the shell's `PlentyWorker` with [`plenty_sync::schedule::JOB`], or a ping's or a waiting
/// round's [`plenty_sync::push::JOB`]): one round, on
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
