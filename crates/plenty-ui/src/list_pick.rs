//! A picker as a list (`ListPicker`; Plenty Core branch `weather-core`, Weather handover §6.1 and §12 item 1;
//! Warranty, Budget and Talk later): a full-screen picker opened from the title, with a search bar that can offer
//! results to add, the things to pick as rows (an icon, a name, a line, a value on the right, the one showing
//! outlined with a tick), an "Add" section and a footer link. Calculator's `ModePicker` has tiles; this has rows.
//! Tapping a row picks it and closes the picker; Back changes nothing.
//!
//! ```
//! use plenty_ui::list_pick::Item;
//! let i = Item::new("p1", "Bohle Plains", "My location · follows the phone").value("33°").chosen(true);
//! assert_eq!(i.spoken(), "Bohle Plains, My location · follows the phone, 33°, showing");
//! assert!(i.matches("bohle") && !i.matches("cairns"));
//! ```

use crate::words::word;

/// One row of the picker.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Item {
    /// Its id, handed back when it's picked.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The line under the name ("" for none).
    pub line: String,
    /// The value on the right ("33°"; "" for none).
    pub value: String,
    /// The one showing now.
    pub chosen: bool,
}

impl Item {
    /// A row with its id, name and line.
    pub fn new(id: &str, name: &str, line: &str) -> Item {
        Item {
            id: id.into(),
            name: name.into(),
            line: line.into(),
            ..Item::default()
        }
    }

    /// With a value on the right.
    pub fn value(mut self, v: &str) -> Item {
        self.value = v.into();
        self
    }

    /// Showing now (outlined, ticked).
    pub fn chosen(mut self, on: bool) -> Item {
        self.chosen = on;
        self
    }

    /// The row as heard: name, line, value, and "showing" for the one showing.
    pub fn spoken(&self) -> String {
        let mut parts: Vec<&str> = vec![&self.name];
        for p in [&self.line, &self.value] {
            if !p.is_empty() {
                parts.push(p);
            }
        }
        if self.chosen {
            parts.push(word("plenty_core_showing"));
        }
        parts.join(", ")
    }

    /// Whether a search finds it (its name or line, ignoring case; an empty search finds everything).
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty()
            || self.name.to_lowercase().contains(&q)
            || self.line.to_lowercase().contains(&q)
    }
}

/// The rows a search keeps, in order.
pub fn filter(items: &[Item], query: &str) -> Vec<Item> {
    items.iter().filter(|i| i.matches(query)).cloned().collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn rows() {
        let all = vec![
            Item::new("a", "Cairns", "QLD 4870").value("31°"),
            Item::new("b", "London", "England, United Kingdom"),
        ];
        assert_eq!(filter(&all, "").len(), 2);
        assert_eq!(filter(&all, " qld ").len(), 1);
        assert_eq!(filter(&all, "zzz").len(), 0);
        assert_eq!(all[1].spoken(), "London, England, United Kingdom");
        assert_eq!(Item::new("c", "Here", "").spoken(), "Here");
    }
}
