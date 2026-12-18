//! Join Plenty Connect, the one way every app joins (Plenty Core 0.33.0; Declan, 18 Dec 2026: "why would I use a
//! joining link when I already have Plenty Connect on my phone … it also needs to let you scan a QR code").
//!
//! 1. **What's already on the phone first.** When another Plenty app here (or the Plenty Connect app) is joined, the
//!    first page is "Use Plenty Connect?", naming the household: one tap joins as the same person. Below it, "No, set
//!    it up another way".
//! 2. **Otherwise, or after "another way",** one page with both ways: **Scan the QR code** (the camera is asked for
//!    only when that's tapped, after a word on why) and **Paste a join link** (a box with its own Paste button, then
//!    **Join**), with a line on where the code or link comes from.
//! 3. **Camera refused, or no camera:** the page stays, Paste still there, and says plainly why the camera can't be
//!    used. Android's own scanner error is never shown (the shell checks the camera before the scanner opens).
//!
//! First open's Join Plenty Connect and Settings › Plenty Connect's Join Plenty Connect both open it. The rules and
//! words are here ([`Flow`]); the page is `JoinStart` in plenty.slint, over the `PlentyJoin` global; the app's part
//! is [`crate::join_glue!`] and a [`Host`] (on Android, `plenty_shell::join::ShellJoin`).
//!
//! ```
//! use plenty_ui::join_start::{Flow, Page, Tap, Effect};
//! // nothing joined here: straight to the two ways
//! let mut f = Flow::start(false, None, false, "Plenty Notes").unwrap();
//! assert_eq!(f.page(), Page::Ways);
//! // Scan asks first, then opens the scanner
//! assert_eq!(f.tap(Tap::Scan), Effect::Show);
//! assert_eq!(f.page(), Page::Camera);
//! assert_eq!(f.tap(Tap::CameraGo), Effect::OpenScanner);
//! ```

use crate::first_open::JoinedHere;
use crate::words::{fill, word};

/// The Settings row (Plenty Connect, when not joined or when it must join again) that opens the flow:
/// [`crate::shared::Nav::tap`] answers it as [`crate::shared::Tapped::Join`].
pub const JOIN_ID: &str = "plenty_join";

/// Which page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// "Use Plenty Connect?": another app here is joined.
    Use,
    /// The two ways: Scan the QR code, and Paste a join link.
    Ways,
    /// Why the camera, before Android asks for it.
    Camera,
}

impl Page {
    /// The page's number for the Slint piece (`PlentyJoin.page`).
    pub fn number(self) -> i32 {
        match self {
            Page::Use => 0,
            Page::Ways => 1,
            Page::Camera => 2,
        }
    }
}

/// What the camera can do here, as far as the flow knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Camera {
    /// Not asked yet, or allowed.
    Unknown,
    /// The person said no (or Android won't ask again).
    Refused,
    /// This device has no camera.
    Missing,
}

/// What the scanner gave back (the shell's `plenty_shell::scan::Qr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scanned {
    /// A code's text, exactly as read.
    Read(String),
    /// The person backed out.
    Cancelled,
    /// The camera wasn't allowed.
    Refused,
    /// No camera on this device.
    NoCamera,
}

/// A tap on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    /// "Yes, use Plenty Connect".
    UseYes,
    /// "No, set it up another way".
    UseNo,
    /// "Scan the QR code".
    Scan,
    /// The camera's why: "Continue".
    CameraGo,
    /// The camera's why: "Not now".
    CameraNotNow,
    /// The box's Paste button.
    Paste,
    /// "Join".
    Join,
    /// Back (the top bar's arrow, or the phone's Back).
    Back,
}

impl Tap {
    /// The tap from the Slint piece's id (`PlentyJoin.tapped(id)`).
    pub fn from_id(id: &str) -> Option<Tap> {
        Some(match id {
            "use_yes" => Tap::UseYes,
            "use_no" => Tap::UseNo,
            "scan" => Tap::Scan,
            "camera_go" => Tap::CameraGo,
            "camera_not_now" => Tap::CameraNotNow,
            "paste" => Tap::Paste,
            "join" => Tap::Join,
            "back" => Tap::Back,
            _ => return None,
        })
    }
}

