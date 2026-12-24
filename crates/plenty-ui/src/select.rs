//! Choosing several things in a list (Plenty Core 0.34.6; Declan, 24 Dec 2026, for Talk's Messages, Calls and
//! Contacts, and every app's lists): hold a row to start, tap more to add or take them off, Select all and Select
//! none on the bar, and the list's own actions (Delete, Archive) for all of them at once. Back ends it.
//!
//! A [`Selection`] keeps all, none, all but some ids, or only some ids, like [`crate::choose::Choice`], so Select
//! all on twenty thousand calls costs nothing; [`Selection::chosen`] tells the app's action which. The bar is
//! `SelectBar` (`count`, and with `can-select-all` its Select all and Select none, `select-all()` and
//! `select-none()`), shown in place of the list's `TopBar` while [`Selection::active`]; each row shows its tick from
//! [`Selection::has`]. The app counts the open selection in its Back depth and calls [`Selection::end`] on Back.
//!
//! ```
//! use plenty_ui::select::{Chosen, Selection};
//! let mut s = Selection::default();
//! s.start("t1");
//! s.toggle("t2");
//! assert_eq!(s.count(500), 2);
//! s.all();
//! s.toggle("t2");
//! assert_eq!(s.count(500), 499);
//! assert!(matches!(s.chosen(), Chosen::AllBut(left) if left.len() == 1));
//! s.end();
//! assert!(!s.active());
//! ```

use std::collections::BTreeSet;

use crate::words::fill;

/// Which things the app's action is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    /// These ids.
    Only(BTreeSet<String>),
    /// Every thing in the list but these ids (Select all, then some taken off).
    AllBut(BTreeSet<String>),
}

impl Chosen {
    /// Whether one thing is in it.
    pub fn has(&self, id: &str) -> bool {
        match self {
            Chosen::Only(only) => only.contains(id),
            Chosen::AllBut(left) => !left.contains(id),
        }
    }
}

/// The list's selection: off, or on with what's chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Selection {
    on: bool,
    all: bool,
    ids: BTreeSet<String>,
}

impl Selection {
    /// A row held: selecting starts with it (or, already on, it's added or taken off as a tap would).
    pub fn start(&mut self, id: &str) {
        if self.on {
            self.toggle(id);
            return;
        }
        *self = Selection {
            on: true,
            all: false,
            ids: BTreeSet::from([id.to_string()]),
        };
    }

    /// A row tapped while selecting: added, or taken off.
    pub fn toggle(&mut self, id: &str) {
        if !self.on {
            return;
        }
        if !self.ids.remove(id) {
            self.ids.insert(id.to_string());
        }
    }

    /// Select all.
    pub fn all(&mut self) {
        self.on = true;
        self.all = true;
        self.ids.clear();
    }

    /// Select none (selecting stays on, with nothing chosen).
    pub fn none(&mut self) {
        self.all = false;
        self.ids.clear();
    }

    /// Back, the bar's ✕, or an action done: selecting ends.
    pub fn end(&mut self) {
        *self = Selection::default();
    }

    /// Whether selecting is on (the list shows ticks and `SelectBar`).
    pub fn active(&self) -> bool {
        self.on
    }

    /// Whether a row is chosen.
    pub fn has(&self, id: &str) -> bool {
        self.on && (self.all != self.ids.contains(id))
    }

    /// How many are chosen of the list's `total`.
    pub fn count(&self, total: usize) -> usize {
        if !self.on {
            0
        } else if self.all {
            total.saturating_sub(self.ids.len())
        } else {
            self.ids.len()
        }
    }

    /// Whether every one of the list's `total` is chosen (Select all then shows as done).
    pub fn is_all(&self, total: usize) -> bool {
        self.on && total > 0 && self.count(total) == total
    }

    /// What the app's action is for.
    pub fn chosen(&self) -> Chosen {
        if self.all {
            Chosen::AllBut(self.ids.clone())
        } else {
            Chosen::Only(self.ids.clone())
        }
    }

    /// The bar's count: "3 selected".
    pub fn words(&self, total: usize) -> String {
        fill(
            "plenty_core_select_count",
            &[&self.count(total).to_string()],
        )
    }

    /// Rows an action removed or moved out of the list: forgotten.
    pub fn forget(&mut self, gone: &[String]) {
        for id in gone {
            self.ids.remove(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hold_starts_and_taps_add_or_take_off() {
        let mut s = Selection::default();
        s.toggle("a");
        assert!(
            !s.active(),
            "a tap before a hold opens the row, it doesn't select"
        );
        s.start("a");
        s.toggle("b");
        s.toggle("a");
        assert!(s.has("b") && !s.has("a"));
        assert_eq!(s.count(10), 1);
        s.start("c");
        assert_eq!(s.count(10), 2, "a hold while selecting adds like a tap");
    }

    #[test]
    fn select_all_costs_nothing_and_counts_right() {
        let mut s = Selection::default();
        s.start("a");
        s.all();
        assert_eq!(s.count(20_000), 20_000);
        assert!(s.is_all(20_000));
        s.toggle("c9");
        assert!(!s.has("c9") && s.has("c8"));
        assert_eq!(s.count(20_000), 19_999);
        assert_eq!(
            s.chosen(),
            Chosen::AllBut(BTreeSet::from(["c9".to_string()]))
        );
        assert!(!s.chosen().has("c9") && s.chosen().has("c1"));
    }

    #[test]
    fn select_none_keeps_selecting_and_back_ends_it() {
        let mut s = Selection::default();
        s.start("a");
        s.all();
        s.none();
        assert!(s.active());
        assert_eq!(s.count(5), 0);
        assert_eq!(s.chosen(), Chosen::Only(BTreeSet::new()));
        s.end();
        assert!(!s.active() && !s.has("a"));
        assert_eq!(s.count(5), 0);
    }

    #[test]
    fn the_bar_says_how_many() {
        let mut s = Selection::default();
        s.start("a");
        assert_eq!(s.words(3), fill("plenty_core_select_count", &["1"]));
        assert!(crate::words::has("plenty_core_select_count"));
        assert!(crate::words::has("plenty_core_select_all"));
        assert!(crate::words::has("plenty_core_select_none"));
    }

    #[test]
    fn gone_rows_are_forgotten() {
        let mut s = Selection::default();
        s.start("a");
        s.toggle("b");
        s.forget(&["a".to_string()]);
        assert_eq!(s.count(9), 1);
    }
}
