//! Backups and Move (`docs/PLENTY-CORE.md` §11): the Export everything file (the same zip as the Kotlin
//! `PlentyEverything` writes), scheduled backups (which to keep, when one is due, locked with the backup password),
//! and the rules every setting coming in from a file goes through (`PlentySettingsRules`).
//!
//! Folders, scheduling and the password's safe keeping are the shell's; the screens are `plenty-ui`'s.
//!
//! ```
//! assert!(plenty_backup::settings::is_secret("app_pin"));
//! assert!(!plenty_backup::settings::is_secret("shopping_tab"));
//! ```

pub mod csv;
pub mod everything;
pub mod lan;
pub mod schedule;
pub mod send;
pub mod settings;
pub mod unpack;
pub mod vcard;

/// Something went wrong with a backup or an Export everything file, in plain words.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    /// The file was made by a newer version of the app.
    #[error("That file was made by a newer version of this app. Update this app on this phone, then try again.")]
    Newer,
    /// Nothing asked for could go in.
    #[error("That didn't work. Try again.")]
    Nothing,
    /// The file couldn't be written or read (no room, a damaged file).
    #[error("There isn't room on this phone to make the file, or it couldn't be written.")]
    Write,
    /// A locked backup couldn't be made.
    #[error("The backup couldn't be locked with the backup password.")]
    Lock,
}
