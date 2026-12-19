//! Join Plenty Connect on Android (docs/SHELL.md "Join Plenty Connect"; Plenty Core 0.33.0, the runner 0.34.0):
//! [`ShellJoin`] is the phone's side of `plenty_ui::join_start`, the one join flow every app gets. It asks the other
//! Plenty apps here off the screen's thread (in parallel, 3 seconds each), checks and asks for the camera only when
//! Scan is tapped ([`crate::files::Pick::Qr`]), reads the clipboard for Paste, and runs Core's join runner
//! (`plenty_sync::join_runner`): join, hello, the schedule, then the first restoring round, with the loading bar,
//! answering the page once with the honest result. The app never writes its own join, hello, first sync or "Got it".
//!
//! The app's part is one value:
//!
//! ```ignore
//! let host = plenty_shell::join::ShellJoin::new(phone, &w("app_name"), sync_app)
//!     .with_syncs(vec![w("syncs_notes")])
//!     .then_home(move || show_home())
//!     .connect_page(move || open_connect_settings());
//! join_open(&win, std::rc::Rc::new(host));
//! ```

use std::sync::{Arc, Mutex};

use plenty_sync::join_runner::{self, NotJoined, Step};
use plenty_sync::link::JoinLink;
use plenty_sync::round::SyncApp;
use plenty_sync::state::SyncState;
use plenty_ui::first_open::JoinedHere;
use plenty_ui::join_start::{Done, Host, Progress, Rejoin, RejoinWhy, Scanned};
use plenty_ui::words::{fill, word};

use crate::files::{pick, Pick};
use crate::phone::Phone;
use crate::scan::Qr;

/// The phone's side of Join Plenty Connect.
pub struct ShellJoin {
    phone: &'static Phone,
    app: String,
    syncs: Vec<String>,
    sync: Arc<dyn SyncApp>,
    home: Option<Box<dyn Fn()>>,
    connect_page: Option<Box<dyn Fn()>>,
}

impl ShellJoin {
    /// For the app named `app` ("Plenty Notes"), joining and syncing `sync` (the app's data for Core's round).
    pub fn new(phone: &'static Phone, app: &str, sync: Arc<dyn SyncApp>) -> ShellJoin {
        ShellJoin {
            phone,
            app: app.to_string(),
            syncs: Vec::new(),
            sync,
            home: None,
            connect_page: None,
        }
    }

    /// What the app syncs, in its own words, for "Use Plenty Connect?"'s card ("Notes and folders").
    pub fn with_syncs(mut self, syncs: Vec<String>) -> ShellJoin {
        self.syncs = syncs;
        self
    }

    /// The app's home after "Got it" (already filled: the first round has run).
    pub fn then_home(mut self, home: impl Fn() + 'static) -> ShellJoin {
        self.home = Some(Box::new(home));
        self
    }

    /// The app's Plenty Connect page, opened when Join is tapped on an app that's joined (TALK-02).
    pub fn connect_page(mut self, open: impl Fn() + 'static) -> ShellJoin {
        self.connect_page = Some(Box::new(open));
        self
    }
}

/// A runner step in the page's words.
fn step_words(step: &Step) -> String {
    match step {
        Step::Asking => word("plenty_core_join_looking").to_string(),
        Step::Joining => word("plenty_core_join_joining_any").to_string(),
        Step::Getting(house) if !house.is_empty() => fill("plenty_core_join_getting", &[house]),
        Step::Getting(_) => fill("plenty_core_join_getting", &[word("plenty_connect")]),
    }
}

/// The runner's refusal in the page's words.
fn not_joined_words(n: NotJoined) -> String {
    match n {
        NotJoined::NoDonor(_) => word("plenty_core_join_no_donor").to_string(),
        NotJoined::Failed(w) => w,
    }
}

/// The scanner's answer as the flow takes it.
pub fn scanned(q: Qr) -> Scanned {
    match q {
        Qr::Read(t) => Scanned::Read(t),
        Qr::Cancelled => Scanned::Cancelled,
        Qr::Refused => Scanned::Refused,
        Qr::NoCamera => Scanned::NoCamera,
    }
}

type Then = Box<dyn FnOnce(Scanned) + Send + 'static>;

impl Host for ShellJoin {
    fn joined(&self) -> bool {
        self.sync.client().is_joined()
    }

