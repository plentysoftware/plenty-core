//! Undo everywhere, one thing brought back, and a thing's change history, as the person sees them (Plenty Core
//! 0.35.0, C2; design pages 18, 24 and 90; [`plenty_store::history`]): the words for each line and button, and Keep
//! changes for… with its choices (24 hours to 30 days, 7 days the default and saying so).
//!
//! ```
//! assert_eq!(plenty_ui::history::changed_line(&["mobile number"]), "Changed: mobile number");
//! assert_eq!(plenty_ui::history::version_line("9:12 am", false), "9:12 am · on this phone");
//! assert_eq!(plenty_ui::history::back_line("Cal Ford", "contacts"), "Cal Ford is back in your contacts");
//! let choices = plenty_ui::history::keep_choices();
//! assert_eq!(choices[2], ("7 days".to_string(), 168, true));
//! ```

use plenty_model::limits::{HISTORY_CHOICES_HOURS, HISTORY_DEFAULT_HOURS};

use crate::words::{fill, word};

/// The choices for Keep changes for…: (words, hours, whether it's the default).
pub fn keep_choices() -> Vec<(String, i64, bool)> {
    HISTORY_CHOICES_HOURS
        .iter()
        .map(|&h| (keep_words(h), h, h == HISTORY_DEFAULT_HOURS))
        .collect()
}

/// How long changes are kept, in words ("24 hours", "7 days").
pub fn keep_words(hours: i64) -> String {
    if hours < 48 {
        fill("plenty_core_history_hours", &[&hours.to_string()])
    } else {
        fill("plenty_core_history_days", &[&(hours / 24).to_string()])
    }
}

/// Keep changes for…'s row line ("Kept for 7 days, then gone for good.").
pub fn kept_for(hours: i64) -> String {
    fill("plenty_core_history_kept_for", &[&keep_words(hours)])
}

/// A change's line in the bin or a history: what changed, with the app's words for its fields ("Changed: mobile
/// number"); "Changed" alone when the fields have no words.
pub fn changed_line(fields: &[&str]) -> String {
    let fields: Vec<&str> = fields
        .iter()
        .copied()
        .filter(|f| !f.trim().is_empty())
        .collect();
    if fields.is_empty() {
        word("plenty_core_history_changed").to_string()
    } else {
        fill("plenty_core_history_changed_what", &[&fields.join(", ")])
    }
}

/// When and where a version came from ("9:12 am · on this phone", "6:02 pm · synced"): `synced` is the version's
/// `plenty_store::history::Origin::Synced`.
pub fn version_line(when: &str, synced: bool) -> String {
    let place = word(if synced {
        "plenty_core_history_synced"
    } else {
        "plenty_core_history_here"
    });
    if when.is_empty() {
        place.to_string()
    } else {
        format!("{when} · {place}")
    }
}

/// What's said after Bring back ("Cal Ford is back in your contacts"), with Undo beside it.
pub fn back_line(name: &str, place: &str) -> String {
    fill("plenty_core_history_back", &[name, place])
}

/// What's said after a bulk change, with Undo beside it ("2,500 moved to the bin").
pub fn moved_to_bin(n: usize) -> String {
    fill("plenty_core_history_moved", &[&crate::bulk::grouped(n)])
}

/// What's said after a whole bulk change was undone ("2,500 put back").
pub fn undone(n: usize) -> String {
    fill("plenty_core_history_undone", &[&crate::bulk::grouped(n)])
}

/// The button words: Undo, Bring back, Restore this version.
pub fn buttons() -> (&'static str, &'static str, &'static str) {
    (
        word("undo"),
        word("plenty_core_history_bring_back"),
        word("plenty_core_history_restore"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_choices_run_from_a_day_to_a_month_with_the_week_marked() {
        let words: Vec<String> = keep_choices().into_iter().map(|c| c.0).collect();
        assert_eq!(
            words,
            vec!["24 hours", "3 days", "7 days", "14 days", "30 days"]
        );
        assert_eq!(keep_choices().iter().filter(|c| c.2).count(), 1);
        assert_eq!(kept_for(168), "Kept for 7 days, then gone for good.");
    }

    #[test]
    fn the_lines() {
        assert_eq!(changed_line(&[]), "Changed");
        assert_eq!(
            changed_line(&["mobile number", "note"]),
            "Changed: mobile number, note"
        );
        assert_eq!(version_line("", true), "synced");
        assert_eq!(moved_to_bin(2500), "2,500 moved to the bin");
        assert_eq!(undone(3), "3 put back");
        assert_eq!(buttons(), ("Undo", "Bring back", "Restore this version"));
    }
}
