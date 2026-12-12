//! Every shared word, in plain Australian English, in one place (the Kotlin shared strings). Apps add only their own.
//! Say "people", not "users"; a problem always says what happened and what to do.

/// Words for the pieces every app shares.
pub mod shared {
    /// The main button that confirms.
    pub const OK: &str = "OK";
    /// Cancel.
    pub const CANCEL: &str = "Cancel";
    /// Save.
    pub const SAVE: &str = "Save";
    /// Undo, on a message.
    pub const UNDO: &str = "Undo";
    /// Settings (the cog's spoken label).
    pub const SETTINGS: &str = "Settings";
    /// Search.
    pub const SEARCH: &str = "Search";
    /// Back (the arrow's spoken label).
    pub const BACK: &str = "Back";
    /// More options (the ⋮).
    pub const MORE: &str = "More options";
    /// Filter (the funnel).
    pub const FILTER: &str = "Filter";
    /// Sort.
    pub const SORT: &str = "Sort";
    /// Something went wrong that the app can't explain better.
    pub const FAILED: &str = "That didn't work. Try again.";
    /// The recycle bin, explained once.
    pub const BIN_TOLD: &str =
        "Deleted things wait in the recycle bin for 30 days, then go for good.";
    /// Moved to the bin.
    pub const MOVED_TO_BIN: &str = "Moved to the bin";
    /// Put back from the bin.
    pub const PUT_BACK: &str = "Put back";
    /// Empty the bin.
    pub const EMPTY_BIN: &str = "Empty bin";
    /// First open's main button.
    pub const START_FRESH: &str = "Start fresh";
    /// First open: bring in a backup.
    pub const BRING_IN_BACKUP: &str = "Bring in a backup";
    /// First open: join Plenty Connect.
    pub const JOIN_CONNECT: &str = "Join Plenty Connect";
}

/// The order of the shared Settings (the Standard's §8), each with its title.
pub const SETTINGS_ORDER: &[&str] = &[
    "Plenty Connect",
    "Your data",
    "Backups",
    "Make it yours",
    "Accessibility",
    "Language and region",
    "Format",
    "Notifications",
    "Privacy and security",
    "About",
];

#[cfg(test)]
mod tests {
    #[test]
    fn plain_words() {
        for w in [super::shared::FAILED, super::shared::BIN_TOLD] {
            assert!(!w.to_lowercase().contains("user"), "say people, not users");
            assert!(w.ends_with('.'));
        }
    }
}