/// What the app (or the glue) does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Nothing.
    Nothing,
    /// Show the page again (it changed).
    Show,
    /// Join through the app joined here, as the same person ([`Host::use_here`]).
    UseHere,
    /// Open the scanner (Android asks for the camera there if it must); its answer goes to [`Flow::scanned`].
    OpenScanner,
    /// Read the clipboard into the box ([`Flow::pasted`]).
    ReadClipboard,
    /// Join with this text (the scanned code, or the box's): the app reads it as a join link and goes on to its join
    /// screen; if it isn't one, [`Flow::failed`] says so.
    Join(String),
    /// Close the flow.
    Close,
}

/// What [`Flow::start`] decides comes first: nothing when already joined, "Use Plenty Connect?" when another app
/// here is joined, else the two ways. (The family-signed "Use Plenty Connect?" can't show in CI, whose builds carry
/// another key, so this decision is what's tested.)
///
/// ```
/// use plenty_ui::join_start::{first_page, Page};
/// use plenty_ui::first_open::JoinedHere;
/// let here = JoinedHere { app: "Plenty Connect".into(), house: "Home".into(), person: None };
/// assert_eq!(first_page(false, Some(&here)), Some(Page::Use));
/// assert_eq!(first_page(false, None), Some(Page::Ways));
/// assert_eq!(first_page(true, Some(&here)), None);
/// ```
pub fn first_page(joined: bool, here: Option<&JoinedHere>) -> Option<Page> {
    if joined {
        None
    } else if here.is_some() {
        Some(Page::Use)
    } else {
        Some(Page::Ways)
    }
}

/// The flow's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    page: Page,
    here: Option<JoinedHere>,
    camera: Camera,
    camera_allowed: bool,
    app: String,
    text: String,
    problem: String,
    busy: bool,
}

/// What the page shows: every word, from the shared words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// The page ([`Page::number`]).
    pub page: i32,
    /// The top bar's title.
    pub bar: String,
    /// "Use Plenty Connect?": its heading, words, "Connecting as …" (or ""), the card's title and lines, and the
    /// two buttons.
    pub use_title: String,
    /// The words.
    pub use_body: String,
    /// "Connecting as Alice", or "".
    pub use_as: String,
    /// "What Notes syncs", or "".
    pub use_card: String,
    /// The card's lines.
    pub use_lines: Vec<String>,
    /// "Yes, use Plenty Connect".
    pub use_yes: String,
    /// "No, set it up another way".
    pub use_no: String,
    /// The two ways' heading.
    pub title: String,
    /// What joining does, in a line.
    pub body: String,
    /// Where the code or link comes from.
    pub where_from: String,
    /// "Scan the QR code"; "" when this device has no camera (the button goes).
    pub scan: String,
    /// The line under it.
    pub scan_info: String,
    /// Why the camera can't be used now, or "".
    pub camera_line: String,
    /// The box's label, hint, and its Paste button.
    pub paste_label: String,
    /// The box's hint.
    pub paste_hint: String,
    /// "Paste".
    pub paste: String,
    /// "Join".
    pub join: String,
    /// What's in the box.
    pub text: String,
    /// What went wrong, or "".
    pub problem: String,
    /// Working (joining through the other app).
    pub busy: bool,
    /// The camera's why: heading, words, Continue, Not now.
    pub camera_title: String,
    /// The words.
    pub camera_body: String,
    /// "Continue".
    pub camera_go: String,
    /// "Not now".
    pub camera_not_now: String,
}

fn w(k: &str) -> String {
    word(k).to_string()
}

