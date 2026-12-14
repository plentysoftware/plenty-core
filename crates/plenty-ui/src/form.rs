//! A form screen (`FormScreen` in `ui/plenty.slint`; Plenty To Do's New to-do and Change to-do, Warranty's items):
//! the top bar with back, the fields, and one **Save** pinned at the bottom as the screen's only main action (Standard
//! §6.4: never a ✓ in the top bar). Leaving with changes asks once, "Throw away your changes?" · Throw away / Keep
//! editing; leaving with none just goes. Whether something changed is the app's own sum; this says what to do.
//!
//! ```
//! assert_eq!(plenty_ui::form::save_changes().0, "Save your changes?");
//! use plenty_ui::form::{leave, Leave};
//! assert_eq!(leave(false), Leave::Go);
//! assert_eq!(leave(true), Leave::Ask);
//! let (title, _, yes, no) = plenty_ui::form::throw_away();
//! assert_eq!((title.as_str(), yes.as_str(), no.as_str()), ("Throw away your changes?", "Throw away", "Keep editing"));
//! ```

use crate::bin::Ask;
use crate::words::word;

/// What Back (or the back arrow) does on a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// Nothing would be lost: leave.
    Go,
    /// Something typed or changed would be lost: ask once (`FormScreen`'s `asking`). Back while it's asked is Keep
    /// editing.
    Ask,
}

/// Back on a form: go, or ask first when `changed`.
pub fn leave(changed: bool) -> Leave {
    if changed {
        Leave::Ask
    } else {
        Leave::Go
    }
}

/// The question's words: (title, words under it (none), Throw away, Keep editing), as `FormScreen` takes them.
pub fn throw_away() -> Ask {
    (
        word("plenty_core_throw_away_title").to_string(),
        String::new(),
        word("plenty_core_throw_away").to_string(),
        word("plenty_core_keep_editing").to_string(),
    )
}

/// The Standard 3.2.0 §6.4 question (Plenty Core branch `warranty-core`, Plenty Warranty handover §4 #7): (title,
/// words under it (none), Save, Don't save). Save saves and leaves; Don't save leaves; Back while it's asked stays.
/// Apps built before it keep [`throw_away`] until they move.
pub fn save_changes() -> Ask {
    (
        word("plenty_core_save_changes").to_string(),
        String::new(),
        save_word(),
        word("plenty_core_dont_save").to_string(),
    )
}

/// The pinned button's word: "Save".
pub fn save_word() -> String {
    word("save").to_string()
}
