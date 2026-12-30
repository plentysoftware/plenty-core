//! The safety page (Plenty Core 0.35.2; outside review HEALTH-01, the Standard 5.0.1 §10): one plain page, in
//! Settings › About and linked from first open, for every app that gives health, medical, child-care or safety
//! information (Health, Little Joey, Plants, Find's crash detection). It carries the app's warnings, the family
//! statement and the sources of any facts the app shows, each with its date. The app gives every word but the
//! family statement and the five health warnings, which are the Standard's own ([`health_warnings`]).
//!
//! The Slint `SafetyPage` draws it; [`Safety::spoken`] is the whole page in words for a screen reader's summary.
//!
//! ```
//! use plenty_ui::safety::{family_statement, health_warnings, Safety, Source};
//! let page = Safety {
//!     app: "Little Joey".into(),
//!     intro: "Little Joey helps you keep track. It doesn't give advice.".into(),
//!     warnings: health_warnings(),
//!     sources: vec![Source { name: "WHO child growth standards".into(), dated: "2006".into(), about: "The growth chart's lines".into() }],
//! };
//! assert_eq!(page.warnings.len(), 5);
//! assert!(family_statement().starts_with("Plenty's apps are free and open source."));
//! assert_eq!(page.sources[0].line(), "2006 · The growth chart's lines");
//! ```

use crate::settings::Row;
use crate::words::{fill, word};

/// The page's id (Settings › About › Safety).
pub const PAGE: &str = "plenty_safety";

/// Where some facts the app shows come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// Its name ("WHO child growth standards").
    pub name: String,
    /// When it's from ("2006", "Updated March 2026").
    pub dated: String,
    /// What the app uses it for ("The growth chart's lines").
    pub about: String,
}

impl Source {
    /// The line under its name: the date and what it's used for.
    pub fn line(&self) -> String {
        match (self.dated.is_empty(), self.about.is_empty()) {
            (false, false) => format!("{} · {}", self.dated, self.about),
            (false, true) => self.dated.clone(),
            (true, _) => self.about.clone(),
        }
    }
}

/// One app's safety page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Safety {
    /// The app's short name.
    pub app: String,
    /// The app's own words at the top: what it's for and what it isn't.
    pub intro: String,
    /// The warnings, one each (the five health ones for a health or child-care app, plus any of the app's own).
    pub warnings: Vec<String>,
    /// Where its facts come from.
    pub sources: Vec<Source>,
}

impl Safety {
    /// The page's title.
    pub fn title(&self) -> String {
        word("plenty_core_safety").to_string()
    }

    /// The whole page in words, for a screen reader's summary of the page.
    pub fn spoken(&self) -> String {
        let mut parts = vec![self.intro.clone()];
        parts.extend(self.warnings.iter().cloned());
        parts.push(family_statement());
        for s in &self.sources {
            parts.push(format!("{}: {}", s.name, s.line()));
        }
        parts
            .into_iter()
            .filter(|p| !p.is_empty())
            .map(|p| if p.ends_with('.') { p } else { format!("{p}.") })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The five warnings every health, medical or child-care app carries (the Standard 5.0.1 §10).
pub fn health_warnings() -> Vec<String> {
    [
        "plenty_core_safety_not_a_doctor",
        "plenty_core_safety_own_tracking",
        "plenty_core_safety_research",
        "plenty_core_safety_ask_a_professional",
        "plenty_core_safety_you_and_your_doctor",
    ]
    .iter()
    .map(|k| word(k).to_string())
    .collect()
}

/// The family statement, on every safety page and in each app's About and README.
pub fn family_statement() -> String {
    word("plenty_core_family_statement").to_string()
}

/// About's row that opens the page.
pub fn row(app: &str) -> Row {
    Row::Page {
        title: word("plenty_core_safety").to_string(),
        icon: "shield",
        page: PAGE.into(),
        summary: Some(fill("plenty_core_safety_row", &[app])),
    }
}

/// The section headings on the page: the warnings, the sources and the family statement.
pub fn headings() -> (String, String, String) {
    (
        word("plenty_core_safety_please_read").to_string(),
        word("plenty_core_safety_sources").to_string(),
        word("plenty_core_safety_statement").to_string(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_standards_words() {
        assert_eq!(
            health_warnings(),
            [
                "This app is not a doctor, nurse or medical professional.",
                "It's for your own tracking.",
                "Do your own research.",
                "Contact a healthcare professional with any questions or concerns.",
                "The best people to know you are you and your doctor.",
            ]
        );
        assert_eq!(
            family_statement(),
            "Plenty's apps are free and open source. They're built to help you, not to do things for you, and there are risks. Do your own research."
        );
        assert_eq!(
            headings(),
            (
                "Please read".to_string(),
                "Where the facts come from".to_string(),
                "From Plenty Software".to_string()
            )
        );
    }

    #[test]
    fn the_page_in_words() {
        let s = Safety {
            app: "Plants".into(),
            intro: "Plants keeps your plants' care in one place".into(),
            warnings: vec!["Check with a vet before trusting a plant near pets".into()],
            sources: vec![
                Source {
                    name: "A made-up toxicity list".into(),
                    dated: "Updated March 2026".into(),
                    about: "Listed as toxic, listed as safe, or not listed".into(),
                },
                Source {
                    name: "Another list".into(),
                    dated: String::new(),
                    about: "Plant names".into(),
                },
            ],
        };
        assert_eq!(s.title(), "Safety");
        assert_eq!(s.sources[1].line(), "Plant names");
        let spoken = s.spoken();
        assert!(spoken.starts_with("Plants keeps your plants' care in one place. Check with a vet"));
        assert!(
            spoken.contains("Do your own research. A made-up toxicity list: Updated March 2026")
        );
        match row("Plants") {
            Row::Page { page, summary, .. } => {
                assert_eq!(page, PAGE);
                assert_eq!(
                    summary.unwrap(),
                    "What Plants is for, its warnings and where its facts come from"
                );
            }
            r => panic!("a page row, not {r:?}"),
        }
    }
}