impl Flow {
    /// The flow for an app (`app` is its full name, "Plenty Notes"): None when it's joined already. `here` is the
    /// app joined on this phone, if any (`plenty_shell::family::joined_here`); `camera_allowed` whether the app may
    /// use the camera already (then Scan opens the scanner straight away, with no word on why first).
    pub fn start(
        joined: bool,
        here: Option<JoinedHere>,
        camera_allowed: bool,
        app: &str,
    ) -> Option<Flow> {
        let page = first_page(joined, here.as_ref())?;
        Some(Flow {
            page,
            here,
            camera: Camera::Unknown,
            camera_allowed,
            app: app.to_string(),
            text: String::new(),
            problem: String::new(),
            busy: false,
        })
    }

    /// The page showing.
    pub fn page(&self) -> Page {
        self.page
    }

    /// What the camera can do, as far as the flow knows.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The box's text changed (typed).
    pub fn typed(&mut self, text: &str) {
        self.text = text.to_string();
        self.problem.clear();
    }

    /// A tap.
    pub fn tap(&mut self, t: Tap) -> Effect {
        if self.busy && t != Tap::Back {
            return Effect::Nothing;
        }
        match (self.page, t) {
            (Page::Use, Tap::UseYes) => {
                self.busy = true;
                self.problem.clear();
                Effect::UseHere
            }
            (Page::Use, Tap::UseNo) => {
                self.page = Page::Ways;
                self.problem.clear();
                Effect::Show
            }
            (Page::Ways, Tap::Scan) => match self.camera {
                Camera::Missing => Effect::Nothing,
                _ if self.camera_allowed => {
                    self.problem.clear();
                    Effect::OpenScanner
                }
                _ => {
                    self.page = Page::Camera;
                    self.problem.clear();
                    Effect::Show
                }
            },
            (Page::Camera, Tap::CameraGo) => {
                self.page = Page::Ways;
                Effect::OpenScanner
            }
            (Page::Camera, Tap::CameraNotNow) | (Page::Camera, Tap::Back) => {
                self.page = Page::Ways;
                Effect::Show
            }
            (Page::Ways, Tap::Paste) => Effect::ReadClipboard,
            (Page::Ways, Tap::Join) => {
                let t = self.text.trim().to_string();
                if t.is_empty() {
                    self.problem = w("plenty_core_join_empty");
                    Effect::Show
                } else {
                    self.problem.clear();
                    Effect::Join(t)
                }
            }
            (Page::Ways, Tap::Back) if self.here.is_some() => {
                self.page = Page::Use;
                self.problem.clear();
                Effect::Show
            }
            (Page::Ways, Tap::Back) | (Page::Use, Tap::Back) => Effect::Close,
            _ => Effect::Nothing,
        }
    }

    /// The scanner's answer.
    pub fn scanned(&mut self, s: Scanned) -> Effect {
        self.page = Page::Ways;
        match s {
            Scanned::Read(text) => {
                self.camera_allowed = true;
                self.camera = Camera::Unknown;
                self.problem.clear();
                Effect::Join(text.trim().to_string())
            }
            Scanned::Cancelled => Effect::Show,
            Scanned::Refused => {
                self.camera_allowed = false;
                self.camera = Camera::Refused;
                Effect::Show
            }
            Scanned::NoCamera => {
                self.camera = Camera::Missing;
                Effect::Show
            }
        }
    }

