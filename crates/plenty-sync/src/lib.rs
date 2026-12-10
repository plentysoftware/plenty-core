//! The client engine: join, hello, push, pull, restore, files, phone-to-phone and folder sync.
//!
//! Part of Plenty Core. Nothing is built here yet: see `docs/PLAN.md` for the phases and
//! `docs/PLENTY-CORE.md` for what belongs in this crate.

/// The name of this crate, so the workspace has something to build and test until the real code lands.
pub const CRATE: &str = "plenty-sync";

#[cfg(test)]
mod tests {
    #[test]
    fn has_a_name() {
        assert_eq!(super::CRATE, "plenty-sync");
    }
}
