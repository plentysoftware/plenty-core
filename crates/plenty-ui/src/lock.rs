//! App lock (the Kotlin apps: Fossify's lock, `AppLockManager` and the security dialog's tabs, with Plenty's
//! `PlentyHash`): whether the app locks now, and what each PIN or pattern typed means: setting one (typed twice),
//! opening the app, or turning the lock off. Kept exactly as 0.20.4's `Prefs` keep it, so a lock set there carries
//! over. Fingerprint locks open through Android's own prompt (plenty-shell). Nothing typed is kept or logged.

use plenty_crypto::applock;
use serde_json::{json, Map, Value as Json};

use crate::words::{fill, word};

/// After this many wrong tries, the first wait (Fossify's `MAX_PASSWORD_RETRY_COUNT`).
pub const MAX_TRIES: i64 = 3;
/// The waits, in seconds, that grow with each wrong try after the first [`MAX_TRIES`] (Plenty Core 0.35.0; the
/// Standard 5.0.1 §8.12, outside review SEC-04): 30 seconds, then 5 minutes, then 30 minutes; one more wrong try
/// and the phone's own unlock is asked for ([`Outcome::PhoneUnlock`]), or 30 minutes again on a phone without a
/// screen lock. Kept with the lock, so closing the app doesn't start them again.
pub const WAITS: [i64; 3] = [30, 300, 1_800];
/// The first wait, in seconds (was Fossify's 5 before Plenty Core 0.35.0).
pub const WAIT_SECONDS: i64 = 30;
/// The fewest digits in a new PIN (Plenty Core 0.35.0, SEC-04). A PIN set before, of four digits or more, keeps
/// working.
pub const NEW_PIN: usize = 6;

/// How the lock opens (Fossify's `PROTECTION_PATTERN`, `_PIN`, `_FINGERPRINT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A pattern on three by three dots.
    Pattern,
    /// A PIN of at least 4 digits.
    Pin,
    /// The phone's fingerprint (Android's prompt).
    Fingerprint,
}

impl Kind {
    /// From the kept number.
    pub fn from_number(n: i64) -> Kind {
        match n {
            0 => Kind::Pattern,
            2 => Kind::Fingerprint,
            _ => Kind::Pin,
        }
    }

    /// As kept.
    pub fn number(self) -> i64 {
        match self {
            Kind::Pattern => 0,
            Kind::Pin => 1,
            Kind::Fingerprint => 2,
        }
    }
}

/// The lock, as 0.20.4's `Prefs` keep it (this phone's own: never in an export or a settings file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lock {
    /// App lock is on.
    pub on: bool,
    /// The PIN's or pattern's kept hash (`p2:…`, or an old plain SHA-1); empty for a fingerprint lock.
    pub hash: String,
    /// How it opens.
    pub kind: Kind,
    /// Lock after (ms away from the app).
    pub after_ms: i64,
    /// When it was last opened, or last left while open (ms).
    pub last_unlock: i64,
    /// Wrong tries in a row.
    pub tries: i64,
    /// When the wait after too many began (ms), or 0.
    pub wait_from: i64,
    /// How many waits have begun since the lock last opened (Plenty Core 0.35.0): 1 is 30 seconds, 2 five minutes,
    /// 3 thirty minutes; past [`WAITS`], the phone's own unlock.
    pub level: i64,
}

impl Default for Lock {
    fn default() -> Lock {
        Lock {
            on: false,
            hash: String::new(),
            kind: Kind::Pin,
            after_ms: 30_000,
            last_unlock: 0,
            tries: 0,
            wait_from: 0,
            level: 0,
        }
    }
}

const ON: &str = "app_password_protection";
const HASH: &str = "app_password_hash";
const KIND: &str = "app_protection_type";
const AFTER: &str = "unlock_timeout_duration_ms";
const LAST: &str = "last_unlock_timestamp_ms";
const TRIES: &str = "password_retry_count";
const WAIT: &str = "password_count_down_start_ms";
const LEVEL: &str = "password_wait_level";

impl Lock {
    /// From 0.20.4's `Prefs` (or the app's own copy of these keys).
    pub fn from_prefs(p: &Map<String, Json>) -> Lock {
        let d = Lock::default();
        let int = |k: &str, or: i64| p.get(k).and_then(Json::as_i64).unwrap_or(or);
        Lock {
            on: p.get(ON).and_then(Json::as_bool).unwrap_or(false),
            hash: p.get(HASH).and_then(Json::as_str).unwrap_or("").to_string(),
            kind: Kind::from_number(int(KIND, 1)),
            after_ms: int(AFTER, d.after_ms).max(0),
            last_unlock: int(LAST, 0),
            tries: int(TRIES, 0).max(0),
            wait_from: int(WAIT, 0),
            level: int(LEVEL, 0).max(0),
        }
    }

    /// As kept (the same keys).
    pub fn to_prefs(&self) -> Map<String, Json> {
        let mut m = Map::new();
        m.insert(ON.into(), json!(self.on));
        m.insert(HASH.into(), json!(self.hash));
        m.insert(KIND.into(), json!(self.kind.number()));
        m.insert(AFTER.into(), json!(self.after_ms));
        m.insert(LAST.into(), json!(self.last_unlock));
        m.insert(TRIES.into(), json!(self.tries));
        m.insert(WAIT.into(), json!(self.wait_from));
        m.insert(LEVEL.into(), json!(self.level));
        m
    }

