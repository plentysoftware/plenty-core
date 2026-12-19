//! Every Plenty app, typed once (Plenty Core 0.34.0): [`FAMILY`] and [`SYNCING`] are written from `family.toml` (beside
//! this crate's `Cargo.toml`) by its build script. `plenty_sync::family` re-exports them, the shell's manifest lists
//! them (`tools/family.py`), and the Connect server checks its own list against them at the tag it pins.
//!
//! ```
//! use plenty_model::family::{find, FAMILY, SYNCING};
//! assert_eq!(FAMILY.first().map(|a| a.package), Some("org.plentysoftware.connect"));
//! assert_eq!(find("org.plentysoftware.todo.debug").map(|a| a.slug), Some("to-do"));
//! assert!(SYNCING.contains(&"org.plentysoftware.bookmarks"));
//! assert!(find("com.example.other").is_none());
//! ```

/// The key an app is signed with, and so trusted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigningKey {
    /// The family's one release key.
    Plenty,
    /// Restock's own key (its own brand), pinned by its certificate.
    Restock,
}

/// One Plenty app, as `family.toml` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FamilyApp {
    /// Its release package (a debug build adds `.debug`).
    pub package: &'static str,
    /// Its name without "Plenty" ("To Do"); Plenty Connect keeps it.
    pub short: &'static str,
    /// Its page's name on plentysoftware.org and in F-Droid's list ("to-do").
    pub slug: &'static str,
    /// Whether it syncs through Plenty Connect.
    pub syncs: bool,
    /// Whether it answers the family door (`content://<package>.plentyconnect`).
    pub door: bool,
    /// The key it's signed with.
    pub key: SigningKey,
    /// Its collections on the server (filled with the data-kind contract; empty until then).
    pub collections: &'static [&'static str],
    /// Its Household restore check reads its things back on screen after a fresh install and join (plan 1.7):
    /// only then does "Use Plenty Connect?" promise "everything of yours comes straight down" (plan 1.8). Set in the
    /// same pull request that makes the app's seed pass.
    pub restore_checked: bool,
}

include!(concat!(env!("OUT_DIR"), "/family.rs"));

/// The app with this package, a debug build's (`.debug`) included.
pub fn find(package: &str) -> Option<&'static FamilyApp> {
    let id = package.strip_suffix(".debug").unwrap_or(package);
    FAMILY.iter().find(|a| a.package == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_list_is_sound() {
        assert!(FAMILY.len() >= 30);
        let packages: BTreeSet<_> = FAMILY.iter().map(|a| a.package).collect();
        let slugs: BTreeSet<_> = FAMILY.iter().map(|a| a.slug).collect();
        assert_eq!(packages.len(), FAMILY.len(), "a package is listed twice");
        assert_eq!(slugs.len(), FAMILY.len(), "a slug is listed twice");
        for a in FAMILY {
            assert!(
                a.package.starts_with("org.plentysoftware."),
                "{}",
                a.package
            );
            assert!(!a.package.ends_with(".debug"), "{}", a.package);
            assert!(!a.short.is_empty(), "{}", a.package);
            assert!(
                !a.slug.is_empty() && a.slug.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{}",
                a.package
            );
            // an app that syncs is reached through the door
            assert!(!a.syncs || a.door, "{}", a.package);
            for c in a.collections {
                assert!(crate::collections::is_collection_name(c), "{c}");
            }
        }
        // Plenty Connect is asked first, and doesn't sync itself
        assert_eq!(
            FAMILY.first().map(|a| (a.package, a.syncs)),
            Some(("org.plentysoftware.connect", false))
        );
        // only Restock has its own key
        assert_eq!(
            FAMILY
                .iter()
                .filter(|a| a.key == SigningKey::Restock)
                .map(|a| a.package)
                .collect::<Vec<_>>(),
            vec!["org.plentysoftware.restock"]
        );
    }

    #[test]
    fn syncing_is_the_apps_that_sync_in_order() {
        let from_list: Vec<_> = FAMILY
            .iter()
            .filter(|a| a.syncs)
            .map(|a| a.package)
            .collect();
        assert_eq!(SYNCING, from_list.as_slice());
        // the Kotlin PlentyApps.SYNCING comes first, in its order
        let kotlin = [
            "talk",
            "phone",
            "messages",
            "contacts",
            "calendar",
            "notes",
            "todo",
            "restock",
            "budget",
            "maps",
            "clock",
            "recorder",
            "wallet",
            "music",
            "recipes",
            "files",
            "warranty",
            "gallery",
            "plants",
            "mail",
            "weather",
            "pricetracker",
        ]
        .map(|n| format!("org.plentysoftware.{n}"));
        assert!(SYNCING.len() > kotlin.len());
        for (want, got) in kotlin.iter().zip(SYNCING) {
            assert_eq!(want, got);
        }
        // and the apps 0.33.0's hand-typed list missed
        for n in [
            "bookmarks",
            "news",
            "health",
            "find",
            "codescanner",
            "refuel",
            "littlejoey",
        ] {
            assert!(
                SYNCING.contains(&format!("org.plentysoftware.{n}").as_str()),
                "{n}"
            );
        }
    }
}
