//! What's new (Plenty Core 0.35.0, C11; design page 19; the Standard 5.0.1 §8.13), like Restock's: shown once after
//! every update, before the app's first screen, with the version, its date and up to four plain-word changes, each
//! on a rounded-square icon tile (`WhatsNewScreen`, never a pill). Updates skipped since the last one seen are said
//! under them ("You skipped 2 updates") and readable in full, newest first, as is every version from Settings ›
//! About › What's new.
//!
//! The app supplies its entries (a small JSON file it carries, newest first or not); Core keeps the bookkeeping: the
//! version last seen is kept under [`SEEN_KEY`] in the app's settings. A new install shows nothing (it isn't an
//! update) and starts from its own version.
//!
//! ```
//! use plenty_ui::whats_new::{parse, show, Show};
//! let notes = parse(r#"[{"version":"0.25.0","date":"26 December 2026","items":[
//!     {"icon":"share","title":"Share a contact","line":"Send a card to family"}]},
//!     {"version":"0.24.9","date":"23 December 2026","items":[]}]"#);
//! assert_eq!(show(&notes, "", "0.25.0"), Show::Nothing { save: "0.25.0".into() });
//! assert!(matches!(show(&notes, "0.24.8", "0.25.0"), Show::After { skipped: 1, .. }));
//! assert_eq!(show(&notes, "0.25.0", "0.25.0"), Show::Seen);
//! ```

use std::cmp::Ordering;

use serde_json::Value;

use crate::words::{fill, word};

/// Where the version last seen is kept, in the app's own settings.
pub const SEEN_KEY: &str = "plenty_whats_new_seen";

/// The most changes shown after an update (the rest are on the full list).
pub const MOST_AFTER: usize = 4;

/// One change, in plain words: an icon name from Core's icons, a short title and the line under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The icon (one of `plenty_ui::icons::names()`), drawn on an `IconTile`.
    pub icon: String,
    /// "Share a contact".
    pub title: String,
    /// "Send a card to family, by QR code, or as a file".
    pub line: String,
}

/// One version's notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// "0.25.0".
    pub version: String,
    /// "26 December 2026".
    pub date: String,
    /// Its changes, most important first.
    pub items: Vec<Item>,
}

/// Compares dotted version numbers by their numbers ("0.24.10" is after "0.24.9"); words after a space or a dash
/// ("0.25.0 (12)", "0.25.0-beta") are left out.
///
/// ```
/// use std::cmp::Ordering;
/// assert_eq!(plenty_ui::whats_new::compare("0.24.10", "0.24.9"), Ordering::Greater);
/// assert_eq!(plenty_ui::whats_new::compare("0.25.0 (3)", "0.25.0"), Ordering::Equal);
/// ```
pub fn compare(a: &str, b: &str) -> Ordering {
    fn parts(v: &str) -> Vec<u64> {
        let v = v.trim();
        let v = v.split([' ', '-', '+']).next().unwrap_or("");
        v.split('.')
            .map(|p| p.trim_start_matches('v').parse::<u64>().unwrap_or(0))
            .collect()
    }
    let (x, y) = (parts(a), parts(b));
    let n = x.len().max(y.len());
    for i in 0..n {
        let (p, q) = (
            x.get(i).copied().unwrap_or(0),
            y.get(i).copied().unwrap_or(0),
        );
        match p.cmp(&q) {
            Ordering::Equal => continue,
            o => return o,
        }
    }
    Ordering::Equal
}

