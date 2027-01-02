//! Settings › Set-up, rerun (Plenty Core 0.35.4, K24; Plenty Connect's A14, the redesign's page 41): "Walk through
//! every option again. Changes nothing". Every set-up step again, in order, with today's values: what the person
//! has, and what's new since they set up (each choice that came in a later version is marked New). It's a look, not
//! a new start: stepping through it changes and wipes nothing; only a choice the person opens and changes is
//! changed, by the app's own page for it. The rules are here; `SetupRerunScreen` (`pieces/foundations.slint`)
//! draws them.
//!
//! Leaving (Plenty Core 0.35.5): Android's Back and the top bar's back arrow leave the rerun from any step, back to
//! Settings, since it changes nothing; only the foot's Back button walks back a step ([`Rerun::back_step`]).
//!
//! ```
//! use plenty_ui::setup_steps::{Choice, Rerun, Step};
//! let away = Step::new("Away from home", vec![
//!     Choice::new("away", "Away address", "Tailscale · working", ""),
//!     Choice::new("outside", "Test from outside", "Last passed today", ""),
//!     Choice::new("instant", "Instant sync", "On · changes arrive in seconds", "0.36.0"),
//! ]);
//! let mut r = Rerun::new(vec![Step::new("Region", vec![]), away], "0.35.2");
//! assert!(r.next_step());
//! assert_eq!(r.step_words(), "Step 2 of 2 · Away from home");
//! assert_eq!(r.have().len(), 2);
//! assert_eq!(r.new_since()[0].title, "Instant sync");
//! assert_eq!(r.next_label(), "Done");
//! assert!(!r.next_step(), "the last step's Next leaves");
//! ```

use crate::words::{fill, word};

/// The id of the Settings row that opens the rerun ([`row_words`] has its words).
pub const ROW_ID: &str = "plenty_setup_rerun";

/// One set-up choice as it is today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The app's id for it (what opening it opens).
    pub id: String,
    /// Its name: "Away address".
    pub title: String,
    /// Today's value: "Tailscale · working".
    pub value: String,
    /// The app version it came in ("0.36.0"); "" for a choice the set-up always had.
    pub since: String,
}

impl Choice {
    /// A choice: its id, name, today's value and the version it came in ("" for always).
    pub fn new(id: &str, title: &str, value: &str, since: &str) -> Choice {
        Choice {
            id: id.into(),
            title: title.into(),
            value: value.into(),
            since: since.into(),
        }
    }
}

/// One set-up step and its choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Its name: "Away from home".
    pub name: String,
    /// Its choices, in order.
    pub choices: Vec<Choice>,
}

impl Step {
    /// A step with its name and choices.
    pub fn new(name: &str, choices: Vec<Choice>) -> Step {
        Step {
            name: name.into(),
            choices,
        }
    }
}

/// Walking the set-up again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rerun {
    /// Every step, in the set-up's order.
    pub steps: Vec<Step>,
    /// The step showing, from 0.
    pub at: usize,
    /// The version the household or phone was set up with ("0.35.2"; "" when not known: nothing is marked New).
    pub set_up_with: String,
}

/// Whether version `a` ("0.36.0") came after `b` ("0.35.2"), part by part as numbers; a part that isn't a number
/// counts as 0, and "" is never after anything.
pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            .split(['.', '-', '+'])
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    if a.trim().is_empty() {
        return false;
    }
    let (x, y) = (parts(a), parts(b));
    let n = x.len().max(y.len());
    for i in 0..n {
        let (p, q) = (
            x.get(i).copied().unwrap_or(0),
            y.get(i).copied().unwrap_or(0),
        );
        if p != q {
            return p > q;
        }
    }
    false
}

impl Rerun {
    /// The rerun over `steps`, at the first, for a set-up made with `set_up_with`.
    pub fn new(steps: Vec<Step>, set_up_with: &str) -> Rerun {
        Rerun {
            steps,
            at: 0,
            set_up_with: set_up_with.into(),
        }
    }

    fn step(&self) -> Option<&Step> {
        self.steps.get(self.at)
    }

    fn is_new(&self, c: &Choice) -> bool {
        !self.set_up_with.trim().is_empty() && newer(&c.since, &self.set_up_with)
    }

    /// "Step 4 of 8 · Away from home".
    pub fn step_words(&self) -> String {
        let of = fill(
            "plenty_core_step",
            &[
                &(self.at + 1).to_string(),
                &self.steps.len().max(1).to_string(),
            ],
        );
        match self.step().map(|s| s.name.as_str()) {
            Some(n) if !n.is_empty() => fill("plenty_core_setup_step_line", &[&of, n]),
            _ => of,
        }
    }

    /// The step's words for a screen reader: "Step 4 of 8: Away from home".
    pub fn spoken(&self) -> String {
        let of = fill(
            "plenty_core_step",
            &[
                &(self.at + 1).to_string(),
                &self.steps.len().max(1).to_string(),
            ],
        );
        match self.step().map(|s| s.name.as_str()) {
            Some(n) if !n.is_empty() => fill("plenty_core_step_named", &[&of, n]),
            _ => of,
        }
    }

