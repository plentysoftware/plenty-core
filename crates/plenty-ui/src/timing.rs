//! How long the screen took (Plenty Standard §0b.1; Plenty Core 0.34.1, from Plenty Talk 0.23.1's own, Declan's TF-02
//! and TF-03): something marked (the app's start, coming back, a tab chosen) is timed to the next frame drawn, and
//! logged then as "time: <what> <ms> ms". The shared speed check (`tools/screens-timing.sh`, app-screens.yml's
//! `timing`) reads these lines: a warm first frame over 1 s or a tab switch over 300 ms fails it.
//!
//! The app calls [`start`] as it starts, [`mark`] with `"back"` when it comes back to the front and `"tab"` when a tab
//! is chosen, and has the lines logged with [`timing_glue!`](crate::timing_glue)'s `log_frame_times`. An app with its
//! own rendering notifier calls [`drawn`] from it instead.
//!
//! ```
//! use plenty_ui::timing;
//! timing::start();
//! timing::mark("tab");
//! let (what, _ms) = timing::drawn().unwrap();
//! assert_eq!(what, "first frame", "a start not drawn yet keeps its own mark");
//! assert_eq!(timing::drawn(), None, "each mark is taken once");
//! timing::mark("tab");
//! assert!(timing::line().unwrap().starts_with("time: tab "));
//! ```

use std::cell::RefCell;
use std::time::Instant;

/// What the app's start is marked as.
pub const FIRST_FRAME: &str = "first frame";

thread_local! {
    static WAITING: RefCell<Option<(&'static str, Instant)>> = const { RefCell::new(None) };
}

/// The app starting on its window: timed to its first frame.
pub fn start() {
    WAITING.with(|w| {
        if let Ok(mut w) = w.try_borrow_mut() {
            *w = Some((FIRST_FRAME, Instant::now()));
        }
    });
}

/// Something to time from now to the next frame drawn (`"back"`, `"tab"`). A start not drawn yet keeps its own mark.
pub fn mark(what: &'static str) {
    WAITING.with(|w| {
        if let Ok(mut w) = w.try_borrow_mut() {
            if !matches!(*w, Some((FIRST_FRAME, _))) {
                *w = Some((what, Instant::now()));
            }
        }
    });
}

/// What was marked and how long ago (ms), taken: called once a frame has been drawn.
pub fn drawn() -> Option<(&'static str, u128)> {
    WAITING.with(|w| {
        w.try_borrow_mut()
            .ok()
            .and_then(|mut w| w.take())
            .map(|(what, at)| (what, at.elapsed().as_millis()))
    })
}

/// [`drawn`] as the line the speed check reads: "time: <what> <ms> ms".
pub fn line() -> Option<String> {
    drawn().map(|(what, ms)| format!("time: {what} {ms} ms"))
}

/// Makes, for the app's window type, `log_frame_times(&window, log)`: after each frame drawn, the line for what was
/// marked (see the module) goes to `log` (the app's own log, `Phone::log` on Android). Returns false when the window
/// already has a rendering notifier: then the app calls [`line`] from its own.
///
/// ```ignore
/// slint::include_modules!();
/// plenty_ui::timing_glue!(TalkWindow);
/// plenty_ui::timing::start();
/// let p = phone.clone();
/// log_frame_times(&win, move |line| p.log(line));
/// ```
#[macro_export]
macro_rules! timing_glue {
    ($window:ty) => {
        /// After each frame drawn, the time of what was marked (plenty_ui::timing) goes to `log`.
        #[allow(dead_code)]
        pub(crate) fn log_frame_times(w: &$window, log: impl Fn(&str) + 'static) -> bool {
            use slint::ComponentHandle;
            w.window()
                .set_rendering_notifier(move |state, _| {
                    if matches!(state, slint::RenderingState::AfterRendering) {
                        if let Some(line) = $crate::timing::line() {
                            log(&line);
                        }
                    }
                })
                .is_ok()
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_waits_for_the_frame_and_is_taken_once() {
        assert_eq!(drawn(), None);
        mark("back");
        mark("tab");
        assert_eq!(
            drawn().map(|(what, _)| what),
            Some("tab"),
            "the latest mark"
        );
        assert_eq!(drawn(), None);
    }

    #[test]
    fn the_start_keeps_its_mark_until_drawn() {
        start();
        mark("tab");
        assert_eq!(drawn().map(|(what, _)| what), Some(FIRST_FRAME));
        mark("tab");
        assert_eq!(drawn().map(|(what, _)| what), Some("tab"));
    }

    #[test]
    fn the_line_says_what_and_how_long() {
        mark("back");
        let line = line().unwrap_or_default();
        assert!(line.starts_with("time: back "), "{line}");
        assert!(line.ends_with(" ms"), "{line}");
    }
}