    /// Whether the app locks as it comes back (or opens) at `now`: on, and away longer than Lock after.
    pub fn locks(&self, now: i64) -> bool {
        self.on && now - self.last_unlock > self.after_ms
    }

    /// The app was left while open: Lock after counts from now.
    pub fn left(&mut self, now: i64) {
        if self.on {
            self.last_unlock = now;
        }
    }

    /// The wait the current level asks for, in seconds.
    fn wait_seconds(&self) -> i64 {
        let i = usize::try_from(self.level.max(1) - 1).unwrap_or(0);
        WAITS
            .get(i)
            .or(WAITS.last())
            .copied()
            .unwrap_or(WAIT_SECONDS)
    }

    /// Seconds still to wait after too many wrong tries (0: none). A lock kept by Plenty Core 0.34.9 or older with
    /// its tries used up starts the first wait at the first look, as Fossify did. A clock turned back never makes
    /// the wait longer than it was.
    pub fn wait(&mut self, now: i64) -> i64 {
        if self.wait_from == 0 && self.level == 0 && self.tries >= MAX_TRIES {
            self.level = 1;
            self.wait_from = now;
        }
        if self.wait_from == 0 {
            return 0;
        }
        if self.wait_from > now {
            self.wait_from = now;
        }
        let left = self.wait_seconds() * 1000 - (now - self.wait_from);
        if left > 0 {
            left / 1000 + i64::from(left % 1000 > 0)
        } else {
            // the wait is over; the next wrong try waits longer
            self.wait_from = 0;
            0
        }
    }

    /// Whether only the phone's own unlock opens the app now (Plenty Core 0.35.0): every wait has been used up.
    /// The app's PIN or pattern isn't asked for until it has.
    pub fn needs_phone(&self) -> bool {
        self.level > WAITS.len() as i64
    }

    /// One more wrong try at `now`: whether a wait (or the phone's own unlock) follows. The first [`MAX_TRIES`]
    /// wrong tries in a row wait 30 seconds; each wrong try after that waits longer.
    fn wrong(&mut self, now: i64) {
        self.tries += 1;
        if self.level > 0 || self.tries >= MAX_TRIES {
            self.level += 1;
            self.wait_from = if self.needs_phone() && phone_unlock_ready() {
                0
            } else {
                now
            };
        }
    }

    fn opened(&mut self, now: i64) {
        self.last_unlock = now;
        self.tries = 0;
        self.wait_from = 0;
        self.level = 0;
    }
}

/// The words for a wait of `secs` seconds still to go: seconds up to a minute, minutes after.
pub fn wait_words(secs: i64) -> String {
    if secs > 60 {
        let mins = secs / 60 + i64::from(secs % 60 > 0);
        fill("plenty_core_lock_too_many_minutes", &[&mins.to_string()])
    } else {
        fill("plenty_core_lock_too_many", &[&secs.to_string()])
    }
}

/// What App lock asks the phone for, set by the shell (`plenty_shell::phone::Phone::kept`, Plenty Core 0.35.0):
/// whether the phone has a screen lock of its own, and Android's prompt taking a fingerprint, a face or the phone's
/// own PIN, pattern or password (`BIOMETRIC_WEAK | DEVICE_CREDENTIAL`), which answers once.
pub type PhoneAsk = fn(Box<dyn FnOnce(bool) + Send + 'static>);

static PHONE: std::sync::OnceLock<(fn() -> bool, PhoneAsk)> = std::sync::OnceLock::new();

/// Sets how App lock asks for the phone's own unlock (the shell does this; once is enough).
pub fn set_phone_unlock(ready: fn() -> bool, ask: PhoneAsk) {
    let _ = PHONE.set((ready, ask));
}

/// Whether the phone's own unlock can be asked for here: the shell has said how, and the phone has a screen lock.
/// Off the phone (and on a phone with no screen lock, as the test emulators) it's false.
pub fn phone_unlock_ready() -> bool {
    PHONE.get().is_some_and(|(ready, _)| ready())
}

/// Asks for the phone's own unlock; `done` hears whether it opened, once. False (and `done` never called) when it
/// can't be asked for here.
pub fn ask_phone_unlock(done: Box<dyn FnOnce(bool) + Send + 'static>) -> bool {
    match PHONE.get() {
        Some((_, ask)) => {
            ask(done);
            true
        }
        None => false,
    }
}

/// What the PIN pad or pattern is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Opening the app.
    Open,
    /// Turning App lock on: a new PIN or pattern, typed twice.
    TurnOn,
    /// Turning it off: the current one first.
    TurnOff,
}

/// Where App lock hears the screen's comings and goings: how many times it has come back from the background, and
/// when it last left (ms since 1970). The shell sets it (`plenty_shell::phone::Phone::kept`, Plenty Core 0.34.8), so
/// Lock again after follows Android's Stop and Start in every app; off the phone it's never set.
static AWAY: std::sync::OnceLock<AwaySource> = std::sync::OnceLock::new();

