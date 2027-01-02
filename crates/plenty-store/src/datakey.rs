//! What to do with the app's data key when the store opens (Plenty Core 0.35.5: every store sealed by default).
//! The key is made once on the phone and kept wrapped by a Keystore key (`plenty_shell::secret::data_key`); the
//! Keystore says which of four states it's in, and only one of them, [`KeyState::Gone`], ever starts the store again,
//! and then nothing is deleted ([`crate::Store::start_again`] keeps the old copy whole beside it).
//!
//! ```
//! use plenty_store::datakey::{step, KeyState, Step};
//! assert_eq!(step(KeyState::Open, true), Step::UseKey);
//! assert_eq!(step(KeyState::Gone, true), Step::StartAgain);
//! assert_eq!(step(KeyState::Gone, false), Step::NewKey, "nothing was sealed, so nothing is lost");
//! assert_eq!(step(KeyState::Failing, true), Step::TryLater, "never start again on a passing fault");
//! ```

/// What the Keystore says of the kept data key (`PlentySecret.dataKeyState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    /// The kept key opens.
    Open,
    /// No key kept yet: the first open on this phone (one is made).
    Fresh,
    /// Gone for good: the Keystore key is missing or invalidated (a new phone, a restore from a backup, a factory
    /// reset), so what it sealed can never open here again.
    Gone,
    /// The Keystore failed just now for some other reason: change nothing, try again later.
    Failing,
}

impl KeyState {
    /// From `PlentySecret.dataKeyState`'s number (0 open, 1 fresh, 2 gone, 3 failing); anything else is taken as
    /// failing, which changes nothing.
    pub fn from_code(code: i32) -> KeyState {
        match code {
            0 => KeyState::Open,
            1 => KeyState::Fresh,
            2 => KeyState::Gone,
            _ => KeyState::Failing,
        }
    }
}

/// What the app does, from the key's state and whether the store holds anything sealed ([`crate::Store::holds_sealed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Open the key (making it on the first open) and use it.
    UseKey,
    /// The old key is gone and nothing here was sealed with it: forget it and make a new one; nothing is lost.
    NewKey,
    /// The old key is gone and the store holds what it sealed: keep the old copy aside whole
    /// ([`crate::Store::start_again`]), make a new key, and get everything again from Plenty Connect or a backup.
    StartAgain,
    /// The Keystore isn't answering: leave everything as it is and try again later.
    TryLater,
}

/// What to do (see [`Step`]).
pub fn step(state: KeyState, holds_sealed: bool) -> Step {
    match (state, holds_sealed) {
        (KeyState::Open, _) | (KeyState::Fresh, false) => Step::UseKey,
        (KeyState::Gone, false) => Step::NewKey,
        // no key kept, yet something here is sealed (the app's preferences were cleared or restored without it):
        // the key it was sealed with is gone just the same
        (KeyState::Gone | KeyState::Fresh, true) => Step::StartAgain,
        (KeyState::Failing, _) => Step::TryLater,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_key_gone_for_good_starts_again() {
        for sealed in [false, true] {
            assert_eq!(step(KeyState::Open, sealed), Step::UseKey);
            assert_eq!(step(KeyState::Failing, sealed), Step::TryLater);
        }
        assert_eq!(step(KeyState::Fresh, false), Step::UseKey);
        assert_eq!(
            step(KeyState::Fresh, true),
            Step::StartAgain,
            "a sealed store with no key kept"
        );
        assert_eq!(step(KeyState::Gone, true), Step::StartAgain);
        assert_eq!(step(KeyState::Gone, false), Step::NewKey);
        assert_eq!(KeyState::from_code(2), KeyState::Gone);
        assert_eq!(KeyState::from_code(0), KeyState::Open);
        assert_eq!(KeyState::from_code(1), KeyState::Fresh);
        // a number it doesn't know changes nothing
        assert_eq!(KeyState::from_code(-1), KeyState::Failing);
        assert_eq!(KeyState::from_code(9), KeyState::Failing);
    }
}
