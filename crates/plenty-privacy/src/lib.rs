//! The privacy round's shared pieces (docs/PRIVACY-ROUND.md; Declan's answers P1 to P4, 16 December 2026). Each app
//! turns on only the pieces that fit it.
//!
//! - [`strip`]: Share privately, taking location and hidden details out of pictures, PDFs and office files.
//! - [`names`]: plain file names when sharing (`photo-1.jpg`).
//! - [`rough`]: a location rounded to about a suburb for outside services.
//! - [`lock`]: the file lock, in the open age format.
//! - [`clipboard`]: clearing the clipboard a while after copying something sensitive.
//! - [`keep`]: Keep for, cleaning up piled-up things after a set time.
//! - [`sent`]: What this app sent, a month's list of the outside addresses reached.
//! - [`genuine`]: Is this app genuine?, the app's signature against the Plenty app key.
//! - [`switches`]: the settings' keys and their starting values.
//!
//! ```
//! assert_eq!(plenty_privacy::names::plain_names(&["IMG_20261214_183012.jpg"]), vec!["photo-1.jpg"]);
//! ```

pub mod clipboard;
pub mod genuine;
pub mod keep;
pub mod lock;
pub mod names;
pub mod rough;
pub mod sent;
pub mod strip;
pub mod switches;

/// What went wrong, in plain words.
#[derive(Debug, thiserror::Error)]
pub enum PrivacyError {
    /// Reading or writing the file failed.
    #[error("The file couldn't be read or written.")]
    Io(#[from] std::io::Error),
    /// The file isn't what its kind says (a broken picture, PDF or office file).
    #[error("The file looks damaged, so its hidden details couldn't be taken out.")]
    Broken,
    /// Too big to clean on the phone.
    #[error("The file is too big to take its hidden details out.")]
    TooBig,
    /// The password didn't open the file.
    #[error("That password doesn't open this file.")]
    WrongPassword,
    /// Not a locked file.
    #[error("This file isn't locked.")]
    NotLocked,
    /// Locked with settings that would take the phone far too long to open.
    #[error("This file was locked in a way that would take this phone too long to open.")]
    TooHardToOpen,
    /// No password given.
    #[error("Type a password first.")]
    NoPassword,
}
