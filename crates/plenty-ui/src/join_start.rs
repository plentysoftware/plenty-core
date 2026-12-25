//! Join Plenty Connect, the one way every app joins (Plenty Core 0.33.0; Declan, 18 Dec 2026: "why would I use a
//! joining link when I already have Plenty Connect on my phone … it also needs to let you scan a QR code"), and from
//! Plenty Core 0.34.0 the one join runner (plan 1.2): nothing goes backwards.
//!
//! 1. **What's already on the phone first.** While the other Plenty apps here are asked (off the screen's thread,
//!    with the loading bar), the page says it's looking. When one is joined, the first page is "Use Plenty
//!    Connect?", naming the household: one tap joins as the same person. Below it, "No, set it up another way".
//! 2. **Otherwise, or after "another way",** one page with both ways: **Scan the QR code** (the camera is asked for
//!    only when that's tapped, after a word on why) and **Paste a join link**.
//! 3. **Joining:** the page stays up with the loading bar and "Getting your things from <household>…" until the
//!    first restoring sync has finished, then **Got it** with the honest result ("Brought back 14 things"), then the
//!    app's home, already filled. A failure shows its words on the two ways' page, never the first-open screen.
//! 4. **Join again:** an app the server took off opens on "This phone was taken off <household>. Join again?"; one
//!    tap asks the other apps here for a code (the Connect app first).
//! 5. **Already joined:** Join opens the app's Plenty Connect page instead of doing nothing (TALK-02).
//!
//! The rules and words are here ([`Flow`]); the page is `JoinStart` in plenty.slint, over the `PlentyJoin` global; the
//! app's part is [`crate::join_glue!`] and a [`Host`] (on Android, `plenty_shell::join::ShellJoin`).
//!
//! ```
//! use plenty_ui::join_start::{Flow, Page, Tap, Effect};
//! // nothing joined here: straight to the two ways
//! let mut f = Flow::start(false, None, None, false, "Plenty Notes").unwrap();
//! assert_eq!(f.page(), Page::Ways);
//! // Scan asks first, then opens the scanner
//! assert_eq!(f.tap(Tap::Scan), Effect::Show);
//! assert_eq!(f.page(), Page::Camera);
//! assert_eq!(f.tap(Tap::CameraGo), Effect::OpenScanner);
//! ```

use crate::first_open::JoinedHere;
use crate::words::{fill, word};

pub use plenty_sync::join_runner::Joined;

/// A count with its thousands marked ("1,240").
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The Getting page's line while a new phone's things come down (Plenty Core 0.34.6; from `SyncApp::progress`), so a
/// long first sync visibly moves: "Getting your things from Home… 1,240 brought in so far", for a server that gives
/// no total ([`getting_of`] when it does).
pub fn getting_count(house: &str, brought_in: usize) -> String {
    let n = grouped(brought_in);
    fill("plenty_core_join_getting_count", &[house, &n])
}

/// The Getting page's line with how many there are in all (Plenty Core 0.34.7; from `SyncApp::progress_of`, once
/// Plenty Connect 0.35.5 counts them): "Getting your things from Home… 1,240 of 5,120 brought in". Without a total
/// it's [`getting_count`]'s "1,240 brought in so far".
pub fn getting_of(house: &str, brought_in: usize, of: Option<usize>) -> String {
    match of {
        Some(all) => {
            let (n, m) = (grouped(brought_in), grouped(all.max(brought_in)));
            fill("plenty_core_join_getting_of", &[house, &n, &m])
        }
        None => getting_count(house, brought_in),
    }
}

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
    /// Working, with the loading bar: looking for the apps here, joining, getting your things.
    Getting,
    /// Joined: the honest result, and Got it.
    GotIt,
    /// "This phone was taken off <household>. Join again?"
    Rejoin,
}

impl Page {
    /// The page's number for the Slint piece (`PlentyJoin.page`).
    pub fn number(self) -> i32 {
        match self {
            Page::Use => 0,
            Page::Ways => 1,
            Page::Camera => 2,
            Page::Getting => 3,
            Page::GotIt => 4,
            Page::Rejoin => 5,
        }
    }
}

/// Why this app must join again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejoinWhy {
    /// The server took this phone off.
    Removed,
    /// Another install of the app took this one's place.
    Replaced,
    /// It joined before its link was encrypted, and the server's key couldn't be checked.
    KeyUnchecked,
}