/// Reads the app's notes: a JSON list of `{ version, date, items: [{ icon, title, line }] }`. Newest first,
/// whatever order the file has; anything unreadable is left out.
pub fn parse(json: &str) -> Vec<Version> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut out: Vec<Version> = v
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|x| !s(x, "version").is_empty())
                .map(|x| Version {
                    version: s(x, "version"),
                    date: s(x, "date"),
                    items: x
                        .get("items")
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter(|i| !s(i, "title").is_empty())
                                .map(|i| Item {
                                    icon: {
                                        let icon = s(i, "icon");
                                        if icon.is_empty() {
                                            "sparkle".into()
                                        } else {
                                            icon
                                        }
                                    },
                                    title: s(i, "title"),
                                    line: s(i, "line"),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| compare(&b.version, &a.version));
    out
}

/// What to do at the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Show {
    /// Nothing to show: a new install, or notes the app doesn't have; keep `save` under [`SEEN_KEY`].
    Nothing {
        /// The version to keep as seen.
        save: String,
    },
    /// This version was already seen.
    Seen,
    /// Show What's new for `current` before the first screen, with `skipped` versions under it; keep `save`
    /// under [`SEEN_KEY`] when Got it is tapped (or the screen is left).
    After {
        /// How many updates came between the last seen and this one.
        skipped: usize,
        /// The version to keep as seen.
        save: String,
    },
}

/// What to do now, from the notes, the version last seen ("" for none: a new install) and this app's version.
pub fn show(notes: &[Version], seen: &str, current: &str) -> Show {
    let seen = seen.trim();
    if seen.is_empty() {
        return Show::Nothing {
            save: current.to_string(),
        };
    }
    if compare(seen, current) != Ordering::Less {
        return Show::Seen;
    }
    if this_version(notes, current).is_none() {
        return Show::Nothing {
            save: current.to_string(),
        };
    }
    Show::After {
        skipped: skipped(notes, seen, current).len(),
        save: current.to_string(),
    }
}

/// This version's notes (or the newest before it, for a build between two).
pub fn this_version<'a>(notes: &'a [Version], current: &str) -> Option<&'a Version> {
    notes
        .iter()
        .find(|v| compare(&v.version, current) != Ordering::Greater)
}

/// The versions after the last seen and before this one, newest first: the updates skipped.
pub fn skipped<'a>(notes: &'a [Version], seen: &str, current: &str) -> Vec<&'a Version> {
    let this = this_version(notes, current).map(|v| v.version.clone());
    notes
        .iter()
        .filter(|v| compare(&v.version, seen) == Ordering::Greater)
        .filter(|v| compare(&v.version, current) != Ordering::Greater)
        .filter(|v| Some(&v.version) != this.as_ref())
        .collect()
}

/// The screen's title: "What's new in Talk" after an update, "What's new" for the full list.
pub fn title(app: &str) -> String {
    if app.trim().is_empty() {
        word("plenty_about_whats_new").to_string()
    } else {
        fill("plenty_core_whats_new_in", &[app.trim()])
    }
}

/// The line under the title: "0.25.0 · 26 December 2026".
pub fn version_line(v: &Version) -> String {
    if v.date.is_empty() {
        v.version.clone()
    } else {
        format!("{} · {}", v.version, v.date)
    }
}

/// A version's heading on the full list: "0.25.0 · 26 December 2026 · this version", "… · skipped" or plain.
pub fn heading(v: &Version, current: &str, seen: &str) -> String {
    let base = version_line(v);
    if compare(&v.version, current) == Ordering::Equal {
        format!("{base} · {}", word("plenty_core_whats_new_this"))
    } else if !seen.is_empty()
        && compare(&v.version, seen) == Ordering::Greater
        && compare(&v.version, current) == Ordering::Less
    {
        format!("{base} · {}", word("plenty_core_whats_new_skipped_mark"))
    } else {
        base
    }
}

/// "You skipped 1 update" or "You skipped 2 updates"; "" when none were.
pub fn skipped_title(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => word("plenty_core_whats_new_skipped_one").to_string(),
        n => fill("plenty_core_whats_new_skipped", &[&n.to_string()]),
    }
}

/// "Read what came in 0.24.9 and 0.24.8" (with commas for more); "" for none.
pub fn skipped_line(versions: &[&Version]) -> String {
    if versions.is_empty() {
        return String::new();
    }
    let names: Vec<String> = versions.iter().map(|v| v.version.clone()).collect();
    fill(
        "plenty_core_whats_new_read",
        &[&crate::days::and_list(&names)],
    )
}

/// One row of the `WhatsNewScreen`: a version's heading (full list only) or a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenRow {
    /// A version's heading, not a change.
    pub heading: bool,
    /// The change's icon ("" for a heading).
    pub icon: String,
    /// The change's title, or the heading's words.
    pub title: String,
    /// The line under a change.
    pub line: String,
}

/// The rows after an update: this version's first [`MOST_AFTER`] changes.
pub fn after_rows(v: &Version) -> Vec<ScreenRow> {
    v.items
        .iter()
        .take(MOST_AFTER)
        .map(|i| ScreenRow {
            heading: false,
            icon: i.icon.clone(),
            title: i.title.clone(),
            line: i.line.clone(),
        })
        .collect()
}

