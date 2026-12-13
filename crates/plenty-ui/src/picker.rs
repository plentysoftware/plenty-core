//! The mode picker ("Switch to", Calculator handover §5.3): any app that switches what's on screen from its title
//! opens this full-screen picker. A search bar ("Search tools"), up to three recent ones (not the one on screen), then
//! the modes in groups, two to a row; the one on screen is outlined with a tick. These are its rules; the Slint
//! piece `ModePicker` draws them.
//!
//! ```
//! use plenty_ui::picker::{Mode, Group, view};
//! let groups = vec![Group { label: "Money".into(), modes: vec![
//!     Mode::new("gst", "GST", &["tax"]), Mode::new("pay", "Pay", &["wage", "salary"]),
//! ]}];
//! // "wage" finds Pay by its plain words: the group's label, then a row holding Pay
//! assert_eq!(view(&groups, &["pay".into()], "gst", "wage").lines.len(), 2);
//! // not searching: Pay was used lately, so it's in Recent
//! assert_eq!(view(&groups, &["pay".into()], "gst", "").recent, vec![("pay".to_string(), "Pay".to_string())]);
//! ```

/// One mode (a tool, a calculator).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mode {
    /// Its id (`basic`, `gst`).
    pub id: String,
    /// Its name as shown.
    pub name: String,
    /// Plain words a search also finds it by ("tax", "fuel", "shift").
    pub words: Vec<String>,
}

impl Mode {
    /// A mode with its search words.
    pub fn new(id: &str, name: &str, words: &[&str]) -> Mode {
        Mode {
            id: id.into(),
            name: name.into(),
            words: words.iter().map(|w| w.to_string()).collect(),
        }
    }

    fn matches(&self, q: &str) -> bool {
        let q = q.trim().to_lowercase();
        q.is_empty()
            || self.name.to_lowercase().contains(&q)
            || self.words.iter().any(|w| w.to_lowercase().contains(&q))
    }
}

/// A group of modes under a small label ("Money").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Its label.
    pub label: String,
    /// Its modes, in order.
    pub modes: Vec<Mode>,
}

/// One line of the picker: a group's label, or a row of one or two modes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A group's label.
    Label(String),
    /// Up to two modes side by side: (id, name, on screen now).
    Row(Vec<(String, String, bool)>),
}

/// What the picker shows for a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// Recent modes (id, name), up to three, not the one on screen. Hidden while searching.
    pub recent: Vec<(String, String)>,
    /// The groups that match, as lines.
    pub lines: Vec<Line>,
    /// Nothing matches the search.
    pub nothing: bool,
}

/// The picker for `query`, with `recent` mode ids (most recent first) and the mode on screen.
pub fn view(groups: &[Group], recent: &[String], current: &str, query: &str) -> View {
    let all: Vec<&Mode> = groups.iter().flat_map(|g| g.modes.iter()).collect();
    let searching = !query.trim().is_empty();
    let recent = if searching {
        Vec::new()
    } else {
        recent
            .iter()
            .filter(|id| id.as_str() != current)
            .filter_map(|id| all.iter().find(|m| &m.id == id))
            .take(3)
            .map(|m| (m.id.clone(), m.name.clone()))
            .collect()
    };
    let mut lines = Vec::new();
    for g in groups {
        let found: Vec<&Mode> = g.modes.iter().filter(|m| m.matches(query)).collect();
        if found.is_empty() {
            continue;
        }
        lines.push(Line::Label(g.label.clone()));
        for pair in found.chunks(2) {
            lines.push(Line::Row(
                pair.iter()
                    .map(|m| (m.id.clone(), m.name.clone(), m.id == current))
                    .collect(),
            ));
        }
    }
    let nothing = lines.is_empty();
    View {
        recent,
        lines,
        nothing,
    }
}

/// Notes `id` as just used: first in `recent`, which keeps at most `keep` (no repeats).
pub fn used(recent: &mut Vec<String>, id: &str, keep: usize) {
    recent.retain(|r| r != id);
    recent.insert(0, id.to_string());
    recent.truncate(keep);
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    fn groups() -> Vec<Group> {
        vec![
            Group {
                label: "Calculator".into(),
                modes: vec![
                    Mode::new("basic", "Basic", &[]),
                    Mode::new("scientific", "Scientific", &["sin", "log"]),
                ],
            },
            Group {
                label: "Money".into(),
                modes: vec![
                    Mode::new("gst", "GST", &["tax"]),
                    Mode::new("percent", "Percent and discount", &["sale"]),
                    Mode::new("split", "Tip and split", &["bill"]),
                ],
            },
        ]
    }

    #[test]
    fn rows_of_two_the_current_one_marked() {
        let v = view(&groups(), &[], "gst", "");
        assert_eq!(v.lines.len(), 5);
        assert_eq!(
            v.lines[3],
            Line::Row(vec![
                ("gst".into(), "GST".into(), true),
                ("percent".into(), "Percent and discount".into(), false)
            ])
        );
        assert_eq!(
            v.lines[4],
            Line::Row(vec![("split".into(), "Tip and split".into(), false)])
        );
    }

    #[test]
    fn search_by_name_or_plain_words_and_recent() {
        let v = view(
            &groups(),
            &[
                "gst".into(),
                "basic".into(),
                "split".into(),
                "percent".into(),
            ],
            "basic",
            "TAX",
        );
        assert_eq!(
            v.lines,
            vec![
                Line::Label("Money".into()),
                Line::Row(vec![("gst".into(), "GST".into(), false)])
            ]
        );
        assert!(v.recent.is_empty(), "no recent while searching");
        let v = view(
            &groups(),
            &[
                "gst".into(),
                "basic".into(),
                "split".into(),
                "percent".into(),
            ],
            "basic",
            "",
        );
        assert_eq!(
            v.recent.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
            vec!["gst", "split", "percent"]
        );
        assert!(view(&groups(), &[], "basic", "zebra").nothing);
        let mut r = vec!["a".to_string(), "b".into(), "c".into()];
        used(&mut r, "c", 3);
        used(&mut r, "d", 3);
        assert_eq!(r, vec!["d", "c", "a"]);
    }
}
