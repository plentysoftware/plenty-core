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
//! assert_eq!(shown("messages", "Sarah", "See you at 6"), ("Plenty Talk".into(), "New message".into(), true));
//! set(Private::default());
//! assert_eq!(shown("messages", "Sarah", "See you at 6"), ("Sarah".into(), "See you at 6".into(), false));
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
