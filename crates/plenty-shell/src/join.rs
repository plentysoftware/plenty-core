//! Join Plenty Connect on Android (docs/SHELL.md "Join Plenty Connect"; Plenty Core 0.33.0): [`ShellJoin`] is the
//! phone's side of `plenty_ui::join_start`, the one join flow every app gets. It finds the Plenty app (or the
//! Plenty Connect app) already joined on this phone, checks and asks for the camera only when Scan is tapped
//! ([`crate::files::Pick::Qr`], which never lets Android's scanner error show), reads the clipboard for Paste, and
//! hands a join link, scanned, pasted or from the app joined here, to the app's own join.
//!
//! The app's part is one value:
//!
//! ```ignore
//! let host = plenty_shell::join::ShellJoin::new(phone, &w("app_name"), joined, |link, now| app_join(link, now));
//! join_open(&win, std::rc::Rc::new(host));
//! ```

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use plenty_sync::link::JoinLink;
use plenty_ui::first_open::JoinedHere;
use plenty_ui::join_start::{Host, Scanned};

use crate::files::{pick, Pick};
use crate::phone::Phone;
use crate::scan::Qr;

/// The app's join: a join link, and whether to join straight away (`true`: from "Use Plenty Connect?", the person
/// already chose) or show the app's join screen first (`false`: scanned or pasted, so the household and addresses
/// are shown before joining, as `plenty_ui::join::view` does). Err: what went wrong, in words.
pub type AppJoin = Box<dyn Fn(JoinLink, bool) -> Result<(), String>>;

/// The phone's side of Join Plenty Connect.
pub struct ShellJoin {
    phone: &'static Phone,
    app: String,
    syncs: Vec<String>,
    joined: Box<dyn Fn() -> bool>,
    join: AppJoin,
    // the package of the app joined here, found by `joined_here`, for "Yes, use Plenty Connect"
    here: RefCell<Option<String>>,
}

impl ShellJoin {
    /// For the app named `app` ("Plenty Notes"). `joined` says whether the app is joined (give false when it must
    /// join again, so the flow opens); `join` is the app's own join.
    pub fn new(
        phone: &'static Phone,
        app: &str,
        joined: impl Fn() -> bool + 'static,
        join: impl Fn(JoinLink, bool) -> Result<(), String> + 'static,
    ) -> ShellJoin {
        ShellJoin {
            phone,
            app: app.to_string(),
            syncs: Vec::new(),
            joined: Box::new(joined),
            join: Box::new(join),
            here: RefCell::new(None),
        }
    }

    /// What the app syncs, in its own words, for "Use Plenty Connect?"'s card ("Notes and folders").
    pub fn with_syncs(mut self, syncs: Vec<String>) -> ShellJoin {
        self.syncs = syncs;
        self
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
        (self.joined)()
    }

    fn joined_here(&self) -> Option<JoinedHere> {
        let (pkg, status) = crate::family::joined_here(self.phone)?;
        let app = crate::family::app_label(self.phone, &pkg)
            .unwrap_or_else(|| plenty_ui::words::word("plenty_connect").to_string());
        *self.here.borrow_mut() = Some(pkg);
        Some(JoinedHere {
            app,
            house: status.house.or(status.server).unwrap_or_default(),
            person: status.person,
        })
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

    fn use_here(&self) -> Result<(), String> {
        let pkg = self.here.borrow().clone();
        let answer = pkg
            .as_deref()
            .and_then(|p| crate::family::ask(self.phone, p, "code", None, None));
        let link = plenty_sync::family::code_from(answer.as_ref())?;
        (self.join)(link, true)
    }

    fn join(&self, text: &str) -> Result<(), String> {
        let link = JoinLink::read(text)
            .ok_or_else(|| plenty_ui::words::word("plenty_connect_bad_link").to_string())?;
        (self.join)(link, false)
    }

    fn app_name(&self) -> String {
        self.app.clone()
    }

    fn syncs(&self) -> Vec<String> {
        self.syncs.clone()
    }
}
