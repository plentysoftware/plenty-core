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
//!   Keep screenshots blocked (the main button, and Back) or Turn screenshots on, with Do not show again under them;
//!   `then` gets the [`crate::screenshots::Answer`];
//! - `watch_for_screenshots(&window, tried, then)`: asks `tried()` every second (the app's
//!   `plenty_shell::files::screenshot_tried`) and calls `then(&window)` when a screenshot was tried;
//! - `close_ask(&window)`: closes the one open as Cancel.
//!
//! The app's `.slint` exports `PlentyAskHost` beside `PlentyTheme`.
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
            static PLENTY_ASK_THEN: std::cell::RefCell<Option<Box<dyn FnOnce(bool, String, bool)>>> =
                const { std::cell::RefCell::new(None) };
            static PLENTY_SCREENSHOT_WATCH: std::cell::RefCell<Option<slint::Timer>> =
                const { std::cell::RefCell::new(None) };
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
            then: Box<dyn FnOnce(bool, String, bool)>,
        ) {
            use slint::ComponentHandle;
            // one open already is answered as Cancel first
            if let Some(old) = PLENTY_ASK_THEN.with(|t| t.borrow_mut().take()) {
                old(false, String::new(), false);
            }
            let g = w.global::<PlentyAskHost>();
            let weak = w.as_weak();
            g.on_done(move |yes, text| {
                let ticked = weak
                    .upgrade()
                    .is_some_and(|w| w.global::<PlentyAskHost>().get_ticked());
                if let Some(then) = PLENTY_ASK_THEN.with(|t| t.borrow_mut().take()) {
                    then(yes, text.to_string(), ticked);
                }
            });
            // a notice with a tick (Do not show again): Back is its main button (Keep screenshots blocked), never
            // the other one
            g.set_tick_label(tick.into());
            g.set_ticked(false);
            g.set_back_is_main(!tick.is_empty());
            g.set_title(title.into());
            g.set_body(body.into());
            g.set_main_label(yes.into());
            g.set_cancel_label(no.into());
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
                Box::new(move |yes, _, _| then(yes)),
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
                Box::new(move |yes, text, _| {
                    then((yes && $crate::ask::ok_enabled(true, &text)).then_some(text))
                }),
            );
        }

        /// Opens the screenshot notice (Plenty Core 0.34.7; Declan, 25 Dec 2026): "This screenshot was blocked by
        /// default for your privacy.", Keep screenshots blocked (the main button; Back too) and Turn screenshots on,
        /// with Do not show again under them, unticked. `then` gets what was chosen; the app keeps it with
        /// [`$crate::screenshots::answer`] and turns Hide from screenshots off when asked to.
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
                Box::new(move |keep, _, ticked| {
                    then($crate::screenshots::Answer::chosen(keep, ticked))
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
    fn ok_waits_for_a_password() {
        assert!(!ok_enabled(true, "   "));
        assert!(ok_enabled(true, " a "));
        assert!(ok_enabled(false, ""));
    }
}
