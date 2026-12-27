//! Core's answers to the shared Settings rows every app has (Plenty Core 0.34.3; Talk's check found apps that
//! didn't answer them): Sync through a folder's **Lock the sync files** (`folder_lock`), Backups' **Back up now**
//! (`backup_now`) and the **backup password** switch (`plenty_backup_password`), with the password box's OK off
//! while nothing is typed.
//!
//! The app gives what only it can do as a [`SharedRowsPhone`] (its folder sync's lock, its backup); Core asks the
//! questions with the one menu and the one dialog ([`crate::menu_glue!`], [`crate::ask_glue!`]) and says what
//! happened through the app's `said`. An app that answers a row itself keeps doing so: Core answers only the rows
//! the app hands to `answer_shared_row` (made by [`crate::shared_rows_glue!`]).
//!
//! ```
//! use plenty_ui::shared_rows::{is_shared_row, lock_place, BACKUP_NOW, FOLDER_LOCK};
//! assert!(is_shared_row(FOLDER_LOCK) && is_shared_row(BACKUP_NOW));
//! assert!(!is_shared_row("pair"));
//! assert_eq!(lock_place("own"), 1);
//! assert_eq!(lock_place("anything else"), 0);
//! ```

/// Sync through a folder's Lock the sync files.
pub const FOLDER_LOCK: &str = "folder_lock";
/// Backups' Back up now.
pub const BACKUP_NOW: &str = "backup_now";
/// Backups' backup password switch.
pub const BACKUP_PASSWORD: &str = "plenty_backup_password";
/// The ways the sync files can be locked, in the menu's order.
pub const LOCKS: [&str; 3] = ["backup", "own", "none"];

/// What happened, in words for the app to show ("" for nothing to say); called on any thread.
pub type Done = Box<dyn FnOnce(String) + Send>;

/// What only the app can do for the shared rows. Every call may take a while: the app does the work off the screen's
/// thread (a password's key is made slowly on purpose) and calls `done` when it's finished.
pub trait SharedRowsPhone {
    /// How the folder sync's files are locked now: `backup`, `own` or `none` (`Keep::lock().name()`).
    fn sync_lock(&self) -> String;
    /// Whether a backup password is set on this phone.
    fn has_backup_password(&self) -> bool;
    /// Locks the folder sync's files: `backup`, `own` (with its password) or `none` (`Keep::set_lock`, then
    /// `Keep::set_folder_password` for `own`).
    fn set_sync_lock(&self, lock: &str, password: Option<String>, done: Done);
    /// Sets the backup password, or takes it away (`None`).
    fn set_backup_password(&self, password: Option<String>, done: Done);
    /// Backs up now (asking where first if there's no folder yet).
    fn back_up_now(&self, done: Done);
}

/// Whether `id` is a row Core can answer (an action row's id, or the backup password switch's key).
pub fn is_shared_row(id: &str) -> bool {
    matches!(id, FOLDER_LOCK | BACKUP_NOW | BACKUP_PASSWORD)
}

/// Where a lock is in the menu (an unknown one is the first, the backup password, as the page shows it).
pub fn lock_place(lock: &str) -> usize {
    LOCKS.iter().position(|l| *l == lock).unwrap_or(0)
}