/// What the shell gives App lock: comebacks so far, and when the screen last left.
pub type AwaySource = fn() -> Option<(u64, i64)>;

/// Sets where App lock hears the screen come and go (the shell does this; once is enough, later calls do nothing).
pub fn set_away_source(read: AwaySource) {
    let _ = AWAY.set(read);
}

/// How many times the screen has come back, and when it last left, if the shell has said.
pub fn away_now() -> Option<(u64, i64)> {
    AWAY.get().and_then(|read| read())
}

/// Whether the app locks now because its screen came back (Plenty Core 0.34.8): `seen` is the count of comebacks
/// already handled (`None` the first time, which only notes it, as a cold start locks by itself), `starts` the count
/// now, `left` when the screen last went away. True once per comeback, when App lock is on, the lock screen isn't up
/// already and the app was away longer than Lock again after.
///
/// ```
/// use plenty_ui::lock::{came_back, Lock};
/// let lock = Lock { on: true, after_ms: 60_000, ..Lock::default() };
/// let mut seen = None;
/// assert!(!came_back(&lock, &mut seen, 0, 0, 1_000, false), "the first look only notes the count");
/// assert!(came_back(&lock, &mut seen, 1, 1_000, 200_000, false), "away 199 s, Lock again after 1 minute");
/// assert!(!came_back(&lock, &mut seen, 1, 1_000, 200_500, false), "once per comeback");
/// ```
pub fn came_back(
    lock: &Lock,
    seen: &mut Option<u64>,
    starts: u64,
    left: i64,
    now: i64,
    showing: bool,
) -> bool {
    let first = seen.is_none();
    let new = seen.is_some_and(|s| starts > s);
    *seen = Some(starts);
    if first || !new {
        return false;
    }
    locks_on_return(lock, left, now, showing)
}

/// Whether the app locks as it comes back from the background, left at `left` (ms since 1970): App lock is on, the
/// lock screen isn't up already, nothing holds it off ([`hold`]: a call screen) and the app was away longer than
/// Lock again after. The rule [`came_back`] and `lock_glue!`'s Android Start both use (Plenty Core 0.34.9).
///
/// ```
/// use plenty_ui::lock::{locks_on_return, Lock};
/// let lock = Lock { on: true, after_ms: 60_000, ..Lock::default() };
/// assert!(locks_on_return(&lock, 1_000, 200_000, false), "away 199 s, Lock again after 1 minute");
/// assert!(!locks_on_return(&lock, 1_000, 30_000, false), "away 29 s");
/// assert!(!locks_on_return(&lock, 1_000, 200_000, true), "already showing");
/// ```
pub fn locks_on_return(lock: &Lock, left: i64, now: i64, showing: bool) -> bool {
    lock.on && !showing && !held() && left > 0 && now - left > lock.after_ms
}

/// Held off: App lock never opens over the screen while this is on (Plenty Core 0.34.9).
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Holds App lock off while a screen that must never be covered is up (Plenty Talk's call screen, over the phone's
/// own lock screen), and lets it go again after: `hold(true)` as it opens, `hold(false)` as it closes.
pub fn hold(on: bool) {
    HELD.store(on, std::sync::atomic::Ordering::SeqCst);
}

/// Whether something holds App lock off now ([`hold`]).
pub fn held() -> bool {
    HELD.load(std::sync::atomic::Ordering::SeqCst)
}

/// What runs as the app comes back from the background: `left` is when it went (ms since 1970).
pub type ReturnHook = Box<dyn Fn(i64) + Send + Sync>;

/// The hook `lock_glue!` sets, which the shell calls on Android's Start (Plenty Core 0.34.9).
static ON_RETURN: std::sync::Mutex<Option<ReturnHook>> = std::sync::Mutex::new(None);

/// Sets what runs as the app comes back from the background (`lock_glue!`'s `wire_lock` does; the last one set is
/// the one that runs).
pub fn on_return(hook: impl Fn(i64) + Send + Sync + 'static) {
    *ON_RETURN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(hook));
}

/// Everything else that runs as the app comes back (Plenty Core 0.34.9): a page that shows what may have changed
/// while the app was away (a permission given in Android's settings), checked again.
static ON_COMEBACK: std::sync::Mutex<Vec<ReturnHook>> = std::sync::Mutex::new(Vec::new());

/// Adds something to run each time the app comes back from the background, after App lock's own (the Plenty Connect
/// page checking again whether a permission it names is still missing). Each one added runs; add it once. Since
/// Plenty Core 0.35.0 it runs on the screen's event loop after the first frame back, never before it.
pub fn on_comeback(hook: impl Fn(i64) + Send + Sync + 'static) {
    let mut all = ON_COMEBACK.lock().unwrap_or_else(|e| e.into_inner());
    all.push(Box::new(hook));
}

