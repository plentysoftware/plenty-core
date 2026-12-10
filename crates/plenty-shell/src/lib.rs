//! The one shared layer that reaches the phone's system (Keystore, notifications, widgets).
//!
//! Part of Plenty Core. Nothing is built here yet: see `docs/PLAN.md` for the phases and
//! `docs/PLENTY-CORE.md` for what belongs in this crate.

/// The name of this crate, so the workspace has something to build and test until the real code lands.
pub const CRATE: &str = "plenty-shell";

#[cfg(test)]
mod tests {
    #[test]
    fn has_a_name() {
        assert_eq!(super::CRATE, "plenty-shell");
    }
}
