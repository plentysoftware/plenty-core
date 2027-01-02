//! The sample's real Plenty Connect: plenty-sync's client on the phone, signing with the Keystore key, keeping its
//! details in a plenty-store in the app's own folder. Its data goes up and down only through Core's round (Plenty
//! Core 0.34.0): the sample is a [`plenty_sync::round::SyncApp`], joins through Core's join runner, and reads its
//! status from Core's kept state.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use plenty_store::{Store, StoreRestore};
use plenty_sync::kinds::Collection;
use plenty_sync::link::JoinLink;
use plenty_sync::round::{SyncApp, Why};
use plenty_sync::{AppInfo, Client, SystemClock};
use plenty_ui::settings;
use slint::{ComponentHandle, SharedString};

use crate::settings::State;
use crate::SampleWindow;

/// The client and its store.
pub struct Phone {
    pub client: Client,
    pub store: Arc<Store>,
    /// Where Core keeps the sample's sync state.
    pub dir: std::path::PathBuf,
}

/// The sample's data for Core's round: one collection of notes, kept in its store.
impl SyncApp for Phone {
    fn collections(&self) -> Vec<Collection> {
        vec![Collection::things("notes")]
    }
    fn source(&self) -> &dyn plenty_model::source::SyncSource {
        self.store.as_ref()
    }
    fn restore(&self) -> Box<dyn plenty_model::source::RestoreApp + '_> {
        Box::new(StoreRestore::new(
            self.store.as_ref(),
            &self.client.prefix().unwrap_or_default(),
            &["notes"],
        ))
    }
    fn client(&self) -> &Client {
        &self.client
    }
    fn dir(&self) -> std::path::PathBuf {
        self.dir.clone()
    }
}

/// The sample's `sync:` hook: the phone made at start (the screen registers it too).
#[cfg(target_os = "android")]
pub fn sync_app(_phone: &plenty_shell::phone::Phone) -> Option<Arc<dyn SyncApp>> {
    phone().map(|p| p as Arc<dyn SyncApp>)
}

static PHONE: OnceLock<Option<Arc<Phone>>> = OnceLock::new();
/// Whether the store started again at this start because the data key was lost for good (Plenty Core 0.35.5).
static STARTED_AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the store started again at this start, once: the window says so the first time it's asked.
pub fn take_started_again() -> bool {
    STARTED_AGAIN.swap(false, std::sync::atomic::Ordering::Relaxed)
}
static LINK: Mutex<Option<JoinLink>> = Mutex::new(None);

pub fn set(p: Option<Arc<Phone>>) {
    let _ = PHONE.set(p);
}

fn phone() -> Option<Arc<Phone>> {
    PHONE.get().cloned().flatten()
}

