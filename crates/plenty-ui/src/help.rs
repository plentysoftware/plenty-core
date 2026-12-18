//! The app's own Help page (Plenty Core 0.33.0): Settings › Help opened the GitHub README, in the GitHub app on
//! Declan's phone, and not this app's help (the phone click-through, 18 Dec 2026). Now it opens `HelpScreen` in the
//! app: this app's questions, then the family's shared ones (Standard §8.13: "this app's questions, then the
//! family's shared ones"), then More help on the web (the app's page on plentysoftware.org, never GitHub) and Send
//! feedback.
//!
//! ```
//! use plenty_ui::help::{items, web_page};
//! let app = plenty_ui::settings::App { help_page: Some("https://github.com/plentysoftware/plenty-to-do#help".into()), ..plenty_ui::actions::test_app() };
//! assert_eq!(web_page(&app), "https://plentysoftware.org/apps/to-do/#help");
//! let all = items(&[("How do I add a list?".into(), "Tap +.".into())]);
//! assert_eq!(all[0].0, "How do I add a list?");
//! assert!(all.len() > 3, "then the family's shared questions");
//! ```

use crate::settings::App;
use crate::words::word;

/// The page Settings' Help row opens when the app gives `help_page: Some(help::PAGE)`.
pub const PAGE: &str = "help_page";

/// The family's shared questions (the same as every app's page on plentysoftware.org), after the app's own.
const SHARED: [(&str, &str); 4] = [
    ("plenty_core_help_q_free", "plenty_core_help_a_free"),
    ("plenty_core_help_q_server", "plenty_core_help_a_server"),
    ("plenty_core_help_q_backup", "plenty_core_help_a_backup"),
    ("plenty_core_help_q_updates", "plenty_core_help_a_updates"),
];

/// This app's questions and answers, then the family's shared ones.
pub fn items(own: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = own.to_vec();
    out.extend(
        SHARED
            .iter()
            .map(|(q, a)| (word(q).to_string(), word(a).to_string())),
    );
    out
}

/// The app's name on plentysoftware.org, from its repo (`plenty-to-do` → `to-do`): its help page is
/// `https://plentysoftware.org/apps/<name>/#help`. Little Joey, Refuel and Price Tracker have their own pages.
pub fn web_page(app: &App) -> String {
    let repo = crate::actions::repo(app).unwrap_or_default();
    let name = repo
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_start_matches("plenty-")
        .to_string();
    match name.as_str() {
        "" => format!("{}/apps/#help", crate::actions::WEBSITE),
        "little-joey" | "refuel" => format!("{}/{name}/#help", crate::actions::WEBSITE),
        n => format!("{}/apps/{n}/#help", crate::actions::WEBSITE),
    }
}

/// The More help on the web row's words.
pub fn web_label() -> String {
    word("plenty_core_help_web").to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_web_page_is_the_apps_own_never_github() {
        let with = |h: &str| App {
            help_page: Some(h.into()),
            ..crate::actions::test_app()
        };
        assert_eq!(
            web_page(&with(
                "https://github.com/plentysoftware/plenty-voice-recorder#help"
            )),
            "https://plentysoftware.org/apps/voice-recorder/#help"
        );
        assert_eq!(
            web_page(&with("https://github.com/plentysoftware/little-joey#help")),
            "https://plentysoftware.org/little-joey/#help"
        );
        assert_eq!(
            web_page(&crate::actions::test_app()),
            "https://plentysoftware.org/apps/#help"
        );
        for (q, a) in items(&[]) {
            assert!(
                !q.starts_with("plenty_") && !a.starts_with("plenty_"),
                "{q}"
            );
        }
        assert!(!web_label().starts_with("plenty_"));
    }
}
