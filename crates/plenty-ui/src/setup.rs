//! First open's setup steps (Standard §6.1 "Choices that can't wait", layout sheet page 7; Plenty Budget handover
//! §5.1 and §12 item 1): after the one screen, an app's own choices as full screens with "Step 1 of 2": a set of
//! choice cards with one chosen (`StepScreen` with `RadioCard`s), or a tick list with "Write your own"
//! (`StepScreen` with `TickList` and `WriteYourOwn`). These are the rules: the step's words, which is chosen, what's
//! ticked, a name written in only once, at least one ticked. The Slint pieces only draw them.
//!
//! ```
//! use plenty_ui::setup::{step_label, TickList};
//! assert_eq!(step_label(1, 2), "Step 1 of 2");
//! let mut l = TickList::new(vec![("a_bills", "Bills", "", true), ("a_more", "Investments", "Saving account", false)]);
//! l.add("a_x1", "Lexi", "Your own").unwrap();
//! assert_eq!(l.add("a_x2", " lexi ", "Your own").unwrap_err(), "You've already got one called Lexi.");
//! assert_eq!(l.ticked().len(), 2);
//! ```

use crate::words::{fill, word};

/// "Step 1 of 2".
pub fn step_label(step: usize, of: usize) -> String {
    fill("plenty_core_step", &[&step.to_string(), &of.to_string()])
}

/// One row of a tick list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tick {
    /// The app's id for it.
    pub id: String,
    /// Its name.
    pub title: String,
    /// The line under it ("" for none).
    pub line: String,
    /// Ticked.
    pub ticked: bool,
    /// Written in by the person (an ✕ removes it).
    pub own: bool,
}

/// A tick list with "Write your own".
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TickList {
    /// The rows, in order.
    pub rows: Vec<Tick>,
}

impl TickList {
    /// The app's own rows: id, name, line, ticked to start.
    pub fn new(rows: Vec<(&str, &str, &str, bool)>) -> TickList {
        TickList {
            rows: rows
                .into_iter()
                .map(|(id, title, line, ticked)| Tick {
                    id: id.into(),
                    title: title.into(),
                    line: line.into(),
                    ticked,
                    own: false,
                })
                .collect(),
        }
    }

    /// Ticks or unticks row `i`.
    pub fn toggle(&mut self, i: usize) {
        if let Some(r) = self.rows.get_mut(i) {
            r.ticked = !r.ticked;
        }
    }

    /// Write your own: `name` added at the end, ticked, under `id` (the app's new id); or why not ("Type a name
    /// first.", "You've already got one called Lexi.": any letter case).
    pub fn add(&mut self, id: &str, name: &str, line: &str) -> Result<(), String> {
        let n = name.trim();
        if n.is_empty() {
            return Err(word("plenty_core_type_first").to_string());
        }
        // named as it's already written ("Lexi", not the "lexi" just typed: handover C1)
        if let Some(there) = self
            .rows
            .iter()
            .find(|r| r.title.to_lowercase() == n.to_lowercase())
        {
            return Err(fill("plenty_core_already_there", &[&there.title]));
        }
        self.rows.push(Tick {
            id: id.into(),
            title: n.chars().take(100).collect(),
            line: line.into(),
            ticked: true,
            own: true,
        });
        Ok(())
    }

    /// Removes row `i` when it was written in (the app's own rows stay).
    pub fn remove(&mut self, i: usize) {
        if self.rows.get(i).is_some_and(|r| r.own) {
            self.rows.remove(i);
        }
    }

    /// The ticked rows, in order.
    pub fn ticked(&self) -> Vec<&Tick> {
        self.rows.iter().filter(|r| r.ticked).collect()
    }

    /// Done: the ticked rows, or the app's words for "Tick at least one…" when none is.
    pub fn done(&self, none_ticked: &str) -> Result<Vec<&Tick>, String> {
        let t = self.ticked();
        if t.is_empty() {
            Err(if none_ticked.is_empty() {
                word("plenty_core_tick_one").to_string()
            } else {
                none_ticked.to_string()
            })
        } else {
            Ok(t)
        }
    }

    /// What a screen reader hears for row `i`'s ✕: "Remove Lexi".
    pub fn remove_spoken(&self, i: usize) -> String {
        fill(
            "plenty_core_remove_named",
            &[self.rows.get(i).map(|r| r.title.as_str()).unwrap_or("")],
        )
    }
}

/// What a screen reader hears for swatch `i` of `n` ("Colour 4 of 8, chosen").
pub fn swatch_spoken(i: usize, n: usize, chosen: bool) -> String {
    let s = fill(
        "plenty_core_colour_of",
        &[&(i + 1).to_string(), &n.to_string()],
    );
    if chosen {
        format!("{s}, {}", word("plenty_core_chosen"))
    } else {
        s
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_list_with_write_your_own() {
        let mut l = TickList::new(vec![
            ("a_bills", "Bills", "", true),
            (
                "a_spending",
                "Spending",
                "Counts towards Left to spend",
                true,
            ),
        ]);
        assert_eq!(l.add("x", "  ", "").unwrap_err(), "Type a name first.");
        l.add("a_1", "Lexi", "Your own").unwrap();
        assert!(l.rows[2].ticked && l.rows[2].own);
        assert_eq!(l.remove_spoken(2), "Remove Lexi");
        l.remove(0);
        assert_eq!(l.rows.len(), 3, "the app's own rows stay");
        l.remove(2);
        assert_eq!(l.rows.len(), 2);
        l.toggle(0);
        l.toggle(1);
        assert_eq!(l.done("").unwrap_err(), "Tick at least one.");
        assert_eq!(
            l.done("Tick at least one account.").unwrap_err(),
            "Tick at least one account."
        );
        l.toggle(1);
        assert_eq!(l.done("").unwrap().len(), 1);
    }

    #[test]
    fn words() {
        assert_eq!(step_label(2, 2), "Step 2 of 2");
        assert_eq!(swatch_spoken(3, 8, true), "Colour 4 of 8, chosen");
        assert_eq!(swatch_spoken(0, 8, false), "Colour 1 of 8");
    }
}