/// Makes, for the app's window type (which also has [`crate::menu_glue!`] and [`crate::ask_glue!`] in the same
/// module):
/// - `answer_shared_row(&window, id, phone, said) -> bool`: answers `folder_lock` or `backup_now` (false for any
///   other row, which the app answers);
/// - `toggled_shared(&window, key, on, phone, said) -> bool`: answers the backup password switch (on asks for the
///   password, off takes it away).
///
/// `phone` is the app's [`SharedRowsPhone`]; `said(&window, words)` shows what happened (the page's message) and
/// draws the page again, on the screen's thread.
///
/// ```ignore
/// plenty_ui::menu_glue!(TalkWindow);
/// plenty_ui::ask_glue!(TalkWindow);
/// plenty_ui::shared_rows_glue!(TalkWindow);
/// if answer_shared_row(&win, id, rows.clone(), |w, words| { w.set_message(words.into()); show_settings(w) }) { return; }
/// ```
#[macro_export]
macro_rules! shared_rows_glue {
    ($window:ty) => {
        /// What happened, back on the screen's thread.
        #[allow(dead_code)]
        fn plenty_rows_back(w: &$window, said: fn(&$window, String)) -> $crate::shared_rows::Done {
            use slint::ComponentHandle;
            let weak = w.as_weak();
            Box::new(move |words| {
                let _ = weak.upgrade_in_event_loop(move |w| said(&w, words));
            })
        }

        /// Answers Lock the sync files or Back up now; false for any other row.
        #[allow(dead_code)]
        pub(crate) fn answer_shared_row(
            w: &$window,
            id: &str,
            phone: std::sync::Arc<dyn $crate::shared_rows::SharedRowsPhone + Send + Sync>,
            said: fn(&$window, String),
        ) -> bool {
            use slint::ComponentHandle;
            use $crate::words::word;
            match id {
                $crate::shared_rows::BACKUP_NOW => {
                    phone.back_up_now(plenty_rows_back(w, said));
                    true
                }
                $crate::shared_rows::FOLDER_LOCK => {
                    let at = $crate::shared_rows::lock_place(&phone.sync_lock());
                    let items: Vec<MenuItem> = [
                        "plenty_sync_lock_backup",
                        "plenty_sync_lock_own",
                        "plenty_sync_lock_none",
                    ]
                    .iter()
                    .enumerate()
                    .map(|(i, k)| MenuItem {
                        title: word(k).into(),
                        line: slint::SharedString::new(),
                        ticked: i == at,
                        danger: false,
                    })
                    .collect();
                    let weak = w.as_weak();
                    open_centred(w, word("plenty_sync_lock"), items, move |picked| {
                        let Some(w) = weak.upgrade() else { return };
                        match picked {
                            // the way it's locked now, picked again: nothing changes (a password of their own can
                            // be given a new one)
                            Some(i) if i == at && i != 1 => {}
                            Some(0) if phone.has_backup_password() => {
                                phone.set_sync_lock("backup", None, plenty_rows_back(&w, said));
                            }
                            Some(0) => open_confirm(
                                &w,
                                word("plenty_sync_lock"),
                                word("plenty_sync_no_backup_password"),
                                word("ok"),
                                "",
                                false,
                                |_| {},
                            ),
                            Some(1) => {
                                let back = plenty_rows_back(&w, said);
                                // the family rule: a password that seals data is at least 8 characters
                                open_new_password(
                                    &w,
                                    word("plenty_sync_password_title"),
                                    word("plenty_sync_password_body"),
                                    move |pw| {
                                        if let Some(pw) = pw {
                                            phone.set_sync_lock("own", Some(pw), back);
                                        }
                                    },
                                );
                            }
                            Some(2) => {
                                let back = plenty_rows_back(&w, said);
                                open_confirm(
                                    &w,
                                    word("plenty_sync_lock_none_title"),
                                    word("plenty_sync_lock_none_body"),
                                    word("plenty_sync_lock_none_yes"),
                                    word("cancel"),
                                    true,
                                    move |yes| {
                                        if yes {
                                            phone.set_sync_lock("none", None, back);
                                        }
                                    },
                                );
                            }
                            _ => {}
                        }
                    });
                    true
                }
                _ => false,
            }
        }

        /// Answers the backup password switch (on: asks for the password; off: takes it away); false for any other
        /// switch.
        #[allow(dead_code)]
        pub(crate) fn toggled_shared(
            w: &$window,
            key: &str,
            on: bool,
            phone: std::sync::Arc<dyn $crate::shared_rows::SharedRowsPhone + Send + Sync>,
            said: fn(&$window, String),
        ) -> bool {
            use $crate::words::word;
            // instant sync, Only on Wi-Fi and Only while charging (Plenty Core 0.35.0): the shell answers them
            if $crate::sync_needs::toggled(key, on) {
                return true;
            }
            if key != $crate::shared_rows::BACKUP_PASSWORD {
                return false;
            }
            let back = plenty_rows_back(w, said);
            if on {
                // the family rule: a password that seals data is at least 8 characters
                open_new_password(
                    w,
                    word("plenty_backup_password"),
                    word("plenty_backup_password_info"),
                    move |pw| match pw {
                        Some(pw) => phone.set_backup_password(Some(pw), back),
                        // Cancel: the switch is drawn off again
                        None => back(String::new()),
                    },
                );
            } else {
                phone.set_backup_password(None, back);
            }
            true
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_core_answers() {
        for id in [FOLDER_LOCK, BACKUP_NOW, BACKUP_PASSWORD] {
            assert!(is_shared_row(id));
        }
        assert!(!is_shared_row("choose_folder"));
        assert_eq!(LOCKS.map(lock_place), [0, 1, 2]);
    }
}