/// The full list: every version newest first, each heading then all its changes (`only` limits it to some
/// versions: the skipped ones, from "You skipped 2 updates").
pub fn every_row(
    notes: &[Version],
    current: &str,
    seen: &str,
    only: Option<&[&Version]>,
) -> Vec<ScreenRow> {
    let mut out = Vec::new();
    for v in notes {
        if only.is_some_and(|o| !o.iter().any(|x| x.version == v.version)) {
            continue;
        }
        if compare(&v.version, current) == Ordering::Greater {
            continue;
        }
        out.push(ScreenRow {
            heading: true,
            icon: String::new(),
            title: heading(v, current, seen),
            line: String::new(),
        });
        out.extend(v.items.iter().map(|i| ScreenRow {
            heading: false,
            icon: i.icon.clone(),
            title: i.title.clone(),
            line: i.line.clone(),
        }));
    }
    out
}

/// About's What's new row's value: "0.25.0 and earlier".
pub fn about_value(current: &str) -> String {
    fill("plenty_core_whats_new_and_earlier", &[current])
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn notes() -> Vec<Version> {
        parse(
            r#"[
            {"version":"0.24.8","date":"20 December 2026","items":[{"icon":"voicemail","title":"Voicemail notices","line":"Listed"}]},
            {"version":"0.25.0","date":"26 December 2026","items":[
                {"icon":"share","title":"Share a contact","line":"Send a card"},
                {"icon":"history","title":"Call details, redone","line":"By day"},
                {"icon":"dialpad","title":"A tidier dial pad","line":"Closer keys"},
                {"icon":"undo","title":"Undo everywhere","line":"Bring back"},
                {"title":"A fifth","line":"Only on the full list"}]},
            {"version":"0.24.9","date":"23 December 2026","items":[{"icon":"message","title":"First line","line":"Newest text"}]},
            {"date":"no version"}
        ]"#,
        )
    }

    #[test]
    fn newest_first_and_numbers_compared() {
        let n = notes();
        let v: Vec<&str> = n.iter().map(|v| v.version.as_str()).collect();
        assert_eq!(v, ["0.25.0", "0.24.9", "0.24.8"]);
        assert_eq!(
            n[0].items[4].icon, "sparkle",
            "an item with no icon gets one"
        );
        assert_eq!(compare("1.0", "0.99.99"), Ordering::Greater);
        assert!(parse("not json").is_empty());
    }

    #[test]
    fn shown_once_after_an_update() {
        let n = notes();
        assert_eq!(
            show(&n, "", "0.25.0"),
            Show::Nothing {
                save: "0.25.0".into()
            },
            "a new install isn't an update"
        );
        assert_eq!(
            show(&n, "0.24.7", "0.25.0"),
            Show::After {
                skipped: 2,
                save: "0.25.0".into()
            }
        );
        assert_eq!(
            show(&n, "0.24.9", "0.25.0"),
            Show::After {
                skipped: 0,
                save: "0.25.0".into()
            }
        );
        assert_eq!(show(&n, "0.25.0", "0.25.0"), Show::Seen);
        assert_eq!(
            show(&n, "0.25.1", "0.25.0"),
            Show::Seen,
            "never for a downgrade"
        );
        assert_eq!(
            show(&[], "0.24.0", "0.25.0"),
            Show::Nothing {
                save: "0.25.0".into()
            }
        );
    }

    #[test]
    fn skipped_updates_said_and_listed() {
        let n = notes();
        let s = skipped(&n, "0.24.7", "0.25.0");
        assert_eq!(s.len(), 2);
        assert_eq!(skipped_title(2), "You skipped 2 updates");
        assert_eq!(skipped_title(1), "You skipped 1 update");
        assert_eq!(skipped_title(0), "");
        assert_eq!(skipped_line(&s), "Read what came in 0.24.9 and 0.24.8");
        assert_eq!(skipped_line(&s[..1]), "Read what came in 0.24.9");
        let rows = every_row(&n, "0.25.0", "0.24.7", None);
        assert!(rows[0].heading && rows[0].title.ends_with("· this version"));
        let marked: Vec<&ScreenRow> = rows.iter().filter(|r| r.heading).collect();
        assert_eq!(marked.len(), 3);
        assert!(marked[1].title.ends_with("· skipped"));
        let only = every_row(&n, "0.25.0", "0.24.7", Some(&s));
        assert_eq!(only.iter().filter(|r| r.heading).count(), 2);
    }

    #[test]
    fn four_changes_after_an_update() {
        let n = notes();
        let v = this_version(&n, "0.25.0").unwrap();
        assert_eq!(after_rows(v).len(), MOST_AFTER);
        assert_eq!(version_line(v), "0.25.0 · 26 December 2026");
        assert_eq!(title("Talk"), "What's new in Talk");
        assert_eq!(title(""), "What's new");
        assert_eq!(about_value("0.25.0"), "0.25.0 and earlier");
    }
}
