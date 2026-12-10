//! An app's storage on the phone: records, the recycle bin and files by hash.
//!
//! Part of Plenty Core. Nothing is built here yet: see `docs/PLAN.md` for the phases and
//! `docs/PLENTY-CORE.md` for what belongs in this crate.

/// The name of this crate, so the workspace has something to build and test until the real code lands.
pub const CRATE: &str = "plenty-store";

#[cfg(test)]
mod tests {
    #[test]
    fn has_a_name() {
        assert_eq!(super::CRATE, "plenty-store");
    }
}
