//! The one dialog Rust opens over everything (Plenty Core 0.34.3; the Standard 4.7.0 §6.6 patterns 4 and 6): a
//! question ("Leave the sync files unlocked?") with its answer and Cancel, a message with only OK, or a password box
//! whose OK can't be pressed while nothing is typed. `PlentyWindow` draws it (`PlentyAskHost`), as it draws the menu,
//! so an app needs no dialog of its own for Core's shared Settings rows ([`crate::shared_rows`]).
//!
//! [`crate::ask_glue!`] makes, for the app's window type:
//! - `open_confirm(&window, title, body, yes, no, danger, then)`: `then(true)` for `yes`, `then(false)` for `no`
//!   (Cancel, Back); `no` "" shows only `yes` (a message's OK);
//! - `open_password(&window, title, body, problem, then)`: `then(Some(password))` for OK, `then(None)` for Cancel or
//!   Back; OK stays off while the box is empty;
//! - `open_screenshot_notice(&window, then)`: the screenshot notice (Plenty Core 0.34.7, [`crate::screenshots`]):
//!   Keep screenshots blocked (the main button, and Back), Allow screenshot once (Plenty Core 0.34.8) or Turn
//!   screenshots on, stacked, with Do not show again under them and the screenshot icon above the title; `then` gets
//!   the [`crate::screenshots::Answer`];
//! - `watch_for_screenshots(&window, tried, then)`: asks `tried()` every second (the app's
//!   `plenty_shell::files::screenshot_tried`) and calls `then(&window)` when a screenshot was tried;
//! - `close_ask(&window)`: closes the one open as Cancel.
//!
//! The app's `.slint` exports `PlentyAskHost` beside `PlentyTheme`. Every title, line and button is kept from ending
//! on a word alone (Plenty Core 0.34.8, [`crate::words::no_lone_word`]).
//!
//! ```
//! assert!(plenty_ui::ask::ok_enabled(true, "secret"));
//! assert!(!plenty_ui::ask::ok_enabled(true, ""));
//! assert!(plenty_ui::ask::ok_enabled(false, ""));
//! ```

/// Whether the dialog's OK can be pressed: always for a question, only with something typed for a password (spaces
/// alone count as nothing). The Slint piece does the same.
pub fn ok_enabled(password: bool, typed: &str) -> bool {
    !password || !typed.trim().is_empty()
}

/// How a dialog still open is answered when another opens over it (Plenty Core 0.34.8; found by the Plenty Connect
/// app's round, the Standard 5.0.0 §8.12): with its safe choice, never one that changes anything. For a question
/// that's Cancel (`false`). For a notice whose Back is its main button (the screenshot notice, whose other button is
/// Turn screenshots on) it's the main one (`true`: Keep screenshots blocked), so a second screenshot while the notice
/// is open can never turn screenshots on.
///
/// ```
/// assert!(!plenty_ui::ask::replaced_answer(false), "a question: Cancel");
/// assert!(plenty_ui::ask::replaced_answer(true), "the screenshot notice: Keep screenshots blocked");
/// ```
pub fn replaced_answer(back_is_main: bool) -> bool {
    back_is_main
}

