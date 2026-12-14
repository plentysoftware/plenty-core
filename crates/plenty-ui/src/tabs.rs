//! A bottom bar whose tabs come and go while the app is open (Plenty To Do's Shopping tab shows only once there's a
//! shopping list). `BottomBar` takes its tabs as a list and the one you're on as a place in it, so when a tab appears
//! or goes the place has to move with it: this keeps the tabs by id and works the place out.
//!
//! When the tab you're on goes, you land on the nearest shown tab before it (Shopping goes: Lists), or the first.
//!
//! ```
//! use plenty_ui::tabs::Tabs;
//! let mut t = Tabs::new(&["today", "lists", "shopping"], "lists");
//! t.show("shopping", false);
//! assert_eq!(t.shown(), ["today", "lists"]);
//! t.choose(1);
//! t.show("shopping", true);
//! assert_eq!(t.current(), "lists");
//! assert_eq!(t.index(), 1);
//! t.choose(2);
//! t.show("shopping", false);
//! assert_eq!(t.current(), "lists", "the tab before it");
//! ```

/// The bar's tabs, by the app's ids, and the one you're on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tabs {
    all: Vec<(String, bool)>,
    current: String,
}

impl Tabs {
    /// Every tab the bar can have, in order (all shown to start with), and the one you start on.
    pub fn new(all: &[&str], current: &str) -> Tabs {
        let mut t = Tabs {
            all: all.iter().map(|id| (id.to_string(), true)).collect(),
            current: current.to_string(),
        };
        t.settle();
        t
    }

    /// Shows or hides a tab. True when that changed what the bar shows (give the bar `shown()` and `index()` again).
    pub fn show(&mut self, id: &str, shown: bool) -> bool {
        let mut changed = false;
        for (t, on) in &mut self.all {
            if t == id && *on != shown {
                *on = shown;
                changed = true;
            }
        }
        if changed {
            self.settle();
        }
        changed
    }

    /// When the tab you're on is hidden: the nearest shown one before it, else the first shown.
    fn settle(&mut self) {
        if self.shown().iter().any(|t| *t == self.current) {
            return;
        }
        let at = self
            .all
            .iter()
            .position(|(t, _)| *t == self.current)
            .unwrap_or(0);
        let before = self
            .all
            .iter()
            .take(at)
            .rev()
            .find(|(_, on)| *on)
            .or_else(|| self.all.iter().find(|(_, on)| *on));
        if let Some((t, _)) = before {
            self.current = t.clone();
        }
    }

    /// The tabs to show, in order.
    pub fn shown(&self) -> Vec<&str> {
        self.all
            .iter()
            .filter(|(_, on)| *on)
            .map(|(t, _)| t.as_str())
            .collect()
    }

    /// Whether a tab is shown.
    pub fn is_shown(&self, id: &str) -> bool {
        self.all.iter().any(|(t, on)| t == id && *on)
    }

    /// The tab you're on.
    pub fn current(&self) -> &str {
        &self.current
    }

    /// Its place in [`Tabs::shown`]: the bar's `current`.
    pub fn index(&self) -> i32 {
        self.shown()
            .iter()
            .position(|t| *t == self.current)
            .and_then(|p| i32::try_from(p).ok())
            .unwrap_or(0)
    }

    /// The bar's `chosen(i)`: goes to that tab. Returns its id (None for a place that isn't there).
    pub fn choose(&mut self, index: i32) -> Option<&str> {
        let id = self
            .shown()
            .get(usize::try_from(index).ok()?)
            .map(|s| s.to_string())?;
        self.current = id;
        Some(&self.current)
    }

    /// Goes to a tab by id (a shortcut opening Shopping), showing it if it was hidden.
    pub fn go(&mut self, id: &str) {
        if self.all.iter().any(|(t, _)| t == id) {
            self.show(id, true);
            self.current = id.to_string();
        }
    }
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

    #[test]
    fn the_place_follows_the_tab() {
        let mut t = Tabs::new(&["today", "lists", "shopping"], "today");
        assert_eq!(t.index(), 0);
        assert!(t.show("shopping", false));
        assert!(!t.show("shopping", false), "no change");
        assert!(!t.is_shown("shopping"));
        assert_eq!(t.choose(5), None);
        assert_eq!(t.choose(-1), None);
        assert_eq!(t.choose(1), Some("lists"));
        assert!(t.show("shopping", true));
        assert_eq!(t.index(), 1);
        // a tab before the current one appears: the place moves on, the tab stays
        assert!(t.show("today", false));
        assert_eq!(t.index(), 0);
        assert!(t.show("today", true));
        assert_eq!((t.current(), t.index()), ("lists", 1));
    }

    #[test]
    fn hiding_the_current_tab() {
        let mut t = Tabs::new(&["a", "b", "c"], "a");
        t.show("a", false);
        assert_eq!(t.current(), "b", "nothing before it: the first shown");
        t.go("c");
        assert_eq!(t.current(), "c");
        t.go("nope");
        assert_eq!(t.current(), "c");
        t.show("c", false);
        assert_eq!(t.current(), "b");
        t.go("a");
        assert!(t.is_shown("a"));
        assert_eq!(t.index(), 0);
        // an unknown start lands on the first
        assert_eq!(Tabs::new(&["x", "y"], "z").current(), "x");
    }
}