impl Phone {
    #[cfg(target_os = "android")]
    pub fn new(app: &slint::android::AndroidApp) -> Option<Arc<Phone>> {
        let dir = app.internal_data_path()?.join("connect");
        let store = Arc::new(Store::open(&dir).ok()?);
        // every store sealed by default (Plenty Core 0.35.5): the sample's own store opens the way every app's does,
        // sealed at its first open, and started again (its old copy kept) if this phone's data key was lost for good
        if let Some(shell) = crate::system::phone() {
            let on = plenty_ui::data_lock::is_on(None, false);
            let said = match plenty_shell::secret::apply_data_lock_checked(shell, &store, on) {
                Ok(plenty_shell::secret::Applied::Done(n)) => format!("on at start, {n} sealed"),
                Ok(plenty_shell::secret::Applied::StartedAgain { .. }) => {
                    STARTED_AGAIN.store(true, std::sync::atomic::Ordering::Relaxed);
                    "the key was lost, started again with the old copy kept".to_string()
                }
                Err(e) => format!("not applied at start: {e}"),
            };
            crate::core0347::phone_log(&format!("data lock: {said}"));
        }
        let install = match plenty_model::source::Ledger::get(store.as_ref(), "sample.install")
            .ok()
            .flatten()
        {
            Some(i) => i,
            None => {
                let i: String = plenty_crypto::keys::random_bytes(8)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                let _ = plenty_model::source::Ledger::put(store.as_ref(), "sample.install", &i);
                i
            }
        };
        let key = plenty_shell::android::KeystoreKey::new(app, &plenty_shell::key_alias("sample"))
            .ok()?;
        let info = AppInfo {
            app: "sample".into(),
            version: "0.1".into(),
            group: None,
            install: format!("sample_{install}"),
        };
        let client = Client::new(
            info,
            Arc::new(plenty_sync::http::UreqHttp::new()),
            Arc::new(key),
            store.clone(),
            Arc::new(SystemClock),
        );
        Some(Arc::new(Phone { client, store, dir }))
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// What the Plenty Connect page shows, from the client and Core's kept state (the honest status).
pub fn state(p: &Phone, sync_now: settings::SyncNow, last: i64) -> settings::Connect {
    let c = &p.client;
    let mut out = settings::Connect {
        description: None,
        note: None,
        joined: c.is_joined(),
        needs_rejoin: c.needs_rejoin(),
        server: c.server_name(),
        person: c.person_name(),
        device: c.device_name(),
        home: c.home(),
        away: c.away(),
        // which address answered last, for the quiet line under them (Plenty Core 0.34.9)
        in_use: c.last_worked(),
        encrypted: if c.needs_rejoin() {
            settings::Encrypted::Rejoin
        } else if c.is_key_checked() {
            settings::Encrypted::Yes
        } else if c.is_encrypted() {
            settings::Encrypted::Unchecked
        } else {
            settings::Encrypted::No
        },
        last_sync: last,
        now: now(),
        last_problem: None,
        sync_now: sync_now.clone(),
        waiting_for: None,
        every: 15,
        kinds: vec![("things".into(), "Things".into(), true)],
        stays_here: vec!["This phone's own folder".into()],
        welcome_back: None,
    };
    let kept = plenty_sync::state::SyncState::read(&p.dir);
    plenty_ui::sync_status::fill_connect(&mut out, &kept, now());
    if sync_now == settings::SyncNow::Synced || last > 0 {
        out.sync_now = sync_now;
    }
    out
}

fn show_join(
    w: &SampleWindow,
    link: &JoinLink,
    person: Option<&str>,
    state: &plenty_ui::join::State,
) {
    let v = plenty_ui::join::view(
        link.home.as_deref(),
        link.away.as_deref(),
        link.fingerprint.is_some(),
        person,
        state,
    );
    w.set_j_title(v.title.into());
    w.set_j_house(v.house.into());
    w.set_j_text(v.text.into());
    w.set_j_home_label(v.home.0.into());
    w.set_j_home(v.home.1.into());
    w.set_j_away_label(v.away.0.into());
    w.set_j_away(v.away.1.into());
    w.set_j_checked(v.checked_line.into());
    w.set_j_hint(v.name_hint.into());
    w.set_j_note(v.name_note.into());
    w.set_j_locked(v.locked_name.is_some());
    if let Some(n) = v.locked_name {
        w.set_j_name(n.into());
    }
    w.set_j_show_name(v.show_name);
    w.set_j_button(v.button.into());
    w.set_j_enabled(v.enabled);
    w.set_j_busy(matches!(
        state,
        plenty_ui::join::State::Joining | plenty_ui::join::State::Checking
    ));
    w.set_j_status(v.status.into());
}

/// A join link (scanned, pasted, or from the app joined here): the join screen, with the household's name fetched
/// away from the screen.
fn start_join(win: &SampleWindow, link: JoinLink) {
    *LINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(link.clone());
    show_join(win, &link, None, &plenty_ui::join::State::Checking);
    win.set_screen(5);
    let Some(p) = phone() else { return };
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let preview = p.client.preview(&link).ok().flatten();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let person = preview.as_ref().and_then(|v| v.person.clone());
                show_join(
                    &win,
                    &link,
                    person.as_deref(),
                    &plenty_ui::join::State::Ready {
                        house: preview.map(|v| v.house),
                    },
                );
            }
        });
    });
}

