//! A new password's rules (the Kotlin `PlentyProtect.askPassword`), for `PasswordFields`: at least [MIN_LENGTH]
//! characters, and the same twice. The password is never logged or kept here.
//!
//! The family rule (Plenty Core 0.35.0; the Standard 5.0.1): every password that seals data (the backup password,
//! the sync files' own password, an export's lock, a locked note) is at least 8 characters when it's chosen. Only
//! a new one is checked: an old shorter one still opens what it sealed. [`long_enough`] is the one check, and
//! `ask_glue!`'s `open_new_password` asks again with its words until it passes.

use crate::words::{fill, word};

/// The shortest password allowed (the Kotlin `PlentyProtect.MIN_LENGTH`).
pub const MIN_LENGTH: usize = 8;

/// Which box a problem belongs under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Under Password.
    Pass(String),
    /// Under The password again.
    Again(String),
}

/// Whether a new password is long enough to seal data: Err with the words to show under it ("At least 8
/// characters. A few words works well.").
///
/// ```
/// assert!(plenty_ui::protect::long_enough("a few words").is_ok());
/// assert!(plenty_ui::protect::long_enough("1234567").is_err());
/// assert!(plenty_ui::protect::long_enough("  1234567 ").is_err(), "spaces at the ends don't count");
/// ```
pub fn long_enough(pass: &str) -> Result<(), String> {
    if pass.trim().chars().count() < MIN_LENGTH {
        return Err(fill("plenty_protect_too_short", &[&MIN_LENGTH.to_string()]));
    }
    Ok(())
}

/// Whether a new password is fine, or the problem to show.
///
/// ```
/// use plenty_ui::protect::{check, Problem};
/// assert!(check("a few words", "a few words").is_ok());
/// assert!(matches!(check("short", "short"), Err(Problem::Pass(_))));
/// assert!(matches!(check("a few words", "a few word"), Err(Problem::Again(_))));
/// ```
pub fn check(pass: &str, again: &str) -> Result<(), Problem> {
    long_enough(pass).map_err(Problem::Pass)?;
    if pass != again {
        return Err(Problem::Again(word("plenty_protect_mismatch").to_string()));
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn too_short_says_how_long() {
        match check("1234567", "1234567") {
            Err(Problem::Pass(s)) => assert!(s.contains('8') && !s.contains('%'), "{s}"),
            other => panic!("{other:?}"),
        }
        assert!(check("12345678", "12345678").is_ok());
    }
}