    /// The clipboard's text (None when it's empty or not text): into the box, ready for Join.
    pub fn pasted(&mut self, clip: Option<String>) -> Effect {
        match clip.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()) {
            Some(c) => {
                self.text = c;
                self.problem.clear();
            }
            None => self.problem = w("plenty_core_join_clipboard_empty"),
        }
        Effect::Show
    }

    /// What was tried didn't work (not a join link; the other app couldn't give a code): back to the two ways,
    /// saying why, so Scan and Paste are both there.
    pub fn failed(&mut self, problem: &str) {
        self.busy = false;
        self.page = Page::Ways;
        self.problem = if problem.trim().is_empty() {
            w("plenty_connect_bad_link")
        } else {
            problem.to_string()
        };
    }

    /// What the page shows. `app_short` is the app's home-screen name ("Notes"), `syncs` what it syncs in its own
    /// words (the "Use Plenty Connect?" card; none, no card).
    pub fn view(&self, app_short: &str, syncs: &[String]) -> View {
        let (use_title, use_body, use_as, use_card, use_yes, use_no) = match &self.here {
            Some(h) => {
                let s = crate::first_open::use_connect(h, app_short, syncs);
                (
                    s.title,
                    s.body,
                    s.tagline,
                    if syncs.is_empty() {
                        String::new()
                    } else {
                        s.card_title
                    },
                    s.main,
                    s.second,
                )
            }
            None => Default::default(),
        };
        let camera_line = match self.camera {
            Camera::Unknown => String::new(),
            Camera::Refused => w("plenty_core_join_camera_refused"),
            Camera::Missing => w("plenty_core_join_no_camera"),
        };
        View {
            page: self.page.number(),
            bar: w("plenty_core_join_connect"),
            use_title,
            use_body,
            use_as,
            use_card,
            use_lines: if self.here.is_some() {
                syncs.to_vec()
            } else {
                vec![]
            },
            use_yes,
            use_no,
            title: w("plenty_core_join_connect"),
            body: w("plenty_core_join_body"),
            where_from: w("plenty_core_join_where"),
            scan: if self.camera == Camera::Missing {
                String::new()
            } else {
                w("plenty_connect_scan")
            },
            scan_info: w("plenty_core_join_scan_info"),
            camera_line,
            paste_label: w("plenty_connect_paste"),
            paste_hint: w("plenty_core_join_paste_hint"),
            paste: w("plenty_core_join_paste"),
            join: w("plenty_connect_join"),
            text: self.text.clone(),
            problem: self.problem.clone(),
            busy: self.busy,
            camera_title: w("plenty_core_join_camera_title"),
            camera_body: fill("plenty_core_join_camera_body", &[&self.app]),
            camera_go: w("plenty_core_join_camera_go"),
            camera_not_now: w("plenty_core_join_camera_not_now"),
        }
    }
}