    fn needs_rejoin(&self) -> Option<Rejoin> {
        let c = self.sync.client();
        let house = c.server_name().unwrap_or_default();
        if SyncState::read(&self.sync.dir()).removed {
            Some(Rejoin {
                house,
                why: RejoinWhy::Removed,
            })
        } else if c.needs_rejoin() {
            Some(Rejoin {
                house,
                why: RejoinWhy::KeyUnchecked,
            })
        } else {
            None
        }
    }

    fn joined_here(&self, then: Box<dyn FnOnce(Option<JoinedHere>) + Send + 'static>) {
        let phone = self.phone;
        std::thread::spawn(move || {
            let _busy = plenty_ui::busy::start();
            let here = crate::family::donors(phone)
                .into_iter()
                .next()
                .map(|(pkg, status)| {
                    let app = crate::family::app_label(phone, &pkg)
                        .unwrap_or_else(|| word("plenty_connect").to_string());
                    JoinedHere {
                        app,
                        house: status.house.or(status.server).unwrap_or_default(),
                        person: status.person,
                    }
                });
            phone.log(&format!(
                "join: asked the apps here, {}",
                if here.is_some() {
                    "one is joined"
                } else {
                    "none is joined"
                }
            ));
            then(here);
        });
    }

    fn camera_allowed(&self) -> bool {
        crate::permission::has(self.phone, crate::permission::CAMERA)
    }

    fn scan(&self, prompt: String, then: Then) {
        // the answer goes to `then` once: from the scanner, or (when it couldn't open) straight away
        let slot: Arc<Mutex<Option<Then>>> = Arc::new(Mutex::new(Some(then)));
        let answer = slot.clone();
        let out = pick(self.phone, &Pick::Qr(prompt), move |a| {
            let t = answer.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(t) = t {
                t(scanned(Qr::from_answer(a.as_deref())));
            }
        });
        if let Err(e) = out {
            self.phone
                .log(&format!("join: the scanner couldn't open ({e})"));
            let t = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(t) = t {
                t(Scanned::Cancelled);
            }
        }
    }

    fn clipboard(&self) -> Option<String> {
        crate::files::paste_text(self.phone)
    }

    fn use_here(&self, progress: Progress, done: Done) {
        let (phone, sync) = (self.phone, self.sync.clone());
        std::thread::spawn(move || {
            let _busy = plenty_ui::busy::start();
            progress(step_words(&Step::Asking));
            let donors = crate::family::donors(phone);
            let result = join_runner::join_through_donors(
                sync.as_ref(),
                &donors,
                // the donor makes the code for the asking app, which Android names to it
                &mut |pkg| crate::family::ask_within(phone, pkg, "code", None, None, 5_000),
                &crate::phone::device_name(phone),
                &|| {
                    let _ = crate::sync_job::ensure(phone);
                },
                &|step| progress(step_words(&step)),
                &|line| phone.log(line),
            );
            done(result.map_err(not_joined_words));
        });
    }

    fn join(&self, text: &str, progress: Progress, done: Done) {
        let Some(link) = JoinLink::read(text) else {
            self.phone.log("join: not a join link");
            done(Err(word("plenty_connect_bad_link").to_string()));
            return;
        };
        let (phone, sync) = (self.phone, self.sync.clone());
        std::thread::spawn(move || {
            let _busy = plenty_ui::busy::start();
            let result = join_runner::join_and_sync(
                sync.as_ref(),
                &link,
                &crate::phone::device_name(phone),
                &|| {
                    let _ = crate::sync_job::ensure(phone);
                },
                &|step| progress(step_words(&step)),
                &|line| phone.log(line),
            );
            done(result.map_err(not_joined_words));
        });
    }

    fn app_name(&self) -> String {
        self.app.clone()
    }

    fn syncs(&self) -> Vec<String> {
        self.syncs.clone()
    }

    fn restore_checked(&self) -> bool {
        crate::phone::package(self.phone)
            .and_then(|p| plenty_sync::family::find(&p))
            .is_some_and(|a| a.restore_checked)
    }

    fn show_connect_page(&self) {
        match &self.connect_page {
            Some(open) => open(),
            None => self
                .phone
                .log("join: already joined, and the app gave no Plenty Connect page"),
        }
    }

    fn home(&self) {
        if let Some(h) = &self.home {
            h();
        }
    }

    fn log(&self, line: &str) {
        self.phone.log(line);
    }
}
