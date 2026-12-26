//! The screenshot notice (Plenty Core 0.34.7; Declan, 25 Dec 2026): screenshots stay blocked by default (Hide from
//! screenshots, Android's FLAG_SECURE), and when someone takes one anyway (Android 14 and newer say so, after the
//! blank picture is saved) the app says why: "This screenshot was blocked by default for your privacy.", with
//! **Keep screenshots blocked** (the main button, and what Back does) and **Turn screenshots on**, and a **Do not
//! show again** tick under them, unticked. `ask_glue!`'s `open_screenshot_notice` shows it and
//! `watch_for_screenshots` hears of a screenshot; this holds the rules.
//!
//! **Plenty Core 0.34.8 (Declan's feedback 2, the Standard 5.0.0 §0c C14): a third choice, Allow screenshot once,**
//! between the two. It closes the notice and takes the screenshot by itself (the app calls
//! `plenty_shell::files::screenshot_once`, which lets this one picture through and saves it with the phone's
//! screenshots), changes no setting, and the notice shows again next time. The tick is ignored with it, even when
//! ticked: it applies only to Keep blocked and Turn on.
//!
//! ```
//! use plenty_ui::screenshots::{answer, show_notice, Answer};
//! use plenty_ui::shared::Shared;
//! let mut s = Shared::default();
//! assert!(show_notice(&s), "blocked by default, and the notice shows");
//! answer(&mut s, Answer::chosen(true, true));
//! assert!(s.hide_screens && !show_notice(&s), "kept blocked, never shown again");
//! let mut s = Shared::default();
//! answer(&mut s, Answer::once());
//! assert!(s.hide_screens && show_notice(&s), "allowed once: still blocked, and shown next time");
//! ```

use crate::shared::Shared;

/// The shared setting that keeps the notice from showing again (`plenty_screenshot_notice_off`).
pub const NOTICE_OFF: &str = "plenty_screenshot_notice_off";

/// What the person chose on the notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    /// Turn screenshots on (Hide from screenshots off); false for Keep screenshots blocked, or Back.
    pub turn_on: bool,
    /// Do not show again was ticked (never with [`Answer::once`]: the tick is ignored then).
    pub never_again: bool,
    /// Allow screenshot once (Plenty Core 0.34.8): take this one screenshot, change nothing, show the notice again
    /// next time.
    pub once: bool,
}

impl Answer {
    /// From the dialog: `keep` for Keep screenshots blocked (and Back), and the tick.
    pub fn chosen(keep: bool, ticked: bool) -> Answer {
        Answer {
            turn_on: !keep,
            never_again: ticked,
            once: false,
        }
    }

    /// Allow screenshot once: nothing turned on, and the tick ignored even when it was ticked.
    pub fn once() -> Answer {
        Answer {
            turn_on: false,
            never_again: false,
            once: true,
        }
    }
}

/// Whether a screenshot just tried gets the notice: screenshots are blocked, and Do not show again isn't ticked.
pub fn show_notice(s: &Shared) -> bool {
    s.hide_screens && !s.screenshot_notice_off
}

/// Keeps the answer: Turn screenshots on turns Hide from screenshots off (the app then clears FLAG_SECURE with
/// `plenty_shell::files::secure_screen`); the tick keeps the notice from showing again. Either way the old one-time
/// question counts as answered. Allow screenshot once changes nothing else (the app takes the one screenshot with
/// `plenty_shell::files::screenshot_once`).
pub fn answer(s: &mut Shared, a: Answer) {
    s.screenshots_asked = true;
    if a.once {
        return;
    }
    if a.turn_on {
        s.hide_screens = false;
    }
    if a.never_again {
        s.screenshot_notice_off = true;
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn keep_blocked_shows_it_again_next_time() {
        let mut s = Shared::default();
        answer(&mut s, Answer::chosen(true, false));
        assert!(s.hide_screens);
        assert!(show_notice(&s));
    }

    #[test]
    fn turning_screenshots_on_ends_the_notice() {
        let mut s = Shared::default();
        answer(&mut s, Answer::chosen(false, false));
        assert!(!s.hide_screens && !show_notice(&s));
        let back = Shared::from_prefs(&s.to_prefs());
        assert!(!back.hide_screens, "the answer is kept");
    }

    #[test]
    fn allow_once_changes_nothing_and_ignores_the_tick() {
        let mut s = Shared::default();
        // ticked, then Allow screenshot once: the tick doesn't count (Declan's feedback 2)
        let mut a = Answer::once();
        a.never_again = true;
        answer(&mut s, a);
        assert!(s.hide_screens, "screenshots stay blocked");
        assert!(!s.screenshot_notice_off, "the tick is ignored");
        assert!(show_notice(&s), "the notice shows again next time");
        assert!(!Answer::once().turn_on && Answer::once().once);
        assert!(!Answer::chosen(true, true).once);
    }

    #[test]
    fn do_not_show_again_is_kept() {
        let mut s = Shared::default();
        answer(&mut s, Answer::chosen(true, true));
        let back = Shared::from_prefs(&s.to_prefs());
        assert!(back.screenshot_notice_off && back.hide_screens);
        assert!(!show_notice(&back));
    }
}
