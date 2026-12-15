//! The quick panel (Plenty Core, branch `camera-core`; Plenty Camera handover §12 #1): a panel rising from the
//! bottom over the screen, with a title and ✕, rows of chips and switches, and a link at the foot; at most two
//! thirds of the screen, the rest scrolling; it closes on ✕, Back or a tap above it. Camera's Quick settings now,
//! Gallery's and Music's sheets later. The Slint piece is `QuickPanel` (`ui/plenty.slint`); this is what it shows.
//!
//! ```
//! use plenty_ui::quick::{Quick, QuickRow};
//! let q = Quick {
//!     title: "Quick settings".into(),
//!     rows: vec![
//!         QuickRow::chips("Shape", "shape", &[("4:3", "4:3"), ("full", "Full")], "full"),
//!         QuickRow::switch("Grid", "grid", true),
//!     ],
//!     link: Some("All settings".into()),
//! };
//! assert_eq!(q.tap_chip(0, 0), Some(("shape".to_string(), "4:3".to_string())));
//! assert_eq!(q.tap_switch(1), Some(("grid".to_string(), false)));
//! assert_eq!(q.rows[0].chosen_index(), Some(1));
//! ```

/// One row of the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickRow {
    /// A label over a row of chips, one chosen.
    Chips {
        /// The label ("Shape").
        label: String,
        /// What it sets.
        key: String,
        /// Each chip: its value and its words.
        options: Vec<(String, String)>,
        /// The chosen value.
        chosen: String,
    },
    /// A switch with a label and, if any, a line under it.
    Switch {
        /// The label.
        label: String,
        /// The line under it ("Needed in this country").
        line: String,
        /// What it sets.
        key: String,
        /// On.
        on: bool,
        /// Can't be changed (on where the law needs it).
        locked: bool,
    },
}

impl QuickRow {
    /// A row of chips.
    pub fn chips(label: &str, key: &str, options: &[(&str, &str)], chosen: &str) -> QuickRow {
        QuickRow::Chips {
            label: label.into(),
            key: key.into(),
            options: options
                .iter()
                .map(|(v, w)| (v.to_string(), w.to_string()))
                .collect(),
            chosen: chosen.into(),
        }
    }

    /// A switch.
    pub fn switch(label: &str, key: &str, on: bool) -> QuickRow {
        QuickRow::Switch {
            label: label.into(),
            line: String::new(),
            key: key.into(),
            on,
            locked: false,
        }
    }

    /// A switch that can't be changed, with why under it.
    pub fn locked(label: &str, line: &str, key: &str, on: bool) -> QuickRow {
        QuickRow::Switch {
            label: label.into(),
            line: line.into(),
            key: key.into(),
            on,
            locked: true,
        }
    }

    /// The chosen chip's place.
    pub fn chosen_index(&self) -> Option<usize> {
        match self {
            QuickRow::Chips {
                options, chosen, ..
            } => options.iter().position(|(v, _)| v == chosen),
            QuickRow::Switch { .. } => None,
        }
    }
}

/// The panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Quick {
    /// Its title.
    pub title: String,
    /// Its rows.
    pub rows: Vec<QuickRow>,
    /// The accent link at the foot ("All settings"), if any.
    pub link: Option<String>,
}

impl Quick {
    /// A chip tapped: what to set, and to what.
    pub fn tap_chip(&self, row: usize, chip: usize) -> Option<(String, String)> {
        match self.rows.get(row)? {
            QuickRow::Chips { key, options, .. } => {
                options.get(chip).map(|(v, _)| (key.clone(), v.clone()))
            }
            QuickRow::Switch { .. } => None,
        }
    }

    /// A switch tapped: what to set, and to what (nothing for a locked one).
    pub fn tap_switch(&self, row: usize) -> Option<(String, bool)> {
        match self.rows.get(row)? {
            QuickRow::Switch {
                key,
                on,
                locked: false,
                ..
            } => Some((key.clone(), !on)),
            _ => None,
        }
    }
}