/// What the flow needs from the app and the phone. On Android `plenty_shell::join::ShellJoin` is one, made from
/// the shell's phone and the app's own join; a computer build can give its own (or none: no Join there).
pub trait Host {
    /// Whether this app is joined already (then the flow doesn't open).
    fn joined(&self) -> bool;
    /// The app (or the Plenty Connect app) joined on this phone, for "Use Plenty Connect?".
    fn joined_here(&self) -> Option<JoinedHere>;
    /// Whether the app may use the camera already.
    fn camera_allowed(&self) -> bool;
    /// Opens the QR scanner with `prompt` over the camera; `then` gets what came back (on any thread).
    fn scan(&self, prompt: String, then: Box<dyn FnOnce(Scanned) + Send + 'static>);
    /// The clipboard's text, if any.
    fn clipboard(&self) -> Option<String>;
    /// Joins through the app joined here, as the same person (its join link, then the app's own join). Err: what
    /// went wrong, in words.
    fn use_here(&self) -> Result<(), String>;
    /// Joins with a scanned or pasted text: the app reads it as a join link (`plenty_sync::link::JoinLink::read`)
    /// and goes on to its join screen. Err: what went wrong, in words (not a join link).
    fn join(&self, text: &str) -> Result<(), String>;
    /// The app's full name ("Plenty Notes"), for the camera's why.
    fn app_name(&self) -> String;
    /// The app's home-screen name ("Notes"), for "What Notes syncs".
    fn app_short(&self) -> String {
        self.app_name()
            .strip_prefix("Plenty ")
            .map(str::to_string)
            .unwrap_or_else(|| self.app_name())
    }
    /// What the app syncs, in its own words, for the "Use Plenty Connect?" card (none: no card).
    fn syncs(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Makes `join_open(&window, host)` (opens Join Plenty Connect, or does nothing when the app is joined),
/// `join_back(&window)` (the phone's Back while it's open) and `join_close(&window)` for the app's window, over the
/// `PlentyJoin` global and the `JoinStart` piece (Plenty Core 0.33.0). The app's `.slint` exports `PlentyJoin` and
/// puts `if PlentyJoin.open: JoinStart {}` over its screens; its Back adds one while `PlentyJoin.open` and calls
/// `PlentyJoin.tapped("back")`.
///
/// ```ignore
/// slint::include_modules!();
/// plenty_ui::join_glue!(NotesWindow);
/// // first open's Join Plenty Connect, and Settings' `Tapped::Join`:
/// join_open(&win, Rc::new(plenty_shell::join::ShellJoin::new(phone, &w("app_name"), joined, on_link)));
/// ```
#[macro_export]
macro_rules! join_glue {
    ($window:ty) => {
        thread_local! {
            static PLENTY_JOIN_FLOW: std::cell::RefCell<
                Option<(
                    $crate::join_start::Flow,
                    std::rc::Rc<dyn $crate::join_start::Host>,
                )>,
            > = const { std::cell::RefCell::new(None) };
        }

        #[allow(dead_code)]
        fn plenty_join_show(w: &$window) {
            use slint::ComponentHandle;
            let shown = PLENTY_JOIN_FLOW.with(|f| {
                f.borrow()
                    .as_ref()
                    .map(|(flow, host)| flow.view(&host.app_short(), &host.syncs()))
            });
            let g = w.global::<PlentyJoin>();
            let Some(v) = shown else {
                g.set_open(false);
                return;
            };
            g.set_page(v.page);
            g.set_bar(v.bar.into());
            g.set_use_title(v.use_title.into());
            g.set_use_body(v.use_body.into());
            g.set_use_as(v.use_as.into());
            g.set_use_card(v.use_card.into());
            g.set_use_lines(slint::ModelRc::new(slint::VecModel::from(
                v.use_lines
                    .into_iter()
                    .map(slint::SharedString::from)
                    .collect::<Vec<_>>(),
            )));
            g.set_use_yes(v.use_yes.into());
            g.set_use_no(v.use_no.into());
            g.set_title(v.title.into());
            g.set_body(v.body.into());
            g.set_where_from(v.where_from.into());
            g.set_scan(v.scan.into());
            g.set_scan_info(v.scan_info.into());
            g.set_camera_line(v.camera_line.into());
            g.set_paste_label(v.paste_label.into());
            g.set_paste_hint(v.paste_hint.into());
            g.set_paste(v.paste.into());
            g.set_join(v.join.into());
            g.set_text(v.text.into());
            g.set_problem(v.problem.into());
            g.set_busy(v.busy);
            g.set_camera_title(v.camera_title.into());
            g.set_camera_body(v.camera_body.into());
            g.set_camera_go(v.camera_go.into());
            g.set_camera_not_now(v.camera_not_now.into());
            g.set_open(true);
        }

        #[allow(dead_code)]
        fn plenty_join_host() -> Option<std::rc::Rc<dyn $crate::join_start::Host>> {
            PLENTY_JOIN_FLOW.with(|f| f.borrow().as_ref().map(|(_, h)| h.clone()))
        }

        #[allow(dead_code)]
        fn plenty_join_with<R>(then: impl FnOnce(&mut $crate::join_start::Flow) -> R) -> Option<R> {
            PLENTY_JOIN_FLOW.with(|f| f.borrow_mut().as_mut().map(|(flow, _)| then(flow)))
        }

        #[allow(dead_code)]
        fn plenty_join_do(w: &$window, e: $crate::join_start::Effect) {
            use slint::ComponentHandle;
            use $crate::join_start::Effect;
            let Some(host) = plenty_join_host() else {
                return;
            };
            match e {
                Effect::Nothing => {}
                Effect::Show => plenty_join_show(w),
                Effect::Close => join_close(w),
                Effect::UseHere => {
                    plenty_join_show(w);
                    match host.use_here() {
                        Ok(()) => join_close(w),
                        Err(p) => {
                            plenty_join_with(|f| f.failed(&p));
                            plenty_join_show(w);
                        }
                    }
                }
                Effect::ReadClipboard => {
                    let clip = host.clipboard();
                    if let Some(next) = plenty_join_with(|f| f.pasted(clip)) {
                        plenty_join_do(w, next);
                    }
                }
                Effect::Join(text) => match host.join(&text) {
                    Ok(()) => join_close(w),
                    Err(p) => {
                        plenty_join_with(|f| f.failed(&p));
                        plenty_join_show(w);
                    }
                },
                Effect::OpenScanner => {
                    plenty_join_show(w);
                    let weak = w.as_weak();
                    host.scan(
                        $crate::words::word("plenty_scan_join_prompt").to_string(),
                        Box::new(move |s: $crate::join_start::Scanned| {
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(w) = weak.upgrade() {
                                    if let Some(next) = plenty_join_with(|f| f.scanned(s)) {
                                        plenty_join_do(&w, next);
                                    }
                                }
                            });
                        }),
                    );
                }
            }
        }

        /// Opens Join Plenty Connect (first open's Join Plenty Connect, Settings' `Tapped::Join`): "Use Plenty
        /// Connect?" when another app here is joined, else Scan and Paste. Nothing when the app is joined.
        #[allow(dead_code)]
        pub(crate) fn join_open(w: &$window, host: std::rc::Rc<dyn $crate::join_start::Host>) {
            use slint::ComponentHandle;
            let Some(flow) = $crate::join_start::Flow::start(
                host.joined(),
                host.joined_here(),
                host.camera_allowed(),
                &host.app_name(),
            ) else {
                return;
            };
            PLENTY_JOIN_FLOW.with(|f| *f.borrow_mut() = Some((flow, host)));
            let g = w.global::<PlentyJoin>();
            let weak = w.as_weak();
            g.on_tapped(move |id| {
                let Some(w) = weak.upgrade() else { return };
                let Some(t) = $crate::join_start::Tap::from_id(&id) else {
                    return;
                };
                if let Some(next) = plenty_join_with(|f| f.tap(t)) {
                    plenty_join_do(&w, next);
                }
            });
            g.on_edited(move |text| {
                plenty_join_with(|f| f.typed(&text));
            });
            plenty_join_show(w);
        }

        /// The phone's Back while Join Plenty Connect is open: a page back, or closed.
        #[allow(dead_code)]
        pub(crate) fn join_back(w: &$window) {
            if let Some(next) = plenty_join_with(|f| f.tap($crate::join_start::Tap::Back)) {
                plenty_join_do(w, next);
            }
        }

        /// Closes Join Plenty Connect.
        #[allow(dead_code)]
        pub(crate) fn join_close(w: &$window) {
            use slint::ComponentHandle;
            PLENTY_JOIN_FLOW.with(|f| *f.borrow_mut() = None);
            w.global::<PlentyJoin>().set_open(false);
        }
    };
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn here() -> JoinedHere {
        JoinedHere {
            app: "Plenty To Do".into(),
            house: "Plenty Family".into(),
            person: Some("Declan".into()),
        }
    }

    #[test]
    fn what_is_on_the_phone_comes_first() {
        // joined: nothing to open
        assert!(Flow::start(true, Some(here()), true, "Plenty Notes").is_none());
        assert!(Flow::start(true, None, true, "Plenty Notes").is_none());
        // another app joined here: Use Plenty Connect?, naming the household and the person
        let mut f = Flow::start(false, Some(here()), false, "Plenty Notes").unwrap();
        assert_eq!(f.page(), Page::Use);
        let v = f.view("Notes", &["Notes and folders".into()]);
        assert_eq!(v.use_title, "Use Plenty Connect?");
        assert!(v.use_body.contains("Plenty Family"), "{}", v.use_body);
        assert!(v.use_as.contains("Declan"));
        assert_eq!(v.use_card, "What Notes syncs");
        // one tap joins through it
        assert_eq!(f.tap(Tap::UseYes), Effect::UseHere);
        assert!(f.view("Notes", &[]).busy);
        // taps while it works do nothing
        assert_eq!(f.tap(Tap::UseNo), Effect::Nothing);
        // it couldn't: the two ways, saying why
        f.failed("Couldn't ask the other Plenty app.");
        assert_eq!(f.page(), Page::Ways);
        assert_eq!(
            f.view("Notes", &[]).problem,
            "Couldn't ask the other Plenty app."
        );
        // Back goes to Use Plenty Connect? again, then closes
        assert_eq!(f.tap(Tap::Back), Effect::Show);
        assert_eq!(f.page(), Page::Use);
        assert_eq!(f.tap(Tap::Back), Effect::Close);
    }

    #[test]
    fn another_way_shows_scan_and_paste_together() {
        let mut f = Flow::start(false, Some(here()), false, "Plenty Notes").unwrap();
        assert_eq!(f.tap(Tap::UseNo), Effect::Show);
        assert_eq!(f.page(), Page::Ways);
        let v = f.view("Notes", &[]);
        assert_eq!(v.scan, "Scan the QR code");
        assert_eq!(v.paste_label, "Paste a join link");
        assert_eq!(v.paste, "Paste");
        assert_eq!(v.join, "Join");
        assert!(
            v.where_from.contains("web page") && v.where_from.contains("Settings › Plenty Connect")
        );
        assert!(v.camera_line.is_empty() && v.problem.is_empty());
        // nothing joined here: the two ways straight away, and Back closes
        let mut g = Flow::start(false, None, false, "Plenty Notes").unwrap();
        assert_eq!(g.page(), Page::Ways);
        assert_eq!(g.tap(Tap::Back), Effect::Close);
    }

    #[test]
    fn the_camera_is_asked_for_only_when_scan_is_tapped() {
        let mut f = Flow::start(false, None, false, "Plenty Notes").unwrap();
        assert_eq!(f.tap(Tap::Scan), Effect::Show);
        assert_eq!(f.page(), Page::Camera);
        let v = f.view("Notes", &[]);
        assert!(v.camera_body.contains("Plenty Notes"), "{}", v.camera_body);
        // Not now: back to the two ways, no camera asked for
        assert_eq!(f.tap(Tap::CameraNotNow), Effect::Show);
        assert_eq!(f.page(), Page::Ways);
        // Continue: the scanner (Android asks there)
        f.tap(Tap::Scan);
        assert_eq!(f.tap(Tap::CameraGo), Effect::OpenScanner);
        assert_eq!(f.page(), Page::Ways);
        // already allowed: straight to the scanner
        let mut allowed = Flow::start(false, None, true, "Plenty Notes").unwrap();
        assert_eq!(allowed.tap(Tap::Scan), Effect::OpenScanner);
    }

    #[test]
    fn camera_refused_or_missing_keeps_paste_and_says_so() {
        let mut f = Flow::start(false, None, false, "Plenty Notes").unwrap();
        f.tap(Tap::Scan);
        f.tap(Tap::CameraGo);
        assert_eq!(f.scanned(Scanned::Refused), Effect::Show);
        assert_eq!(f.page(), Page::Ways);
        let v = f.view("Notes", &[]);
        assert!(
            v.camera_line.contains("camera wasn't allowed"),
            "{}",
            v.camera_line
        );
        assert_eq!(v.scan, "Scan the QR code", "Scan stays, to try again");
        assert_eq!(v.paste, "Paste");
        assert!(!v.camera_line.contains("encountered a problem"));
        // the second try asks again (Android may now say no by itself)
        assert_eq!(f.tap(Tap::Scan), Effect::Show);
        // no camera at all: Scan goes, Paste stays
        let mut g = Flow::start(false, None, true, "Plenty Notes").unwrap();
        g.tap(Tap::Scan);
        assert_eq!(g.scanned(Scanned::NoCamera), Effect::Show);
        let v = g.view("Notes", &[]);
        assert!(v.scan.is_empty());
        assert!(!v.camera_line.is_empty());
        assert_eq!(g.tap(Tap::Scan), Effect::Nothing);
        assert_eq!(v.paste, "Paste");
        // backing out of the scanner changes nothing
        let mut h = Flow::start(false, None, true, "Plenty Notes").unwrap();
        h.tap(Tap::Scan);
        assert_eq!(h.scanned(Scanned::Cancelled), Effect::Show);
        assert!(h.view("Notes", &[]).camera_line.is_empty());
    }

    #[test]
    fn a_scanned_code_and_a_pasted_link_go_the_same_way() {
        let link =
            "plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP&h=http%3A%2F%2Fnas.lan";
        let mut scan = Flow::start(false, None, true, "Plenty Notes").unwrap();
        scan.tap(Tap::Scan);
        let scanned = scan.scanned(Scanned::Read(format!("{link}\n")));
        let mut paste = Flow::start(false, None, true, "Plenty Notes").unwrap();
        assert_eq!(paste.tap(Tap::Paste), Effect::ReadClipboard);
        assert_eq!(paste.pasted(Some(format!("  {link} "))), Effect::Show);
        assert_eq!(paste.view("Notes", &[]).text, link);
        let pasted = paste.tap(Tap::Join);
        assert_eq!(scanned, Effect::Join(link.to_string()));
        assert_eq!(scanned, pasted);
        // typed by hand, the same
        let mut typed = Flow::start(false, None, true, "Plenty Notes").unwrap();
        typed.typed(link);
        assert_eq!(typed.tap(Tap::Join), pasted);
        // not a join link: the app says so, and both ways are still there
        typed.failed("");
        let v = typed.view("Notes", &[]);
        assert_eq!(v.problem, word("plenty_connect_bad_link"));
        assert_eq!(v.scan, "Scan the QR code");
        // nothing in the box, or on the clipboard
        let mut empty = Flow::start(false, None, true, "Plenty Notes").unwrap();
        assert_eq!(empty.tap(Tap::Join), Effect::Show);
        assert!(!empty.view("Notes", &[]).problem.is_empty());
        empty.pasted(Some("   ".into()));
        assert!(!empty.view("Notes", &[]).problem.is_empty());
        empty.typed("x");
        assert!(empty.view("Notes", &[]).problem.is_empty());
    }

    #[test]
    fn every_word_is_there_and_the_button_says_join() {
        for (joined_here, page) in [(true, Page::Use), (false, Page::Ways)] {
            let f = Flow::start(false, joined_here.then(here), false, "Plenty Notes").unwrap();
            assert_eq!(f.page(), page);
            let mut c = f.clone();
            c.tap(Tap::UseNo);
            c.tap(Tap::Scan);
            for v in [f.view("Notes", &["Notes".into()]), c.view("Notes", &[])] {
                assert_eq!(v.join, "Join");
                for t in [
                    &v.bar,
                    &v.title,
                    &v.body,
                    &v.where_from,
                    &v.scan,
                    &v.scan_info,
                    &v.paste_label,
                    &v.paste_hint,
                    &v.paste,
                    &v.camera_title,
                    &v.camera_body,
                    &v.camera_go,
                    &v.camera_not_now,
                    &v.use_title,
                    &v.use_body,
                    &v.use_yes,
                    &v.use_no,
                ] {
                    assert!(!t.contains("plenty_") && !t.contains("%1"), "{t}");
                }
            }
        }
        for (id, t) in [
            ("use_yes", Tap::UseYes),
            ("use_no", Tap::UseNo),
            ("scan", Tap::Scan),
            ("camera_go", Tap::CameraGo),
            ("camera_not_now", Tap::CameraNotNow),
            ("paste", Tap::Paste),
            ("join", Tap::Join),
            ("back", Tap::Back),
        ] {
            assert_eq!(Tap::from_id(id), Some(t));
        }
        assert_eq!(Tap::from_id("nonsense"), None);
    }
}
