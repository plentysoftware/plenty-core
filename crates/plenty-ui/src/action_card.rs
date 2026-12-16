//! The action card (Plenty Core, branch `camera-core`; Plenty Camera handover §12 #2): a card over a live view or a
//! screen, saying what was found and what can be done with it: the kind in the accent, a big line, a smaller line,
//! a warning box when there's something to be careful of, then buttons (the first filled in the accent and the rest
//! outlined, or every one outlined when there's a warning), and ✕ top right. Camera's Scan now; Wallet, Plants and
//! Warranty scanning later. The Slint piece is `ActionCard`.
//!
//! ```
//! use plenty_ui::action_card::Card;
//! let c = Card::new("Link", "plentysoftware.org", "https://plentysoftware.org/apps")
//!     .button("Open", "open")
//!     .button("Copy", "copy");
//! assert!(c.first_filled());
//! let warned = c.clone().warned("This link isn't secure.");
//! assert!(!warned.first_filled());
//! assert_eq!(warned.pressed(1), Some("copy"));
//! ```

/// One card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Card {
    /// What was found ("Link", "Wi-Fi network"), in the accent.
    pub kind: String,
    /// The big line.
    pub big: String,
    /// The smaller line under it.
    pub small: String,
    /// Something to be careful of, if any (then nothing is filled).
    pub warning: Option<String>,
    /// Each button's words and what it does.
    pub buttons: Vec<(String, String)>,
}

impl Card {
    /// A card with its three lines.
    pub fn new(kind: &str, big: &str, small: &str) -> Card {
        Card {
            kind: kind.into(),
            big: big.into(),
            small: small.into(),
            warning: None,
            buttons: Vec::new(),
        }
    }

    /// Adds a button (the first is the main step).
    pub fn button(mut self, words: &str, id: &str) -> Card {
        self.buttons.push((words.into(), id.into()));
        self
    }

    /// With a warning.
    pub fn warned(mut self, words: &str) -> Card {
        self.warning = Some(words.into());
        self
    }

    /// Whether the first button is filled (there's no warning).
    pub fn first_filled(&self) -> bool {
        self.warning.is_none()
    }

    /// What a button does.
    pub fn pressed(&self, i: usize) -> Option<&str> {
        self.buttons.get(i).map(|(_, id)| id.as_str())
    }

    /// The buttons' words, for the Slint piece.
    pub fn labels(&self) -> Vec<String> {
        self.buttons.iter().map(|(w, _)| w.clone()).collect()
    }
}
