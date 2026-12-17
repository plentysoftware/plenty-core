//! Every collection the server knows (`plenty-connect/src/store.mjs` `COLLECTIONS`, `PRIVATE_ONLY`).
//!
//! ```
//! use plenty_model::collections::{is_collection, is_private_only};
//! assert!(is_collection("notes"));
//! assert!(is_private_only("budget"));
//! assert!(!is_collection("zzz"));
//! ```

/// Each collection and what the server calls it.
pub const COLLECTIONS: &[(&str, &str)] = &[
    ("contacts", "Contacts"),
    ("calls", "Call history"),
    ("messages", "Messages"),
    ("calendars", "Calendars"),
    ("events", "Calendar events"),
    ("notes", "Notes"),
    ("todo", "To-do lists"),
    ("places", "Saved places and lists"),
    ("tracks", "Tracks"),
    ("settings", "Settings and colours"),
    ("alarms", "Alarms, timers, world clocks and Clock settings"),
    ("recordings", "Voice recordings"),
    ("wallet", "Wallet cards, passes and tickets"),
    ("recipes", "Recipes"),
    ("mealplan", "Meal plan"),
    ("warranties", "Warranties, their receipts and claims"),
    (
        "photoshares",
        "Photos sent to family (until they have them)",
    ),
    ("planthomes", "Plant homes and spots"),
    ("plants", "Plants and their care journals"),
    ("weather", "Weather places and settings"),
    ("mailsettings", "Mail settings backups (locked)"),
    (
        "budget",
        "Budget: accounts, entries, plans, bills, goals and receipt items",
    ),
    (
        "pricetracker",
        "Prices being watched, price history and Price Tracker settings",
    ),
    (
        "bookmarks",
        "Links, folders, the reading list, page copies and Rules",
    ),
    (
        "news",
        "Feeds and folders, what you've read, liked and saved stories, how Today looks",
    ),
];

/// Collections that can only ever be their owner's.
pub const PRIVATE_ONLY: &[&str] = &[
    "weather",
    "mailsettings",
    "budget",
    "pricetracker",
    "settings",
];

/// Whether the server keeps this collection.
///
/// ```
/// assert!(plenty_model::collections::is_collection("todo"));
/// ```
pub fn is_collection(name: &str) -> bool {
    COLLECTIONS.iter().any(|(c, _)| *c == name)
}

/// Whether records in it can only ever be their owner's.
///
/// ```
/// assert!(plenty_model::collections::is_private_only("weather"));
/// ```
pub fn is_private_only(name: &str) -> bool {
    PRIVATE_ONLY.contains(&name)
}

/// Whether a name could be a collection: `^[a-z][a-z0-9]{0,30}$` (a newer server's, if this one doesn't keep it).
///
/// ```
/// assert!(plenty_model::collections::is_collection_name("zzz"));
/// assert!(!plenty_model::collections::is_collection_name("Zzz!"));
/// ```
pub fn is_collection_name(name: &str) -> bool {
    let mut b = name.bytes();
    matches!(b.next(), Some(c) if c.is_ascii_lowercase())
        && name.len() <= 31
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}