/// The app came back from the background, which it left at `left` (ms since 1970): the shell's `PlentyAway` calls
/// this on Android's Start, before the screen is drawn again, so the lock is up before anything under it shows. The
/// lock's hook runs at once; every [`on_comeback`] hook runs after the first frame back (Plenty Core 0.35.0).
pub fn came_back_now(left: i64) {
    {
        let kept = ON_RETURN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hook) = kept.as_ref() {
            hook(left);
        }
    }
    // everything else waits for the screen (Plenty Core 0.35.0): posted to the event loop, one frame on, so the
    // first frame back is drawn first and nothing slow holds it; App lock's own hook above stays first and at once.
    // With nothing to post through (no lock_glue!, the computer, a test) they run here
    let poster = *POSTER.lock().unwrap_or_else(|e| e.into_inner());
    match poster {
        Some(post) => post(Box::new(move || run_comeback(left))),
        None => run_comeback(left),
    }
}

/// How a job is posted to the screen's event loop, [`COMEBACK_AFTER`] on (`lock_glue!` sets it: Slint's
/// `invoke_from_event_loop` and a one-shot timer).
pub type Poster = fn(Box<dyn FnOnce() + Send>);

static POSTER: std::sync::Mutex<Option<Poster>> = std::sync::Mutex::new(None);

/// Sets how the comeback hooks are posted to the event loop (`lock_glue!`'s `wire_lock`).
pub fn set_poster(post: Poster) {
    *POSTER.lock().unwrap_or_else(|e| e.into_inner()) = Some(post);
}

/// How long the other comeback hooks wait on the event loop: about one frame, so the first frame back comes first.
pub const COMEBACK_AFTER: std::time::Duration = std::time::Duration::from_millis(16);

/// Runs every [`on_comeback`] hook.
fn run_comeback(left: i64) {
    let all = ON_COMEBACK.lock().unwrap_or_else(|e| e.into_inner());
    for hook in all.iter() {
        hook(left);
    }
}

/// A PIN pad or pattern on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    /// What it's for.
    pub purpose: Purpose,
    /// PIN or pattern (a new lock may switch between them).
    pub kind: Kind,
    first: Option<String>,
    /// Whether a fingerprint lock opens with the phone's own unlock (fingerprint, face or the phone's PIN), as it
    /// does wherever the phone has a screen lock (Plenty Core 0.35.0).
    phone: bool,
}

/// What a PIN or pattern typed did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Not right (the words to show; the pad clears).
    Wrong(String),
    /// Wait this many seconds first (the words to show).
    Wait(String),
    /// Every wait used up: only the phone's own unlock opens the app now (the words to show; Plenty Core 0.35.0).
    /// `lock_glue!` shows the one button that asks for it.
    PhoneUnlock(String),
    /// A new one: type it again (the new title).
    Again(String),
    /// The app opens.
    Opened,
    /// App lock is now on (the words to show).
    On(String),
    /// App lock is now off.
    Off,
}

impl Asking {
    /// A new pad: opening or turning off use the lock's own kind; turning on starts with a PIN.
    /// A new lock starts on the phone's own unlock where the phone has a screen lock (Plenty Core 0.35.0; the
    /// Standard 5.0.1 §8.12: preferred to a PIN of the app's own), and on a PIN where it hasn't.
    pub fn new(purpose: Purpose, lock: &Lock) -> Asking {
        let phone = phone_unlock_ready();
        Asking::made(purpose, lock, phone)
    }

    fn made(purpose: Purpose, lock: &Lock, phone: bool) -> Asking {
        let kind = match purpose {
            Purpose::TurnOn if phone => Kind::Fingerprint,
            Purpose::TurnOn => Kind::Pin,
            _ => lock.kind,
        };
        Asking {
            purpose,
            kind,
            first: None,
            phone,
        }
    }

    /// Whether a fingerprint lock here opens with the phone's own unlock.
    pub fn by_phone(&self) -> bool {
        self.phone
    }

    /// What opening the app or turning App lock off asks for first: the phone's own unlock once every wait is used
    /// up (the words to show), or nothing.
    pub fn first_look(&self, lock: &Lock) -> Option<Outcome> {
        let asks = self.purpose != Purpose::TurnOn && lock.on && lock.needs_phone() && self.phone;
        asks.then(|| Outcome::PhoneUnlock(word("plenty_core_lock_use_phone_now").to_string()))
    }

    /// The title over the pad now.
    pub fn title(&self) -> String {
        let repeat = self.first.is_some();
        word(match (self.kind, repeat) {
            (Kind::Pattern, false) => "plenty_core_lock_insert_pattern",
            (Kind::Pattern, true) => "plenty_core_lock_repeat_pattern",
            (Kind::Fingerprint, _) if self.phone => "plenty_core_lock_phone_title",
            (Kind::Fingerprint, _) => "plenty_core_lock_place_finger",
            (_, false) => "plenty_core_lock_enter_pin",
            (_, true) => "plenty_core_lock_repeat_pin",
        })
        .to_string()
    }

    /// Switches a new lock between PIN, pattern and fingerprint (starting again).
    pub fn switch(&mut self, kind: Kind) {
        if self.purpose == Purpose::TurnOn {
            self.kind = kind;
            self.first = None;
        }
    }

