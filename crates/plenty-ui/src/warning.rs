//! The warning card (`WarningCard`; the Standard 3.1.0 §6.8, Clock handover §6.3): when something stops an app's main
//! job working, one card, worst first: a title, one line for the worst problem, "1 more thing to fix" when there are
//! others, and one Fix it. The words say what's wrong, never the colour alone.
//!
//! ```
//! use plenty_ui::warning::more_line;
//! assert_eq!(more_line(0), "");
//! assert_eq!(more_line(1), "1 more thing to fix");
//! assert_eq!(more_line(3), "3 more things to fix");
//! ```

use crate::words::{fill, word};

/// The line under the worst problem, for the others still to fix ("" when there are none).
pub fn more_line(others: usize) -> String {
    match others {
        0 => String::new(),
        1 => word("plenty_core_more_to_fix_one").to_string(),
        n => fill("plenty_core_more_to_fix", &[&n.to_string()]),
    }
}

/// The card's one action: "Fix it".
pub fn fix_it() -> &'static str {
    word("plenty_core_fix_it")
}
