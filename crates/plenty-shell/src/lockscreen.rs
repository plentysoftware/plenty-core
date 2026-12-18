//! Private notifications (`plenty_private_notifications`, off to start; Talk's Messages, Find, Health, Little Joey,
//! Calendar): a notification says only the app's plain words ("New message") and never a name or what it's about.
//! Android can't be made to hide a notification's words only on the lock screen (the person's own "sensitive
//! content" setting decides that), so the words are replaced wherever it shows; the full story is in the app.
//! Some channels are always private whatever the switch says (Health's cycle reminders). `notify` asks [`shown`]
//! before showing anything. The words are the app's (the shell holds none).
//!
//! ```
//! use plenty_shell::lockscreen::{set, shown, Private};
//! set(Private { on: true, title: "Plenty Talk".into(), text: "New message".into(), always: vec![] });
//! assert_eq!(shown("messages", "Emily", "See you at 6"), ("Plenty Talk".into(), "New message".into(), true));
//! set(Private::default());
//! assert_eq!(shown("messages", "Emily", "See you at 6"), ("Emily".into(), "See you at 6".into(), false));
//! ```

use std::sync::RwLock;

/// How notifications show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Private {
    /// The switch.
    pub on: bool,
    /// The title a private notification shows (the app's name).
    pub title: String,
    /// Its words ("New message", "Reminder").
    pub text: String,
    /// Channels that are always private, whatever the switch says.
    pub always: Vec<String>,
}

static PRIVATE: RwLock<Option<Private>> = RwLock::new(None);

/// Sets how notifications show: at start, and whenever the switch changes.
pub fn set(p: Private) {
    if let Ok(mut g) = PRIVATE.write() {
        *g = Some(p);
    }
}

/// The title and words a notification on `channel` shows, and whether they were made private.
pub fn shown(channel: &str, title: &str, text: &str) -> (String, String, bool) {
    let p = PRIVATE.read().ok().and_then(|g| g.clone());
    match p {
        Some(p) if (p.on || p.always.iter().any(|c| c == channel)) && !p.title.is_empty() => {
            (p.title, p.text, true)
        }
        _ => (title.to_string(), text.to_string(), false),
    }
}

/// What notifications show on the lock screen (Plenty Core 0.33.0, Settings › Notifications › On the lock screen),
/// beside [`Private`] (which changes the words everywhere). Android shows a notification's [`LockScreen::Words`]
/// on a locked phone whose "sensitive content" is hidden (the phone's own setting), instead of its plain "Contents
/// hidden"; [`LockScreen::Nothing`] keeps the app's notifications off the lock screen altogether.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LockScreen {
    /// Everything, as Android's own setting allows.
    #[default]
    Everything,
    /// The app's plain words when locked (title, words: "Plenty Calendar", "You have a reminder").
    Words(String, String),
    /// Nothing on the lock screen.
    Nothing,
}

static LOCK: RwLock<Option<LockScreen>> = RwLock::new(None);

/// Sets what the lock screen shows: at start, and whenever the setting changes.
pub fn set_lock_screen(l: LockScreen) {
    if let Ok(mut g) = LOCK.write() {
        *g = Some(l);
    }
}

/// What the lock screen shows of a notification now (`notify` asks before showing). Words with no title are
/// [`LockScreen::Everything`].
///
/// ```
/// use plenty_shell::lockscreen::{lock_screen, set_lock_screen, LockScreen};
/// set_lock_screen(LockScreen::Words("Plenty Calendar".into(), "You have a reminder".into()));
/// assert_eq!(lock_screen(), LockScreen::Words("Plenty Calendar".into(), "You have a reminder".into()));
/// set_lock_screen(LockScreen::Words(" ".into(), "x".into()));
/// assert_eq!(lock_screen(), LockScreen::Everything);
/// set_lock_screen(LockScreen::Nothing);
/// assert_eq!(lock_screen(), LockScreen::Nothing);
/// set_lock_screen(LockScreen::Everything);
/// ```
pub fn lock_screen() -> LockScreen {
    match LOCK.read().ok().and_then(|g| g.clone()) {
        Some(LockScreen::Words(t, _)) if t.trim().is_empty() => LockScreen::Everything,
        Some(l) => l,
        None => LockScreen::Everything,
    }
}

/// The setting's ids (`everything`, `words`, `nothing`) as a [`LockScreen`], with the app's plain words for
/// `words`.
pub fn from_setting(id: &str, title: &str, words: &str) -> LockScreen {
    match id {
        "words" => LockScreen::Words(title.into(), words.into()),
        "nothing" => LockScreen::Nothing,
        _ => LockScreen::Everything,
    }
}