    /// A PIN (its digits) or pattern ([`applock::pattern_text`]) typed.
    pub fn typed(&mut self, lock: &mut Lock, secret: &str, now: i64) -> Outcome {
        let wrong_word = if self.kind == Kind::Pattern {
            "plenty_core_lock_wrong_pattern"
        } else {
            "plenty_core_lock_wrong_pin"
        };
        match self.purpose {
            Purpose::TurnOn => {
                if self.kind == Kind::Pin && secret.chars().count() < NEW_PIN {
                    return Outcome::Wrong(word("plenty_core_lock_pin_short").to_string());
                }
                if secret.is_empty() {
                    return Outcome::Wrong(word(wrong_word).to_string());
                }
                let entered = applock::entered(secret);
                match self.first.take() {
                    None => {
                        self.first = Some(entered);
                        Outcome::Again(self.title())
                    }
                    Some(first) if first == entered => {
                        lock.on = true;
                        lock.hash = applock::keep(&entered);
                        lock.kind = self.kind;
                        lock.opened(now);
                        Outcome::On(word("plenty_core_lock_set").to_string())
                    }
                    Some(_) => Outcome::Wrong(word(wrong_word).to_string()),
                }
            }
            Purpose::Open | Purpose::TurnOff => {
                let wait = lock.wait(now);
                if wait > 0 {
                    return Outcome::Wait(wait_words(wait));
                }
                if lock.needs_phone() && self.phone {
                    return Outcome::PhoneUnlock(
                        word("plenty_core_lock_use_phone_now").to_string(),
                    );
                }
                if applock::matches(&applock::entered(secret), &lock.hash) {
                    lock.opened(now);
                    if self.purpose == Purpose::TurnOff {
                        lock.on = false;
                        lock.hash.clear();
                        Outcome::Off
                    } else {
                        Outcome::Opened
                    }
                } else {
                    lock.wrong(now);
                    let wait = lock.wait(now);
                    if wait > 0 {
                        Outcome::Wait(wait_words(wait))
                    } else if lock.needs_phone() && self.phone {
                        Outcome::PhoneUnlock(word("plenty_core_lock_use_phone_now").to_string())
                    } else {
                        Outcome::Wrong(word(wrong_word).to_string())
                    }
                }
            }
        }
    }

    /// Android's fingerprint prompt (or the phone's own unlock) answered `ok`.
    pub fn fingerprint(&mut self, lock: &mut Lock, ok: bool, now: i64) -> Outcome {
        if !ok {
            if lock.needs_phone() && self.purpose != Purpose::TurnOn {
                return Outcome::PhoneUnlock(word("plenty_core_lock_use_phone_now").to_string());
            }
            return Outcome::Wrong(
                word(if self.phone {
                    "plenty_core_lock_phone_failed"
                } else {
                    "plenty_core_lock_failed"
                })
                .to_string(),
            );
        }
        match self.purpose {
            Purpose::TurnOn => {
                lock.on = true;
                lock.hash.clear();
                lock.kind = Kind::Fingerprint;
                lock.opened(now);
                Outcome::On(
                    word(if self.phone {
                        "plenty_core_lock_set_phone"
                    } else {
                        "plenty_core_lock_set_fingerprint"
                    })
                    .to_string(),
                )
            }
            Purpose::TurnOff => {
                lock.opened(now);
                lock.on = false;
                Outcome::Off
            }
            Purpose::Open => {
                lock.opened(now);
                Outcome::Opened
            }
        }
    }
}

/// What checking the PIN or pattern alone found ([`check`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// It's right.
    Right,
    /// Not right (the words to show).
    Wrong(String),
    /// Wait this many seconds first (the words to show).
    Wait(String),
    /// Only the phone's own unlock will do: every wait is used up, or the lock is the phone's own (a fingerprint
    /// lock); the app asks with [`ask_phone_unlock`] (the words to show).
    UsePhone(String),
}

/// Checks a PIN (its digits) or pattern ([`applock::pattern_text`]) against App lock without locking or opening
/// anything (Plenty Core 0.35.1, C-T11: Simple mode's lock asks for the PIN before a change, the app staying open).
/// Wrong tries count towards the same waits as the lock screen's, so it can't be used to guess; a right one clears
/// them, but doesn't count as the app being opened (Lock again after keeps its time). With App lock off there's
/// nothing to check: it's [`Checked::Right`].
///
/// ```
/// use plenty_crypto::applock;
/// use plenty_ui::lock::{check, Checked, Kind, Lock};
/// let mut lock = Lock { on: true, hash: applock::keep(&applock::entered("204816")), kind: Kind::Pin, ..Lock::default() };
/// assert_eq!(check(&mut lock, "204816", 0), Checked::Right);
/// assert!(matches!(check(&mut lock, "111111", 0), Checked::Wrong(_)));
/// ```
pub fn check(lock: &mut Lock, secret: &str, now: i64) -> Checked {
    if !lock.on {
        return Checked::Right;
    }
    let use_phone = || Checked::UsePhone(word("plenty_core_lock_use_phone_now").to_string());
    if lock.kind == Kind::Fingerprint {
        return use_phone();
    }
    let wait = lock.wait(now);
    if wait > 0 {
        return Checked::Wait(wait_words(wait));
    }
    if lock.needs_phone() && phone_unlock_ready() {
        return use_phone();
    }
    if applock::matches(&applock::entered(secret), &lock.hash) {
        let last = lock.last_unlock;
        lock.opened(now);
        lock.last_unlock = last;
        return Checked::Right;
    }
    lock.wrong(now);
    let wait = lock.wait(now);
    if wait > 0 {
        Checked::Wait(wait_words(wait))
    } else if lock.needs_phone() && phone_unlock_ready() {
        use_phone()
    } else {
        Checked::Wrong(
            word(if lock.kind == Kind::Pattern {
                "plenty_core_lock_wrong_pattern"
            } else {
                "plenty_core_lock_wrong_pin"
            })
            .to_string(),
        )
    }
}