/// Join Plenty Connect, the one join flow and Core's join runner (Plenty Core 0.34.0): "Use Plenty Connect?" when
/// another Plenty app here is joined (never in the sample, which is signed with another key), else Scan the QR code
/// and Paste a join link; then the loading bar and "Getting your things…" until the first round has run, then Got it.
/// The app's whole part: the shell's host, with the app's data for the round.
pub fn open_join(w: &SampleWindow) {
    #[cfg(target_os = "android")]
    {
        let (Some(shell), Some(p)) = (crate::system::phone(), phone()) else {
            return;
        };
        let home = w.as_weak();
        let page = w.as_weak();
        let host =
            plenty_shell::join::ShellJoin::new(shell, "Plenty sample", p as Arc<dyn SyncApp>)
                .with_syncs(vec!["Things".into()])
                .then_home(move || {
                    if let Some(win) = home.upgrade() {
                        win.set_screen(0);
                    }
                })
                .connect_page(move || {
                    if let Some(win) = page.upgrade() {
                        win.set_message(
                            plenty_ui::words::fill("plenty_core_join_already", &["Plenty sample"])
                                .into(),
                        );
                    }
                });
        crate::join_open(w, Rc::new(host));
    }
    #[cfg(not(target_os = "android"))]
    let _ = w;
}

/// The paste dialog and the join screen.
pub fn wire(w: &SampleWindow, st: &Rc<RefCell<State>>) {
    if let Some(p) = phone() {
        st.borrow_mut().connect = Some(state(&p, settings::SyncNow::Idle, 0));
    }
    w.on_link_pasted({
        let w = w.as_weak();
        move |text| {
            let Some(win) = w.upgrade() else { return };
            let Some(link) = JoinLink::read(&text) else {
                win.set_link_problem(plenty_ui::words::word("plenty_connect_bad_link").into());
                return;
            };
            win.set_link_problem(SharedString::new());
            win.set_dialog(0);
            start_join(&win, link);
        }
    });
    w.on_j_pressed({
        let w = w.as_weak();
        let st = st.clone();
        move || {
            let Some(win) = w.upgrade() else { return };
            let Some(link) = LINK.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
            if win.get_j_button() == plenty_ui::words::word("plenty_got_it") {
                // joined: back to Plenty Connect, showing the client's own state
                if let Some(p) = phone() {
                    st.borrow_mut().connect = Some(state(&p, settings::SyncNow::Synced, now()));
                }
                st.borrow_mut().stack = vec![settings::ids::CONNECT.into()];
                crate::show_settings(&win, &st.borrow());
                win.set_screen(1);
                return;
            }
            let Some(p) = phone() else { return };
            let name = win.get_j_name().to_string();
            let person = if win.get_j_locked() { Some(name.clone()) } else { None };
            show_join(&win, &link, person.as_deref(), &plenty_ui::join::State::Joining);
            let weak = w.clone();
            std::thread::spawn(move || {
                let given = if person.is_some() || name.trim().is_empty() { None } else { Some(name.trim().to_string()) };
                let result = p.client.join(&link, "Pixel 9a", given.as_deref()).and_then(|_| p.client.hello()).and_then(|_| {
                    let id = format!("{}first", p.client.prefix().unwrap_or_default());
                    let _ = p.store.put("notes", &id, serde_json::json!({ "title": "Sent from the Rust sample on the phone" }), now());
                    plenty_sync::round::run(p.as_ref(), Why::Joined).map(|o| o.report)
                });
                let house = p.client.server_name().unwrap_or_default();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = weak.upgrade() {
                        let state = match result {
                            Ok(r) => {
                                win.set_message(format!("Sent {}, received {}", r.sent, r.received).into());
                                plenty_ui::join::State::Joined { house }
                            }
                            Err(e) => plenty_ui::join::State::Failed(e.message),
                        };
                        show_join(&win, &link, person.as_deref(), &state);
                    }
                });
            });
        }
    });
}

/// Sync now, for real.
pub fn sync_now(w: &SampleWindow, st: &Rc<RefCell<State>>) {
    let Some(p) = phone() else { return };
    st.borrow_mut().connect = Some(state(&p, settings::SyncNow::Syncing, 0));
    crate::show_settings(w, &st.borrow());
    let weak = w.as_weak();
    let st2: Arc<Mutex<Option<settings::SyncNow>>> = Arc::new(Mutex::new(None));
    let out = st2.clone();
    std::thread::spawn(move || {
        let r = plenty_sync::round::run(p.as_ref(), Why::SyncNow);
        *out.lock().unwrap_or_else(|e| e.into_inner()) = Some(match &r {
            Ok(_) => settings::SyncNow::Synced,
            Err(e) => settings::SyncNow::Failed(e.message.clone()),
        });
        let _ = slint::invoke_from_event_loop(move || {
            let _ = weak.upgrade();
        });
    });
    // the page is redrawn by the next tap; good enough for a sample
    let _ = st2;
}
