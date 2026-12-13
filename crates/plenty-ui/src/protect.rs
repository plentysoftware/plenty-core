//! A new password's rules (the Kotlin `PlentyProtect.askPassword`), for `PasswordFields`: at least [MIN_LENGTH]
//! characters, and the same twice. The password is never logged or kept here.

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

/// Whether a new password is fine, or the problem to show.
///
/// ```
/// use plenty_ui::protect::{check, Problem};
/// assert!(check("a few words", "a few words").is_ok());
/// assert!(matches!(check("short", "short"), Err(Problem::Pass(_))));
/// assert!(matches!(check("a few words", "a few word"), Err(Problem::Again(_))));
/// ```
pub fn check(pass: &str, again: &str) -> Result<(), Problem> {
    if pass.chars().count() < MIN_LENGTH {
        return Err(Problem::Pass(fill(
            "plenty_protect_too_short",
            &[&MIN_LENGTH.to_string()],
        )));
    }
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