/// The pattern's dot under a finger at (`x`, `y`) on a square grid `size` wide (0 to 8, row × 3 + column), when it's
/// near enough a dot's middle (within a sixth of the grid).
pub fn pattern_dot(x: f32, y: f32, size: f32) -> Option<u8> {
    if size <= 0.0 || x < 0.0 || y < 0.0 || x >= size || y >= size {
        return None;
    }
    let cell = size / 3.0;
    let (col, row) = ((x / cell).floor(), (y / cell).floor());
    let (cx, cy) = ((col + 0.5) * cell, (row + 0.5) * cell);
    let near = cell * 0.35;
    if (x - cx).abs() > near || (y - cy).abs() > near {
        return None;
    }
    let n = row * 3.0 + col;
    (0.0..9.0).contains(&n).then_some(n as u8)
}

/// The lines between a pattern's dots as a Slint `Path`'s commands, in a 0 to 300 square.
pub fn pattern_path(dots: &[u8]) -> String {
    let at = |d: u8| {
        (
            f32::from(d % 3) * 100.0 + 50.0,
            f32::from(d / 3) * 100.0 + 50.0,
        )
    };
    let mut out = String::new();
    for (i, d) in dots.iter().enumerate() {
        let (x, y) = at(*d);
        out.push_str(&format!("{}{x} {y} ", if i == 0 { "M " } else { "L " }));
    }
    out.trim_end().to_string()
}