/// This app must join again: the household, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejoin {
    /// The household's name.
    pub house: String,
    /// Why.
    pub why: RejoinWhy,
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
    /// "Got it", after joining.
    GotIt,
    /// "Join again".
    RejoinYes,
    /// "Not now" on Join again.
    RejoinNo,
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
            "got_it" => Tap::GotIt,
            "rejoin_yes" => Tap::RejoinYes,
            "rejoin_no" => Tap::RejoinNo,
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
    /// Join through the apps here, as the same person ([`Host::use_here`]); the page shows Getting until it's done.
    UseHere,
    /// Open the scanner (Android asks for the camera there if it must); its answer goes to [`Flow::scanned`].
    OpenScanner,
    /// Read the clipboard into the box ([`Flow::pasted`]).
    ReadClipboard,
    /// Join with this text (the scanned code, or the box's) ([`Host::join`]); the page shows Getting until it's done.
    Join(String),
    /// Close the flow (the person chose not to join now).
    Close,
    /// Joined: close the flow and show the app's home ([`Host::home`]).
    Home,
}

/// What [`Flow::start`] decides comes first: nothing when joined (and not taken off), "Join again?" when the server
/// took this app off, "Use Plenty Connect?" when another app here is joined, else the two ways. (The family-signed
/// "Use Plenty Connect?" can't show in CI, whose builds carry another key, so this decision is what's tested.)
///
/// ```
/// use plenty_ui::join_start::{first_page, Page, Rejoin, RejoinWhy};
/// use plenty_ui::first_open::JoinedHere;
/// let here = JoinedHere { app: "Plenty Connect".into(), house: "Home".into(), person: None };
/// assert_eq!(first_page(false, None, Some(&here)), Some(Page::Use));
/// assert_eq!(first_page(false, None, None), Some(Page::Ways));
/// assert_eq!(first_page(true, None, Some(&here)), None);
/// let off = Rejoin { house: "Home".into(), why: RejoinWhy::Removed };
/// assert_eq!(first_page(true, Some(&off), None), Some(Page::Rejoin));
/// ```
pub fn first_page(
    joined: bool,
    rejoin: Option<&Rejoin>,
    here: Option<&JoinedHere>,
) -> Option<Page> {
    if rejoin.is_some() {
        Some(Page::Rejoin)
    } else if joined {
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
    rejoin: Option<Rejoin>,
    camera: Camera,
    camera_allowed: bool,
    app: String,
    text: String,
    problem: String,
    busy: bool,
    restore_checked: bool,
    getting_line: String,
    got_title: String,
    got_line: String,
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
    /// Working (looking, joining, getting your things): the loading bar runs.
    pub busy: bool,
    /// The camera's why: heading, words, Continue, Not now.
    pub camera_title: String,
    /// The words.
    pub camera_body: String,
    /// "Continue".
    pub camera_go: String,
    /// "Not now".
    pub camera_not_now: String,
    /// The Getting page's line: "Getting your things from Home…".
    pub getting_line: String,
    /// Got it's heading: "You're on Home".
    pub got_title: String,
    /// Got it's line: "Brought back 14 things." or the problem.
    pub got_line: String,
    /// "Got it".
    pub got_it: String,
    /// Join again's heading, words and buttons.
    pub rejoin_title: String,
    /// "This phone was taken off Home. Join again?"
    pub rejoin_body: String,
    /// "Join again".
    pub rejoin_yes: String,
    /// "Not now".
    pub rejoin_no: String,
}

fn w(k: &str) -> String {
    word(k).to_string()
}

impl Flow {
    /// The flow for an app (`app` is its full name, "Plenty Notes"): None when it's joined already and not taken
    /// off. `rejoin`: the server took it off; `here` is the app joined on this phone, if any; `camera_allowed`
    /// whether the app may use the camera already (then Scan opens the scanner straight away).
    pub fn start(
        joined: bool,
        rejoin: Option<Rejoin>,
        here: Option<JoinedHere>,
        camera_allowed: bool,
        app: &str,
    ) -> Option<Flow> {
        let page = first_page(joined, rejoin.as_ref(), here.as_ref())?;
        let mut f = Flow::looking(rejoin, camera_allowed, app);
        f.page = page;
        f.here = here;
        f.busy = false;
        Some(f)
    }

    /// The flow while the apps here are asked (the Getting page, "Looking for Plenty Connect on this phone…"):
    /// [`Flow::found`] then picks the first page.
    pub fn looking(rejoin: Option<Rejoin>, camera_allowed: bool, app: &str) -> Flow {
        Flow {
            page: Page::Getting,
            here: None,
            rejoin,
            camera: Camera::Unknown,
            camera_allowed,
            app: app.to_string(),
            text: String::new(),
            problem: String::new(),
            busy: true,
            restore_checked: false,
            getting_line: w("plenty_core_join_looking"),
            got_title: String::new(),
            got_line: String::new(),
        }
    }

    /// The apps here answered: the first page ("Join again?", "Use Plenty Connect?", or the two ways).
    pub fn found(&mut self, here: Option<JoinedHere>) -> Effect {
        if self.page != Page::Getting || !self.busy || !self.got_title.is_empty() {
            return Effect::Nothing;
        }
        self.busy = false;
        self.page = first_page(false, self.rejoin.as_ref(), here.as_ref()).unwrap_or(Page::Ways);
        self.here = here;
        Effect::Show
    }

    /// Whether this app's "came back after a fresh install" check passes (`family.toml`'s `restore_checked`): only
    /// then does "Use Plenty Connect?" promise "everything of yours comes straight down" (plan 1.8).
    pub fn set_restore_checked(&mut self, checked: bool) {
        self.restore_checked = checked;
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

    fn getting(&mut self, line: String) {
        self.busy = true;
        self.problem.clear();
        self.page = Page::Getting;
        self.getting_line = line;
    }

    fn house(&self) -> Option<String> {
        self.here
            .as_ref()
            .map(|h| h.house.clone())
            .or_else(|| self.rejoin.as_ref().map(|r| r.house.clone()))
            .filter(|h| !h.is_empty())
    }

    /// A tap.
    pub fn tap(&mut self, t: Tap) -> Effect {
        if self.busy {
            // nothing goes backwards while it works, Back included
            return Effect::Nothing;
        }
        match (self.page, t) {
            (Page::Use, Tap::UseYes) | (Page::Rejoin, Tap::RejoinYes) => {
                let line = match self.house() {
                    Some(h) => fill("plenty_core_join_getting", &[&h]),
                    None => w("plenty_core_join_looking"),
                };
                self.getting(line);
                Effect::UseHere
            }
            (Page::Use, Tap::UseNo) => {
                self.page = Page::Ways;
                self.problem.clear();
                Effect::Show
            }
            (Page::Rejoin, Tap::RejoinNo) | (Page::Rejoin, Tap::Back) => Effect::Close,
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
                    self.getting(w("plenty_core_join_joining_any"));
                    Effect::Join(t)
                }
            }
            (Page::Ways, Tap::Back) if self.rejoin.is_some() => {
                self.page = Page::Rejoin;
                self.problem.clear();
                Effect::Show
            }
            (Page::Ways, Tap::Back) if self.here.is_some() => {
                self.page = Page::Use;
                self.problem.clear();
                Effect::Show
            }
            (Page::Ways, Tap::Back) | (Page::Use, Tap::Back) => Effect::Close,
            (Page::GotIt, Tap::GotIt) | (Page::GotIt, Tap::Back) => Effect::Home,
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
                self.getting(w("plenty_core_join_joining_any"));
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

    /// The runner's next step, in words ("Getting your things from Home…").
    pub fn progress(&mut self, line: &str) -> Effect {
        if self.page != Page::Getting || !self.busy {
            return Effect::Nothing;
        }
        self.getting_line = line.to_string();
        Effect::Show
    }

    /// The runner finished: Got it with the honest result, or the problem on the two ways' page (never the
    /// first-open screen).
    pub fn done(&mut self, result: Result<Joined, String>) -> Effect {
        match result {
            Ok(j) => {
                self.busy = false;
                self.page = Page::GotIt;
                self.got_title = if j.house.is_empty() {
                    w("plenty_core_join_got_it")
                } else {
                    fill("plenty_core_join_got_title", &[&j.house])
                };
                self.got_line = match (&j.problem, j.brought_back) {
                    (Some(p), _) => fill("plenty_core_join_got_problem", &[p]),
                    (None, 0) => w("plenty_core_join_got_none"),
                    (None, 1) => w("plenty_core_join_got_one"),
                    (None, n) => fill("plenty_core_join_got_count", &[&n.to_string()]),
                };
                // what came down but can't go into the phone yet, in the app's words (Plenty Core 0.34.6)
                if let Some(waiting) = j.waiting.as_deref().filter(|t| !t.trim().is_empty()) {
                    self.got_line = format!("{}\n\n{waiting}", self.got_line);
                }
            }
            Err(p) => self.failed(&p),
        }
        Effect::Show
    }

    /// What was tried didn't work (not a join link; no app here could give a code; the server said no): back to
    /// the two ways, saying why, so Scan and Paste are both there.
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
                let body = if self.restore_checked {
                    s.body
                } else {
                    fill("plenty_core_use_connect_body_plain", &[&h.app, &h.house])
                };
                (
                    s.title,
                    body,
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
        let rejoin_house = self
            .rejoin
            .as_ref()
            .map(|r| r.house.clone())
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| w("plenty_connect"));
        let rejoin_body = match self.rejoin.as_ref().map(|r| r.why) {
            Some(RejoinWhy::Replaced) => fill("plenty_core_join_rejoin_replaced", &[&rejoin_house]),
            Some(RejoinWhy::KeyUnchecked) => fill("plenty_core_join_rejoin_key", &[&rejoin_house]),
            Some(RejoinWhy::Removed) => fill("plenty_core_join_rejoin_body", &[&rejoin_house]),
            None => String::new(),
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
            getting_line: self.getting_line.clone(),
            got_title: self.got_title.clone(),
            got_line: self.got_line.clone(),
            got_it: w("plenty_core_join_got_it"),
            rejoin_title: w("plenty_core_join_rejoin_title"),
            rejoin_body,
            rejoin_yes: w("plenty_core_join_rejoin_yes"),
            rejoin_no: w("plenty_core_join_rejoin_no"),
        }
    }
}

/// A step's words from the runner, from any thread ("Getting your things from Home…").
pub type Progress = Box<dyn Fn(String) + Send + 'static>;
/// The runner's one answer, from any thread: joined (with what came down), or the problem in words.
pub type Done = Box<dyn FnOnce(Result<Joined, String>) + Send + 'static>;

/// What the flow needs from the app and the phone. On Android `plenty_shell::join::ShellJoin` is one, made from
/// the shell's phone and the app's [`plenty_sync::round::SyncApp`]; a computer build can give its own (or none: no
/// Join there). Everything slow is asynchronous: it answers through `then` and `done`, from any thread, and never
/// holds the screen.
pub trait Host {
    /// Whether this app is joined already (then the flow opens only to join again).
    fn joined(&self) -> bool;
    /// The server took this app off, or its key couldn't be checked: "Join again?".
    fn needs_rejoin(&self) -> Option<Rejoin> {
        None
    }
    /// The app (or the Plenty Connect app) joined on this phone, for "Use Plenty Connect?", asked off the screen's
    /// thread.
    fn joined_here(&self, then: Box<dyn FnOnce(Option<JoinedHere>) + Send + 'static>);
    /// Whether the app may use the camera already.
    fn camera_allowed(&self) -> bool;
    /// Opens the QR scanner with `prompt` over the camera; `then` gets what came back (on any thread).
    fn scan(&self, prompt: String, then: Box<dyn FnOnce(Scanned) + Send + 'static>);
    /// The clipboard's text, if any.
    fn clipboard(&self) -> Option<String>;
    /// Joins through the apps here (the donor order), then runs the first round; `done` gets the one answer.
    fn use_here(&self, progress: Progress, done: Done);
    /// Joins with a scanned or pasted text, then runs the first round; `done` gets the one answer (not a join link:
    /// the words say so).
    fn join(&self, text: &str, progress: Progress, done: Done);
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
    /// Whether the app's restore check passes (`family.toml`'s `restore_checked`), for the words' promise.
    fn restore_checked(&self) -> bool {
        false
    }
    /// Join on an app that's joined: its Plenty Connect page instead (TALK-02).
    fn show_connect_page(&self);
    /// After Got it: the app's home, already filled.
    fn home(&self) {}
    /// A line in the phone's log (ids and counts only): why the flow did what it did.
    fn log(&self, _line: &str) {}
}

/// Makes `join_open(&window, host)` (opens Join Plenty Connect; on a joined app, its Plenty Connect page),
/// `join_back(&window)` (the phone's Back while it's open) and `join_close(&window)` for the app's window, over the
/// `PlentyJoin` global and the `JoinStart` piece (Plenty Core 0.33.0; the runner, 0.34.0). The app's `.slint`
/// exports `PlentyJoin` (`PlentyWindow` draws `JoinStart` over everything while it's open, with the app's
/// screens hidden, from Plenty Core 0.34.7); its Back adds one while `PlentyJoin.open` and calls
/// `PlentyJoin.tapped("back")`. The page closes only when the runner has answered and Got it is tapped, or when the
/// person chooses not to join now.
///
/// ```ignore
/// slint::include_modules!();
/// plenty_ui::join_glue!(NotesWindow);
/// // first open's Join Plenty Connect, and Settings' `Tapped::Join`:
/// join_open(&win, Rc::new(plenty_shell::join::ShellJoin::new(phone, &w("app_name"), sync_app)));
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
            // titles and buttons never end on one word alone (Plenty Core 0.34.8, §0c A6)
            g.set_use_yes($crate::words::no_lone_word(&v.use_yes).into());
            g.set_use_no($crate::words::no_lone_word(&v.use_no).into());
            g.set_title($crate::words::no_lone_word(&v.title).into());
            g.set_body(v.body.into());
            g.set_where_from(v.where_from.into());
            g.set_scan($crate::words::no_lone_word(&v.scan).into());
            g.set_scan_info(v.scan_info.into());
            g.set_camera_line(v.camera_line.into());
            g.set_paste_label(v.paste_label.into());
            g.set_paste_hint(v.paste_hint.into());
            g.set_paste($crate::words::no_lone_word(&v.paste).into());
            g.set_join($crate::words::no_lone_word(&v.join).into());
            g.set_text(v.text.into());
            g.set_problem(v.problem.into());
            g.set_busy(v.busy);
            g.set_camera_title($crate::words::no_lone_word(&v.camera_title).into());
            g.set_camera_body(v.camera_body.into());
            g.set_camera_go($crate::words::no_lone_word(&v.camera_go).into());
            g.set_camera_not_now($crate::words::no_lone_word(&v.camera_not_now).into());
            g.set_getting_line(v.getting_line.into());
            g.set_got_title(v.got_title.into());
            g.set_got_line(v.got_line.into());
            g.set_got_it(v.got_it.into());
            g.set_rejoin_title(v.rejoin_title.into());
            g.set_rejoin_body(v.rejoin_body.into());
            g.set_rejoin_yes(v.rejoin_yes.into());
            g.set_rejoin_no(v.rejoin_no.into());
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

        /// The runner's progress and answer, carried back to the screen's thread.
        #[allow(dead_code)]
        fn plenty_join_runner(
            w: &$window,
        ) -> ($crate::join_start::Progress, $crate::join_start::Done) {
            use slint::ComponentHandle;
            let weak = w.as_weak();
            let weak2 = w.as_weak();
            let progress: $crate::join_start::Progress = Box::new(move |line: String| {
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak.upgrade() {
                        if plenty_join_with(|f| f.progress(&line))
                            == Some($crate::join_start::Effect::Show)
                        {
                            plenty_join_show(&w);
                        }
                    }
                });
            });
            let done: $crate::join_start::Done = Box::new(move |result| {
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(w) = weak2.upgrade() else { return };
                    if let Some(host) = plenty_join_host() {
                        host.log(&match &result {
                            Ok(j) => format!("join: got it, brought back {}", j.brought_back),
                            Err(_) => "join: didn't join, the page says why".to_string(),
                        });
                    }
                    if plenty_join_with(|f| f.done(result)).is_some() {
                        plenty_join_show(&w);
                    }
                });
            });
            (progress, done)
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
                Effect::Close => {
                    host.log("join: closed without joining");
                    join_close(w);
                }
                Effect::Home => {
                    join_close(w);
                    host.home();
                }
                Effect::UseHere => {
                    plenty_join_show(w);
                    let (progress, done) = plenty_join_runner(w);
                    host.use_here(progress, done);
                }
                Effect::ReadClipboard => {
                    let clip = host.clipboard();
                    if let Some(next) = plenty_join_with(|f| f.pasted(clip)) {
                        plenty_join_do(w, next);
                    }
                }
                Effect::Join(text) => {
                    plenty_join_show(w);
                    let (progress, done) = plenty_join_runner(w);
                    host.join(&text, progress, done);
                }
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

        /// Opens Join Plenty Connect (first open's Join Plenty Connect, Settings' `Tapped::Join`): "Join again?"
        /// when the server took this app off; else, after asking the apps here (the loading bar shows meanwhile),
        /// "Use Plenty Connect?" when one is joined, or Scan and Paste. On a joined app, its Plenty Connect page.
        #[allow(dead_code)]
        pub(crate) fn join_open(w: &$window, host: std::rc::Rc<dyn $crate::join_start::Host>) {
            use slint::ComponentHandle;
            let rejoin = host.needs_rejoin();
            if host.joined() && rejoin.is_none() {
                host.log("join: already joined, showing its Plenty Connect page");
                host.show_connect_page();
                return;
            }
            let mut flow =
                $crate::join_start::Flow::looking(rejoin, host.camera_allowed(), &host.app_name());
            flow.set_restore_checked(host.restore_checked());
            PLENTY_JOIN_FLOW.with(|f| *f.borrow_mut() = Some((flow, host.clone())));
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
            let weak = w.as_weak();
            host.joined_here(Box::new(move |here| {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak.upgrade() {
                        if plenty_join_with(|f| f.found(here))
                            == Some($crate::join_start::Effect::Show)
                        {
                            plenty_join_show(&w);
                        }
                    }
                });
            }));
        }

        /// The phone's Back while Join Plenty Connect is open: a page back, or closed (never while it works).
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
        assert!(Flow::start(true, None, Some(here()), true, "Plenty Notes").is_none());
        assert!(Flow::start(true, None, None, true, "Plenty Notes").is_none());
        // another app joined here: Use Plenty Connect?, naming the household and the person
        let mut f = Flow::start(false, None, Some(here()), false, "Plenty Notes").unwrap();
        assert_eq!(f.page(), Page::Use);
        let v = f.view("Notes", &["Notes and folders".into()]);
        assert_eq!(v.use_title, "Use Plenty Connect?");
        assert!(v.use_body.contains("Plenty Family"), "{}", v.use_body);
        assert!(v.use_as.contains("Declan"));
        assert_eq!(v.use_card, "What Notes syncs");
        // one tap joins through it, and the page stays up getting your things
        assert_eq!(f.tap(Tap::UseYes), Effect::UseHere);
        assert!(f.view("Notes", &[]).busy);
        assert_eq!(f.page(), Page::Getting);
        assert_eq!(
            f.view("Notes", &[]).getting_line,
            "Getting your things from Plenty Family…"
        );
        // taps while it works do nothing, Back included: nothing goes backwards
        assert_eq!(f.tap(Tap::UseNo), Effect::Nothing);
        assert_eq!(f.tap(Tap::Back), Effect::Nothing);
        // it couldn't: the two ways, saying why
        f.done(Err("Couldn't ask the other Plenty app.".into()));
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
        let mut f = Flow::start(false, None, Some(here()), false, "Plenty Notes").unwrap();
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
        let mut g = Flow::start(false, None, None, false, "Plenty Notes").unwrap();
        assert_eq!(g.page(), Page::Ways);
        assert_eq!(g.tap(Tap::Back), Effect::Close);
    }

    #[test]
    fn the_camera_is_asked_for_only_when_scan_is_tapped() {
        let mut f = Flow::start(false, None, None, false, "Plenty Notes").unwrap();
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
        let mut allowed = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        assert_eq!(allowed.tap(Tap::Scan), Effect::OpenScanner);
    }

    #[test]
    fn camera_refused_or_missing_keeps_paste_and_says_so() {
        let mut f = Flow::start(false, None, None, false, "Plenty Notes").unwrap();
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
        let mut g = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        g.tap(Tap::Scan);
        assert_eq!(g.scanned(Scanned::NoCamera), Effect::Show);
        let v = g.view("Notes", &[]);
        assert!(v.scan.is_empty());
        assert!(!v.camera_line.is_empty());
        assert_eq!(g.tap(Tap::Scan), Effect::Nothing);
        assert_eq!(v.paste, "Paste");
        // backing out of the scanner changes nothing
        let mut h = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        h.tap(Tap::Scan);
        assert_eq!(h.scanned(Scanned::Cancelled), Effect::Show);
        assert!(h.view("Notes", &[]).camera_line.is_empty());
    }

    #[test]
    fn a_scanned_code_and_a_pasted_link_go_the_same_way() {
        let link =
            "plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP&h=http%3A%2F%2Fnas.lan";
        let mut scan = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        scan.tap(Tap::Scan);
        let scanned = scan.scanned(Scanned::Read(format!("{link}\n")));
        let mut paste = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        assert_eq!(paste.tap(Tap::Paste), Effect::ReadClipboard);
        assert_eq!(paste.pasted(Some(format!("  {link} "))), Effect::Show);
        assert_eq!(paste.view("Notes", &[]).text, link);
        let pasted = paste.tap(Tap::Join);
        assert_eq!(scanned, Effect::Join(link.to_string()));
        assert_eq!(scanned, pasted);
        // typed by hand, the same
        let mut typed = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        typed.typed(link);
        assert_eq!(typed.tap(Tap::Join), pasted);
        // not a join link: the app says so, and both ways are still there
        typed.done(Err(String::new()));
        let v = typed.view("Notes", &[]);
        assert_eq!(v.problem, word("plenty_connect_bad_link"));
        assert_eq!(v.scan, "Scan the QR code");
        // nothing in the box, or on the clipboard
        let mut empty = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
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
            let f =
                Flow::start(false, None, joined_here.then(here), false, "Plenty Notes").unwrap();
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
                    &v.got_it,
                    &v.rejoin_title,
                    &v.rejoin_yes,
                    &v.rejoin_no,
                    &v.getting_line,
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
            ("got_it", Tap::GotIt),
            ("rejoin_yes", Tap::RejoinYes),
            ("rejoin_no", Tap::RejoinNo),
            ("back", Tap::Back),
        ] {
            assert_eq!(Tap::from_id(id), Some(t));
        }
        assert_eq!(Tap::from_id("nonsense"), None);
    }

    fn joined(n: usize, problem: Option<&str>) -> Joined {
        Joined {
            house: "Plenty Family".into(),
            brought_back: n,
            problem: problem.map(str::to_string),
            waiting: None,
        }
    }

    #[test]
    fn the_getting_line_counts_with_commas() {
        assert_eq!(
            getting_count("Home", 1240),
            "Getting your things from Home… 1,240 brought in so far"
        );
        assert!(getting_count("Home", 7).ends_with("… 7 brought in so far"));
        assert!(getting_count("Home", 1_234_567).contains("1,234,567"));
    }

    #[test]
    fn the_getting_line_says_how_many_of_how_many_once_the_server_counts() {
        assert_eq!(
            getting_of("Home", 1240, Some(5120)),
            "Getting your things from Home… 1,240 of 5,120 brought in"
        );
        // an older server gives no total
        let old = getting_of("Home", 1240, None);
        assert_eq!(old, getting_count("Home", 1240));
        // never fewer in all than have come
        let few = getting_of("Home", 900, Some(800));
        assert!(few.ends_with("900 of 900 brought in"), "{few}");
    }

    #[test]
    fn got_it_says_what_is_waiting() {
        let mut f = Flow::start(false, None, Some(here()), false, "Plenty Talk").unwrap();
        assert_eq!(f.tap(Tap::UseYes), Effect::UseHere);
        let mut j = joined(14, None);
        j.waiting = Some("120 texts are waiting.".into());
        f.done(Ok(j));
        let line = f.view("Talk", &[]).got_line;
        assert!(
            line.starts_with(&fill("plenty_core_join_got_count", &["14"])),
            "{line}"
        );
        assert!(line.ends_with("\n\n120 texts are waiting."), "{line}");
    }

    #[test]
    fn yes_leads_to_getting_then_got_it_and_never_back() {
        let mut f = Flow::start(false, None, Some(here()), false, "Plenty Notes").unwrap();
        assert_eq!(f.tap(Tap::UseYes), Effect::UseHere);
        assert_eq!(f.page(), Page::Getting);
        // the runner's steps change the line, on the same page
        assert_eq!(f.progress("Joining Plenty Family…"), Effect::Show);
        assert_eq!(f.view("Notes", &[]).getting_line, "Joining Plenty Family…");
        // no Close before done
        for t in [Tap::Back, Tap::UseNo, Tap::Join, Tap::GotIt] {
            assert_eq!(f.tap(t), Effect::Nothing);
        }
        assert_eq!(f.done(Ok(joined(14, None))), Effect::Show);
        assert_eq!(f.page(), Page::GotIt);
        let v = f.view("Notes", &[]);
        assert_eq!(v.got_title, "You're on Plenty Family");
        assert_eq!(v.got_line, "Brought back 14 things.");
        assert!(!v.busy);
        // Got it (or Back) goes to the app's home, never first open
        assert_eq!(f.clone().tap(Tap::Back), Effect::Home);
        assert_eq!(f.tap(Tap::GotIt), Effect::Home);
    }

    #[test]
    fn got_it_is_honest() {
        let mut f = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        f.typed(
            "plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP&h=http%3A%2F%2Fnas.lan",
        );
        assert!(matches!(f.tap(Tap::Join), Effect::Join(_)));
        assert_eq!(f.page(), Page::Getting);
        let mut one = f.clone();
        one.done(Ok(joined(1, None)));
        assert_eq!(one.view("Notes", &[]).got_line, "Brought back 1 thing.");
        let mut none = f.clone();
        none.done(Ok(joined(0, None)));
        assert!(none
            .view("Notes", &[])
            .got_line
            .starts_with("Nothing to bring back"));
        f.done(Ok(joined(
            3,
            Some("Can't reach the server at 10.0.0.2:8787."),
        )));
        let v = f.view("Notes", &[]);
        assert!(
            v.got_line.contains("10.0.0.2:8787") && v.got_line.starts_with("Joined."),
            "{}",
            v.got_line
        );
    }

    #[test]
    fn a_failure_stays_on_the_join_page_with_its_words() {
        let mut f = Flow::start(false, None, None, true, "Plenty Notes").unwrap();
        f.typed(
            "plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP&h=http%3A%2F%2Fnas.lan",
        );
        f.tap(Tap::Join);
        f.done(Err("Can't reach the server at 127.0.0.1:8787.".into()));
        assert_eq!(f.page(), Page::Ways);
        let v = f.view("Notes", &[]);
        assert!(v.problem.contains("127.0.0.1:8787") && !v.busy);
        assert_eq!(v.scan, "Scan the QR code");
    }

    #[test]
    fn looking_first_then_the_page_for_what_is_here() {
        let mut f = Flow::looking(None, false, "Plenty Notes");
        assert_eq!(f.page(), Page::Getting);
        let v = f.view("Notes", &[]);
        assert!(v.busy && v.getting_line.starts_with("Looking for Plenty Connect"));
        assert_eq!(f.tap(Tap::Back), Effect::Nothing);
        assert_eq!(f.found(Some(here())), Effect::Show);
        assert_eq!(f.page(), Page::Use);
        // an answer that comes late changes nothing
        assert_eq!(f.found(None), Effect::Nothing);
        let mut g = Flow::looking(None, false, "Plenty Notes");
        g.found(None);
        assert_eq!(g.page(), Page::Ways);
    }

    #[test]
    fn a_removed_app_opens_on_join_again() {
        let off = Rejoin {
            house: "Plenty Family".into(),
            why: RejoinWhy::Removed,
        };
        let mut f = Flow::looking(Some(off.clone()), false, "Plenty Notes");
        f.found(Some(here()));
        assert_eq!(f.page(), Page::Rejoin);
        let v = f.view("Notes", &[]);
        assert_eq!(
            v.rejoin_body,
            "This phone was taken off Plenty Family. Join again?"
        );
        assert_eq!(v.rejoin_yes, "Join again");
        // one tap asks the apps here
        assert_eq!(f.tap(Tap::RejoinYes), Effect::UseHere);
        assert_eq!(f.page(), Page::Getting);
        // none could give a code: the two ways, saying so plainly, and Back returns to Join again
        f.done(Err(word("plenty_core_join_no_donor").to_string()));
        assert_eq!(f.page(), Page::Ways);
        assert!(f
            .view("Notes", &[])
            .problem
            .starts_with("No Plenty app on this phone could get a code"));
        assert_eq!(f.tap(Tap::Back), Effect::Show);
        assert_eq!(f.page(), Page::Rejoin);
        assert_eq!(f.tap(Tap::RejoinNo), Effect::Close);
        // joined and not taken off: no flow (the app's Plenty Connect page opens instead)
        assert!(Flow::start(true, None, Some(here()), false, "Plenty Notes").is_none());
        assert_eq!(
            Flow::start(true, Some(off), None, false, "Plenty Notes").map(|f| f.page()),
            Some(Page::Rejoin)
        );
    }

    #[test]
    fn the_promise_follows_the_restore_check() {
        let mut f = Flow::start(false, None, Some(here()), false, "Plenty Notes").unwrap();
        assert!(f
            .view("Notes", &[])
            .use_body
            .contains("your things come down from Plenty Connect"));
        f.set_restore_checked(true);
        assert!(f
            .view("Notes", &[])
            .use_body
            .contains("everything of yours comes straight down"));
    }
}
