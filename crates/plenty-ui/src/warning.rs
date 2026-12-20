//! The warning card (`WarningCard`; the Standard 3.1.0 §6.8, Clock handover §6.3): when something stops an app's main
//! job working, one card for the worst problem: a title, one line, and one Fix it. The words say what's wrong, never
//! the colour alone. Since Plenty Core 0.34.0 (decision 2, one problem at a time) the card never counts the others:
//! the next shows once this one is fixed. A missing permission uses `NeedCard` and `plenty_shell::permission`.
//!
//! ```
//! use plenty_ui::warning::more_line;
//! assert_eq!(more_line(0), "");
//! assert_eq!(more_line(3), "", "one problem at a time: no \"3 more things to fix\"");
//! ```

use crate::words::word;

/// The line under the worst problem for the others still to fix: always "" since Plenty Core 0.34.0 (decision 2:
/// one problem at a time; the next shows once this one is fixed). Kept so apps that pass it to `WarningCard.more`
/// still build.
pub fn more_line(others: usize) -> String {
    let _ = others;
    String::new()
}

/// The card's one action: "Fix it".
pub fn fix_it() -> &'static str {
    word("plenty_core_fix_it")
}

/// How serious a warning is (Plenty Weather's three levels, handover §12 item 5; any app with levelled warnings):
/// the card's border and icon tile take the level's tone, and its word goes before the title when spoken, so the
/// colour never carries the meaning alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// The worst: act now (BOM's major warnings, cyclones, tsunamis).
    Severe,
    /// A warning to watch.
    Watch,
    /// Something to know about.
    Information,
}

impl Level {
    /// The level's word, spoken before the card ("Severe warning").
    pub fn word(self) -> &'static str {
        word(match self {
            Level::Severe => "plenty_core_level_severe",
            Level::Watch => "plenty_core_level_watch",
            Level::Information => "plenty_core_level_information",
        })
    }

    /// The tone and the colour on it (0xRRGGBB), for a dark (Dark, True black) or light theme. Each passes 3:1
    /// against the theme's cards, and the colour on it passes 4.5:1.
    ///
    /// ```
    /// use plenty_ui::warning::Level;
    /// assert_eq!(Level::Severe.tone(true).0, 0xFF6B6B);
    /// ```
    pub fn tone(self, dark: bool) -> (u32, u32) {
        match (self, dark) {
            (Level::Severe, true) => (0xFF6B6B, 0x000000),
            (Level::Severe, false) => (0xB3261E, 0xFFFFFF),
            (Level::Watch, true) => (0xF5B82E, 0x000000),
            (Level::Watch, false) => (0x8A5300, 0xFFFFFF),
            (Level::Information, true) => (0x7FB2FF, 0x000000),
            (Level::Information, false) => (0x1F5FAD, 0xFFFFFF),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::Level;
    use crate::theme::{contrast, Choices, Theme};

    #[test]
    fn tones_pass_in_every_theme() {
        for mode in 0..4 {
            for dark_phone in [false, true] {
                let c = Choices {
                    theme_mode: mode,
                    ..Choices::default()
                };
                let t = Theme::from(&c, dark_phone);
                let dark = t.dark;
                let card = crate::theme::card_on(t.page, dark);
                for l in [Level::Severe, Level::Watch, Level::Information] {
                    let (tone, on) = l.tone(dark);
                    assert!(contrast(tone, card) >= 3.0, "{l:?} {mode} {card:06x}");
                    assert!(contrast(tone, t.page) >= 3.0, "{l:?} {mode}");
                    assert!(contrast(tone, on) >= 4.5, "{l:?}");
                    assert!(!l.word().is_empty());
                }
            }
        }
    }
}