/// Adds a dot to a pattern being drawn (each dot once).
pub fn pattern_add(dots: &mut Vec<u8>, d: u8) {
    if d < 9 && !dots.contains(&d) {
        dots.push(d);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn a_comeback_locks_after_the_wait() {
        let mut lock = Lock {
            on: true,
            after_ms: 5 * 60_000,
            ..Lock::default()
        };
        let mut seen = None;
        assert!(!came_back(&lock, &mut seen, 3, 0, 10_000, false));
        // back after 2 minutes: still open
        assert!(!came_back(&lock, &mut seen, 4, 10_000, 130_000, false));
        // back after 6 minutes: locked, once
        assert!(came_back(&lock, &mut seen, 5, 130_000, 490_000, false));
        assert!(!came_back(&lock, &mut seen, 5, 130_000, 491_000, false));
        // the lock screen already up, or App lock off: nothing
        assert!(!came_back(&lock, &mut seen, 6, 0, 900_000, true));
        lock.on = false;
        assert!(!came_back(&lock, &mut seen, 7, 0, 990_000, false));
        // held off (Talk's call screen): nothing, and as before once it's let go (Plenty Core 0.34.9)
        lock.on = true;
        hold(true);
        assert!(!came_back(&lock, &mut seen, 8, 1_000, 2_000_000, false));
        hold(false);
        assert!(came_back(&lock, &mut seen, 9, 1_000, 2_000_000, false));
    }

    #[test]
    fn the_return_hook_hears_when_the_app_left() {
        use std::sync::atomic::{AtomicI64, Ordering};
        let heard = std::sync::Arc::new(AtomicI64::new(0));
        let h = heard.clone();
        on_return(move |left| h.store(left, Ordering::SeqCst));
        let also = std::sync::Arc::new(AtomicI64::new(0));
        let a = also.clone();
        on_comeback(move |left| a.store(left + 1, Ordering::SeqCst));
        came_back_now(42_000);
        assert_eq!(heard.load(Ordering::SeqCst), 42_000);
        assert_eq!(also.load(Ordering::SeqCst), 42_001);
        // with an event loop, the others wait for it; the lock's runs at once
        static POSTED: std::sync::Mutex<Vec<Box<dyn FnOnce() + Send>>> =
            std::sync::Mutex::new(Vec::new());
        set_poster(|job| POSTED.lock().unwrap().push(job));
        came_back_now(50_000);
        assert_eq!(heard.load(Ordering::SeqCst), 50_000);
        assert_eq!(
            also.load(Ordering::SeqCst),
            42_001,
            "not before the event loop runs it"
        );
        let jobs: Vec<_> = POSTED.lock().unwrap().drain(..).collect();
        assert_eq!(jobs.len(), 1);
        for j in jobs {
            j();
        }
        assert_eq!(also.load(Ordering::SeqCst), 50_001);
        *POSTER.lock().unwrap() = None;
    }

    fn pin_lock(pin: &str) -> Lock {
        Lock {
            on: true,
            hash: applock::keep(&applock::entered(pin)),
            kind: Kind::Pin,
            ..Lock::default()
        }
    }

    #[test]
    fn checking_the_pin_alone_opens_nothing() {
        let mut lock = pin_lock("204816");
        lock.last_unlock = 5;
        let t = 1_000_000;
        assert_eq!(check(&mut lock, "204816", t), Checked::Right);
        assert_eq!(lock.last_unlock, 5, "Lock again after keeps its time");
        assert!(matches!(check(&mut lock, "1", t), Checked::Wrong(_)));
        assert!(matches!(check(&mut lock, "2", t), Checked::Wrong(_)));
        assert!(
            matches!(check(&mut lock, "3", t), Checked::Wait(_)),
            "the lock screen's waits"
        );
        assert!(matches!(check(&mut lock, "204816", t), Checked::Wait(_)));
        assert_eq!(check(&mut lock, "204816", t + 31_000), Checked::Right);
        assert_eq!(lock.wait(t + 31_000), 0, "a right one clears the tries");
        let mut off = Lock::default();
        assert_eq!(check(&mut off, "", t), Checked::Right);
        let mut finger = Lock {
            on: true,
            kind: Kind::Fingerprint,
            ..Lock::default()
        };
        assert!(matches!(
            check(&mut finger, "204816", t),
            Checked::UsePhone(_)
        ));
    }

    #[test]
    fn wrong_tries_wait_longer_each_time() {
        let mut lock = pin_lock("204816");
        let mut a = Asking::made(Purpose::Open, &lock, false);
        let mut t = 1_000_000;
        assert!(matches!(a.typed(&mut lock, "1", t), Outcome::Wrong(_)));
        assert!(matches!(a.typed(&mut lock, "2", t), Outcome::Wrong(_)));
        // the third wrong try: 30 seconds
        assert!(matches!(a.typed(&mut lock, "3", t), Outcome::Wait(_)));
        assert_eq!(lock.wait(t), 30);
        // while it waits, even the right PIN waits
        t += 10_000;
        assert!(matches!(a.typed(&mut lock, "204816", t), Outcome::Wait(_)));
        assert_eq!(lock.wait(t), 20);
        // after it, one more wrong try: 5 minutes; then 30 minutes
        t += 20_000;
        assert_eq!(lock.wait(t), 0);
        assert!(matches!(a.typed(&mut lock, "4", t), Outcome::Wait(_)));
        assert_eq!(lock.wait(t), 300);
        t += 300_000;
        assert!(matches!(a.typed(&mut lock, "5", t), Outcome::Wait(_)));
        assert_eq!(lock.wait(t), 1_800);
        assert_eq!(
            wait_words(1_800),
            "Too many wrong tries.\nTry again in 30 minutes."
        );
        assert_eq!(
            wait_words(30),
            "Too many wrong tries.\nTry again in 30 seconds."
        );
        // a phone without a screen lock: 30 minutes again, never the phone's unlock
        t += 1_800_000;
        assert!(matches!(a.typed(&mut lock, "6", t), Outcome::Wait(_)));
        assert!(lock.needs_phone());
        assert_eq!(lock.wait(t), 1_800);
        // the right PIN after the wait opens it, and the waits start again from the first
        t += 1_800_000;
        assert_eq!(a.typed(&mut lock, "204816", t), Outcome::Opened);
        assert_eq!((lock.tries, lock.level, lock.wait_from), (0, 0, 0));
    }

    #[test]
    fn the_waits_are_kept_when_the_app_is_closed() {
        let mut lock = pin_lock("204816");
        let mut a = Asking::made(Purpose::Open, &lock, false);
        for d in ["1", "2", "3"] {
            let _ = a.typed(&mut lock, d, 5_000);
        }
        // the app is closed and opened again 10 seconds later: the wait carries on where it was
        let mut again = Lock::from_prefs(&lock.to_prefs());
        assert_eq!(again, lock);
        assert_eq!(again.wait(15_000), 20);
        let mut a = Asking::made(Purpose::Open, &again, false);
        assert!(matches!(
            a.typed(&mut again, "204816", 15_000),
            Outcome::Wait(_)
        ));
        // a clock turned back never makes it longer
        assert_eq!(again.wait(1_000), 30);
        // a lock kept by Plenty Core 0.34.9 with its three tries used up waits 30 seconds
        let mut old = Map::new();
        old.insert(ON.into(), json!(true));
        old.insert(TRIES.into(), json!(3));
        let mut old = Lock::from_prefs(&old);
        assert_eq!(old.wait(50_000), 30);
    }

    #[test]
    fn past_every_wait_the_phone_unlocks_it() {
        let mut lock = pin_lock("204816");
        let mut a = Asking::made(Purpose::Open, &lock, true);
        let mut t = 0;
        for d in ["1", "2", "3"] {
            let _ = a.typed(&mut lock, d, t);
        }
        for _ in 0..2 {
            t += 1_800_000;
            assert!(matches!(a.typed(&mut lock, "9", t), Outcome::Wait(_)));
        }
        t += 1_800_000;
        // the phone's own unlock is ready only when the shell says so: off the phone, as this test, it isn't, so
        // the last wrong try still waits; with it ready, the PIN pad asks for the phone instead
        let _ = a.typed(&mut lock, "9", t);
        assert!(lock.needs_phone());
        lock.wait_from = 0;
        assert!(matches!(
            a.typed(&mut lock, "204816", t),
            Outcome::PhoneUnlock(_)
        ));
        assert!(matches!(a.first_look(&lock), Some(Outcome::PhoneUnlock(_))));
        assert!(matches!(
            a.fingerprint(&mut lock, false, t),
            Outcome::PhoneUnlock(_)
        ));
        assert_eq!(a.fingerprint(&mut lock, true, t), Outcome::Opened);
        assert_eq!(lock.level, 0);
        assert_eq!(a.first_look(&lock), None);
    }

    #[test]
    fn new_pins_are_six_digits_and_old_short_ones_still_open() {
        let mut lock = Lock::default();
        let mut a = Asking::made(Purpose::TurnOn, &lock, false);
        assert_eq!(a.kind, Kind::Pin);
        assert!(matches!(a.typed(&mut lock, "2580", 0), Outcome::Wrong(_)));
        assert!(matches!(a.typed(&mut lock, "258014", 0), Outcome::Again(_)));
        assert!(matches!(a.typed(&mut lock, "258014", 0), Outcome::On(_)));
        // a four-digit PIN set before Plenty Core 0.35.0 still opens the app
        let mut old = pin_lock("2580");
        let mut a = Asking::made(Purpose::Open, &old, false);
        assert_eq!(a.typed(&mut old, "2580", 0), Outcome::Opened);
        // where the phone has a screen lock, a new lock starts on the phone's own unlock
        let a = Asking::made(Purpose::TurnOn, &Lock::default(), true);
        assert_eq!(a.kind, Kind::Fingerprint);
        assert!(a.by_phone());
    }

    #[test]
    fn the_pattern_grid() {
        assert_eq!(pattern_dot(50.0, 50.0, 300.0), Some(0));
        assert_eq!(pattern_dot(250.0, 150.0, 300.0), Some(5));
        assert_eq!(pattern_dot(100.0, 100.0, 300.0), None);
        assert_eq!(pattern_dot(-1.0, 5.0, 300.0), None);
        let mut d = vec![];
        for n in [0, 1, 1, 2, 5, 9] {
            pattern_add(&mut d, n);
        }
        assert_eq!(d, vec![0, 1, 2, 5]);
        assert_eq!(pattern_path(&[0, 4]), "M 50 50 L 150 150");
    }

    #[test]
    fn a_new_pin_twice_then_it_opens() {
        let mut lock = Lock::default();
        let mut a = Asking::new(Purpose::TurnOn, &lock);
        assert!(matches!(a.typed(&mut lock, "12", 0), Outcome::Wrong(_)));
        // a new PIN is six digits (Plenty Core 0.35.0)
        assert!(matches!(a.typed(&mut lock, "1234", 0), Outcome::Wrong(_)));
        assert!(matches!(a.typed(&mut lock, "123456", 0), Outcome::Again(_)));
        assert!(matches!(a.typed(&mut lock, "123456", 0), Outcome::On(_)));
        assert!(lock.on && lock.hash.starts_with("p2:") && lock.kind == Kind::Pin);
        assert!(!lock.locks(10_000));
        assert!(lock.locks(40_000));
        let mut open = Asking::new(Purpose::Open, &lock);
        assert!(matches!(
            open.typed(&mut lock, "123456", 50_000),
            Outcome::Opened
        ));
    }

    #[test]
    fn three_wrong_then_a_wait() {
        let mut lock = Lock {
            on: true,
            hash: applock::entered("1234"),
            ..Lock::default()
        };
        let mut a = Asking::new(Purpose::Open, &lock);
        assert!(matches!(
            a.typed(&mut lock, "0000", 1_765_000_000_000),
            Outcome::Wrong(_)
        ));
        assert!(matches!(
            a.typed(&mut lock, "0000", 1_765_000_000_000),
            Outcome::Wrong(_)
        ));
        match a.typed(&mut lock, "0000", 1_765_000_000_000) {
            Outcome::Wait(s) => assert!(s.contains("30 seconds") && !s.contains('%'), "{s}"),
            o => panic!("{o:?}"),
        }
        // even the right one waits
        assert!(matches!(
            a.typed(&mut lock, "1234", 1_765_000_000_000 + 2_000),
            Outcome::Wait(_)
        ));
        assert!(matches!(
            a.typed(&mut lock, "1234", 1_765_000_000_000 + 31_000),
            Outcome::Opened
        ));
    }

    #[test]
    fn todays_lock_carries_over_and_turns_off() {
        let mut p = Map::new();
        p.insert(ON.into(), json!(true));
        p.insert(
            HASH.into(),
            json!(applock::entered(&applock::pattern_text(&[0, 1, 2, 5, 8]))),
        );
        p.insert(KIND.into(), json!(0));
        p.insert(AFTER.into(), json!(60_000));
        let mut lock = Lock::from_prefs(&p);
        assert_eq!(lock.kind, Kind::Pattern);
        assert_eq!(Lock::from_prefs(&lock.to_prefs()), lock);
        let mut off = Asking::new(Purpose::TurnOff, &lock);
        assert_eq!(off.kind, Kind::Pattern);
        assert!(matches!(off.typed(&mut lock, "01258", 0), Outcome::Off));
        assert!(!lock.on && lock.hash.is_empty());
    }
}
