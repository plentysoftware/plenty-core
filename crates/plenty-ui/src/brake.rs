//! The brake on mass deletes, as the person sees it (Plenty Core 0.35.0, ENG-10; [`plenty_sync::brake`]): Core's one
//! dialog, red, with the count ("This phone wants to delete 2,400 of 2,500 contacts. Go ahead?"), Go ahead or Keep
//! them. Keep them is the safe choice (Back and a dialog opened over it take it): nothing is deleted, and the
//! things come back on this phone.
//!
//! ```
//! use plenty_sync::brake::Held;
//! let h = Held { c: "contacts".into(), count: 2400, total: 2500, hold: None };
//! let (_title, body, go, keep) = plenty_ui::brake::question(&h, "contacts");
//! assert_eq!(body, "This phone wants to delete 2,400 of 2,500 contacts. Go ahead?");
//! assert_eq!((go.as_str(), keep.as_str()), ("Go ahead", "Keep them"));
//! ```

use plenty_sync::brake::Held;

use crate::bin::Ask;
use crate::bulk::grouped;
use crate::words::{fill, word};

/// The question for a kind's waiting deletes: (title, body, Go ahead, Keep them), for `open_confirm` with
/// `danger` on. `things` is the app's plural word for the kind ("contacts", "texts"); empty uses the collection's
/// name.
pub fn question(held: &Held, things: &str) -> Ask {
    let things = if things.trim().is_empty() {
        held.c.as_str()
    } else {
        things
    };
    (
        word("plenty_core_brake_title").to_string(),
        fill(
            "plenty_core_brake_question",
            &[&grouped(held.count), &grouped(held.total), things],
        ),
        word("plenty_core_brake_go").to_string(),
        word("plenty_core_brake_keep").to_string(),
    )
}

/// The line under Waiting for you while a kind's deletes wait ("2,400 contacts wait for your answer before
/// they're deleted").
pub fn waiting_line(held: &Held, things: &str) -> String {
    let things = if things.trim().is_empty() {
        held.c.as_str()
    } else {
        things
    };
    fill("plenty_core_brake_waiting", &[&grouped(held.count), things])
}

/// What's said after Keep them ("Kept. 2,400 contacts are back on this phone.").
pub fn kept(n: usize, things: &str) -> String {
    fill("plenty_core_brake_kept", &[&grouped(n), things])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(n: usize, of: usize) -> Held {
        Held {
            c: "contacts".into(),
            count: n,
            total: of,
            hold: Some("del_abcdefgh".into()),
        }
    }

    #[test]
    fn the_question_names_the_count_and_the_kind() {
        let (title, body, go, keep) = question(&held(60, 61), "");
        assert_eq!(title, "Delete this many?");
        assert_eq!(
            body,
            "This phone wants to delete 60 of 61 contacts. Go ahead?"
        );
        assert_eq!(go, "Go ahead");
        assert_eq!(keep, "Keep them");
        assert_eq!(
            waiting_line(&held(2400, 2500), "contacts"),
            "2,400 contacts wait for your answer before they're deleted"
        );
        assert_eq!(kept(3, "texts"), "Kept. 3 texts are back on this phone.");
    }
}