    /// This step's choices the set-up already had (What you have).
    pub fn have(&self) -> Vec<&Choice> {
        self.step()
            .map(|s| s.choices.iter().filter(|c| !self.is_new(c)).collect())
            .unwrap_or_default()
    }

    /// This step's choices newer than the set-up (New since you set up).
    pub fn new_since(&self) -> Vec<&Choice> {
        self.step()
            .map(|s| s.choices.iter().filter(|c| self.is_new(c)).collect())
            .unwrap_or_default()
    }

    /// Every choice newer than the set-up, across the steps (for a "2 new options" line on the Set-up row).
    pub fn all_new(&self) -> usize {
        self.steps
            .iter()
            .flat_map(|s| &s.choices)
            .filter(|c| self.is_new(c))
            .count()
    }

    /// Next: true when there's another step (now showing), false on the last (Done: the rerun ends).
    pub fn next_step(&mut self) -> bool {
        if self.at + 1 < self.steps.len() {
            self.at += 1;
            true
        } else {
            false
        }
    }

    /// Back: true when there's a step before (now showing), false on the first (the rerun ends, back to Settings).
    pub fn back_step(&mut self) -> bool {
        if self.at > 0 {
            self.at -= 1;
            true
        } else {
            false
        }
    }

    /// "Next", or "Done" on the last step.
    pub fn next_label(&self) -> String {
        if self.at + 1 < self.steps.len() {
            word("plenty_core_next").to_string()
        } else {
            word("plenty_core_done").to_string()
        }
    }
}

/// The Settings row's words: "Set-up" and "Walk through every option again. Changes nothing".
pub fn row_words() -> (String, String) {
    (
        word("plenty_core_setup_row").to_string(),
        word("plenty_core_setup_row_line").to_string(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    fn steps() -> Vec<Step> {
        vec![
            Step::new(
                "Region",
                vec![Choice::new("region", "Region", "Queensland", "")],
            ),
            Step::new(
                "Away from home",
                vec![
                    Choice::new("away", "Away address", "Tailscale · working", ""),
                    Choice::new("instant", "Instant sync", "On", "0.36.0"),
                ],
            ),
            Step::new(
                "Backups",
                vec![Choice::new("offsite", "Off-site copy", "Off", "0.35.3")],
            ),
        ]
    }

    #[test]
    fn versions_compare_part_by_part() {
        assert!(newer("0.36.0", "0.35.2"));
        assert!(newer("0.35.10", "0.35.9"));
        assert!(newer("1.0", "0.99.99"));
        assert!(!newer("0.35.2", "0.35.2"));
        assert!(!newer("0.35.0", "0.35.2"));
        assert!(!newer("", "0.35.2"), "a choice the set-up always had");
        assert!(newer("v0.36.1", "0.36.0"));
    }

    #[test]
    fn it_walks_every_step_and_changes_nothing() {
        let before = steps();
        let mut r = Rerun::new(before.clone(), "0.35.2");
        assert_eq!(r.step_words(), "Step 1 of 3 · Region");
        assert_eq!(r.spoken(), "Step 1 of 3: Region");
        assert_eq!(r.next_label(), "Next");
        assert!(!r.back_step(), "Back on the first step leaves");
        assert!(r.next_step() && r.next_step());
        assert_eq!(r.step_words(), "Step 3 of 3 · Backups");
        assert_eq!(r.next_label(), "Done");
        assert!(!r.next_step());
        assert!(r.back_step());
        assert_eq!(r.at, 1);
        // walking it is a look: the steps and their values are as they were
        assert_eq!(r.steps, before);
    }

    #[test]
    fn what_came_after_the_set_up_is_marked_new() {
        let mut r = Rerun::new(steps(), "0.35.2");
        r.next_step();
        let have: Vec<&str> = r.have().iter().map(|c| c.id.as_str()).collect();
        let new: Vec<&str> = r.new_since().iter().map(|c| c.id.as_str()).collect();
        assert_eq!((have, new), (vec!["away"], vec!["instant"]));
        assert_eq!(r.all_new(), 2);
        // set up with 0.36.0: both came before it, so nothing is new
        assert_eq!(Rerun::new(steps(), "0.36.0").all_new(), 0);
        // not known: nothing is marked
        assert_eq!(Rerun::new(steps(), "").all_new(), 0);
    }

    #[test]
    fn no_steps_is_one_empty_step() {
        let mut r = Rerun::new(Vec::new(), "0.35.2");
        assert_eq!(r.step_words(), "Step 1 of 1");
        assert!(r.have().is_empty() && r.new_since().is_empty());
        assert!(!r.next_step() && !r.back_step());
        assert_eq!(
            row_words(),
            (
                "Set-up".to_string(),
                "Walk through every option again. Changes nothing".to_string()
            )
        );
    }
}