/// Makes the dialog Rust opens for the app's window type (see [`crate::ask`]).
///
/// ```ignore
/// slint::include_modules!();
/// plenty_ui::ask_glue!(NotesWindow);
/// open_confirm(&win, "Delete for good?", "It can't be brought back.", "Delete", "Cancel", true, |yes| if yes { gone() });
/// ```
#[macro_export]
macro_rules! ask_glue {
    ($window:ty) => {
        thread_local! {
            static PLENTY_ASK_THEN: std::cell::RefCell<Option<Box<dyn FnOnce(bool, String, bool, bool)>>> =
                const { std::cell::RefCell::new(None) };
            static PLENTY_SCREENSHOT_WATCH: std::cell::RefCell<Option<slint::Timer>> =
                const { std::cell::RefCell::new(None) };
            // an answer is being handled: its `then` may open the next question (Plenty Core 0.35.1, C-T7)
            static PLENTY_ASK_ANSWERING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }

        #[allow(dead_code)]
        #[allow(clippy::too_many_arguments)]
        fn plenty_ask_open(
            w: &$window,
            title: &str,
            body: &str,
            yes: &str,
            no: &str,
            danger: bool,
            password: Option<&str>,
            tick: &str,
            middle: &str,
            icon: &str,
            then: Box<dyn FnOnce(bool, String, bool, bool)>,
        ) {
            use slint::ComponentHandle;
            use $crate::words::no_lone_word;
            let g = w.global::<PlentyAskHost>();
            // one open already is answered first with its safe choice (Plenty Core 0.34.8): Cancel for a question,
            // Keep screenshots blocked for the screenshot notice (Cancel there is Turn screenshots on), never ticked
            if let Some(old) = PLENTY_ASK_THEN.with(|t| t.borrow_mut().take()) {
                old(
                    $crate::ask::replaced_answer(g.get_back_is_main()),
                    String::new(),
                    false,
                    false,
                );
            }
            // a question opened from inside another's answer (a `then` that asks "Are you sure?") keeps the handler
            // that's running: setting it while it runs made Slint stop the app ("Callback Handler set while called",
            // Plenty Core 0.35.1, C-T7). It's the same handler either way: it answers whatever question is open
            if !PLENTY_ASK_ANSWERING.with(|a| a.get()) {
                let weak = w.as_weak();
                g.on_done(move |yes, text| {
                    let (ticked, middle) = weak.upgrade().map_or((false, false), |w| {
                        let g = w.global::<PlentyAskHost>();
                        (g.get_ticked(), g.get_chose_middle())
                    });
                    if let Some(then) = PLENTY_ASK_THEN.with(|t| t.borrow_mut().take()) {
                        PLENTY_ASK_ANSWERING.with(|a| a.set(true));
                        then(yes, text.to_string(), ticked, middle);
                        PLENTY_ASK_ANSWERING.with(|a| a.set(false));
                    }
                });
            }
            // the middle choice (Allow screenshot once, Plenty Core 0.34.8), "" for none, and the icon above the
            // title ("" for none)
            g.set_middle_label(no_lone_word(middle).into());
            g.set_chose_middle(false);
            let picture = $crate::icons::svg(icon)
                .filter(|_| !icon.is_empty())
                .and_then(|b| slint::Image::load_from_svg_data(b).ok());
            g.set_has_icon(picture.is_some());
            g.set_icon(picture.unwrap_or_default());
            // a notice with a tick (Do not show again): Back is its main button (Keep screenshots blocked), never
            // the other one
            g.set_tick_label(tick.into());
            g.set_ticked(false);
            g.set_back_is_main(!tick.is_empty());
            g.set_title(no_lone_word(title).into());
            g.set_body(no_lone_word(body).into());
            g.set_main_label(no_lone_word(yes).into());
            g.set_cancel_label(no_lone_word(no).into());
            g.set_main_danger(danger);
            g.set_password(password.is_some());
            g.set_box_label($crate::words::word("plenty_protect_password").into());
            g.set_problem(password.unwrap_or_default().into());
            g.set_text(slint::SharedString::new());
            PLENTY_ASK_THEN.with(|t| *t.borrow_mut() = Some(then));
            g.set_open(true);
        }

        /// Opens a question (`no` "" for a message with only `yes`); `then` hears whether `yes` was pressed.
        #[allow(dead_code)]
        pub(crate) fn open_confirm(
            w: &$window,
            title: &str,
            body: &str,
            yes: &str,
            no: &str,
            danger: bool,
            then: impl FnOnce(bool) + 'static,
        ) {
            plenty_ask_open(
                w,
                title,
                body,
                yes,
                no,
                danger,
                None,
                "",
                "",
                "",
                Box::new(move |yes, _, _, _| then(yes)),
            );
        }

        /// Opens a password box (`problem` "" for none: a wrong password's words otherwise); OK stays off while it's
        /// empty. `then` gets the password, or `None` for Cancel or Back.
        #[allow(dead_code)]
        pub(crate) fn open_password(
            w: &$window,
            title: &str,
            body: &str,
            problem: &str,
            then: impl FnOnce(Option<String>) + 'static,
        ) {
            plenty_ask_open(
                w,
                title,
                body,
                $crate::words::word("ok"),
                $crate::words::word("cancel"),
                false,
                Some(problem),
                "",
                "",
                "",
                Box::new(move |yes, text, _, _| {
                    then((yes && $crate::ask::ok_enabled(true, &text)).then_some(text))
                }),
            );
        }

        /// Opens a password box for a new password that seals data (Plenty Core 0.35.0, the family rule): one shorter
        /// than [`$crate::protect::MIN_LENGTH`] isn't taken, the box opens again with "At least 8 characters. A few
        /// words works well." under it, until it's long enough or Cancel. `then` gets the password, or `None`.
        #[allow(dead_code)]
        pub(crate) fn open_new_password(
            w: &$window,
            title: &str,
            body: &str,
            then: impl FnOnce(Option<String>) + 'static,
        ) {
            plenty_new_password(w, title.to_string(), body.to_string(), String::new(), Box::new(then));
        }

        #[allow(dead_code)]
        fn plenty_new_password(
            w: &$window,
            title: String,
            body: String,
            problem: String,
            then: Box<dyn FnOnce(Option<String>)>,
        ) {
            use slint::ComponentHandle;
            let weak = w.as_weak();
            let (t, b) = (title.clone(), body.clone());
            open_password(w, &title, &body, &problem, move |pw| match pw {
                Some(pw) => match $crate::protect::long_enough(&pw) {
                    Ok(()) => then(Some(pw)),
                    Err(problem) => match weak.upgrade() {
                        Some(w) => plenty_new_password(&w, t, b, problem, then),
                        None => then(None),
                    },
                },
                None => then(None),
            });
        }

        /// Opens the screenshot notice (Plenty Core 0.34.7; Declan, 25 Dec 2026): "This screenshot was blocked by
        /// default for your privacy.", Keep screenshots blocked (the main button; Back too), Allow screenshot once
        /// (Plenty Core 0.34.8) and Turn screenshots on, stacked, with Do not show again under them, unticked.
        /// `then` gets what was chosen; the app keeps it with [`$crate::screenshots::answer`], turns Hide from
        /// screenshots off when asked to, and for Allow screenshot once takes the one screenshot
        /// (`plenty_shell::files::screenshot_once`).
        #[allow(dead_code)]
        pub(crate) fn open_screenshot_notice(
            w: &$window,
            then: impl FnOnce($crate::screenshots::Answer) + 'static,
        ) {
            use $crate::words::word;
            plenty_ask_open(
                w,
                word("plenty_core_screenshot_notice_title"),
                word("plenty_core_screenshot_notice_body"),
                word("plenty_core_screenshot_notice_keep"),
                word("plenty_core_screenshot_notice_turn_on"),
                false,
                None,
                word("plenty_core_screenshot_notice_tick"),
                word("plenty_core_screenshot_notice_once"),
                "screenshot",
                Box::new(move |keep, _, ticked, once| {
                    if once {
                        then($crate::screenshots::Answer::once())
                    } else {
                        then($crate::screenshots::Answer::chosen(keep, ticked))
                    }
                }),
            );
        }

        /// Asks `tried()` every second (the app's `plenty_shell::files::screenshot_tried`, after
        /// `plenty_shell::files::watch_screenshots` when its screen starts) and calls `then(&window)` when someone
        /// tried a screenshot: the app shows the notice when [`$crate::screenshots::show_notice`] says so.
        #[allow(dead_code)]
        pub(crate) fn watch_for_screenshots(
            w: &$window,
            tried: impl Fn() -> bool + 'static,
            then: impl Fn(&$window) + 'static,
        ) {
            use slint::ComponentHandle;
            let weak = w.as_weak();
            let timer = slint::Timer::default();
            timer.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_secs(1),
                move || {
                    if let Some(w) = weak.upgrade() {
                        if tried() {
                            then(&w);
                        }
                    }
                },
            );
            PLENTY_SCREENSHOT_WATCH.with(|t| *t.borrow_mut() = Some(timer));
        }

        /// Closes the dialog Rust opened, as Cancel, if one is open.
        #[allow(dead_code)]
        pub(crate) fn close_ask(w: &$window) {
            use slint::ComponentHandle;
            let g = w.global::<PlentyAskHost>();
            if g.get_open() {
                g.invoke_close_with(false);
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replaced_dialog_takes_its_safe_choice() {
        assert!(!replaced_answer(false));
        // the screenshot notice's main button keeps screenshots blocked
        assert!(replaced_answer(true));
        let kept = crate::screenshots::Answer::chosen(replaced_answer(true), false);
        assert!(!kept.turn_on && !kept.never_again);
    }

    #[test]
    fn ok_waits_for_a_password() {
        assert!(!ok_enabled(true, "   "));
        assert!(ok_enabled(true, " a "));
        assert!(ok_enabled(false, ""));
    }
}
