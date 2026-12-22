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
            static PLENTY_ASK_THEN: std::cell::RefCell<Option<Box<dyn FnOnce(bool, String)>>> =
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
            then: Box<dyn FnOnce(bool, String)>,
        ) {
            use slint::ComponentHandle;
            // one open already is answered as Cancel first
            if let Some(old) = PLENTY_ASK_THEN.with(|t| t.borrow_mut().take()) {
                old(false, String::new());
            }
            let g = w.global::<PlentyAskHost>();
            g.on_done(|yes, text| {
                if let Some(then) = PLENTY_ASK_THEN.with(|t| t.borrow_mut().take()) {
                    then(yes, text.to_string());
                }
            });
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
                Box::new(move |yes, _| then(yes)),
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
                Box::new(move |yes, text| {
                    then((yes && $crate::ask::ok_enabled(true, &text)).then_some(text))
                }),
            );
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
