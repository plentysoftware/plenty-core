//! Accessibility's Simple mode (Plenty Core 0.35.0, C3, off by default) and the sizes every Core piece is drawn
//! with (C9; design page 20; the Standard 5.0.1 §8.11). Simple mode lives inside Accessibility, never a place of its
//! own: bigger and calmer, and nothing important goes (Declan's feedback 6). It makes the text at least Large on top
//! of the phone's own size, the touch targets bigger and the motion calm; the app keeps its tabs, lists, search and
//! main action, and moves only its less-used extras into Settings, where they can still be found. The app names
//! those extras once ([`set_simple_moves`]), so Accessibility says what moves. Lock Simple mode makes turning it off
//! ask for the app's PIN ([`needs_pin`]).
//!
//! ```
//! use plenty_ui::accessibility::{reduce_motion, text_size, touch};
//! use plenty_ui::theme::{Choices, Theme};
//! let simple = Choices { simple_mode: true, ..Choices::default() };
//! let t = Theme::from(&simple, true);
//! assert_eq!(touch(&simple, &t), 56.0);
//! assert!(text_size(&simple, &t) >= 1.15);
//! assert!(reduce_motion(&simple));
//! assert!(!reduce_motion(&Choices::default()));
//! ```

use std::sync::Mutex;

use crate::settings::{Row, Section, Value};
use crate::theme::{Choices, Theme};
use crate::words::word;

/// Simple mode's setting (off).
pub const SIMPLE_KEY: &str = "plenty_simple_mode";
/// Lock Simple mode's setting (off): turning Simple mode off asks for the app's PIN.
pub const SIMPLE_LOCK_KEY: &str = "plenty_simple_mode_locked";

/// The touch size in Simple mode (the bigger touch targets' 56).
pub const SIMPLE_TOUCH: f32 = 56.0;
/// The least text size in Simple mode (Large, 1.15 times the phone's).
pub const SIMPLE_TEXT: f32 = 1.15;

static MOVES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The app's less-used extras that move into Settings in Simple mode ("Statistics", "Scheduled texts"), in its own
/// words, said under Accessibility's What moves to Settings. An app that moves nothing names none.
pub fn set_simple_moves(extras: &[&str]) {
    if let Ok(mut m) = MOVES.lock() {
        *m = extras
            .iter()
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .collect();
    }
}

/// What the app named with [`set_simple_moves`].
pub fn simple_moves() -> Vec<String> {
    MOVES.lock().map(|m| m.clone()).unwrap_or_default()
}

/// The smallest touch target, in dp: 56 in Simple mode, else the theme's (48, or 56 with bigger touch targets).
pub fn touch(c: &Choices, t: &Theme) -> f32 {
    if c.simple_mode {
        t.touch.max(SIMPLE_TOUCH)
    } else {
        t.touch
    }
}

/// The app's text size on top of the phone's: at least Large in Simple mode, else the person's choice.
pub fn text_size(c: &Choices, t: &Theme) -> f32 {
    if c.simple_mode {
        t.text_size.max(SIMPLE_TEXT)
    } else {
        t.text_size
    }
}

/// Motion is calm (fades instead of slides) with Reduce motion, and in Simple mode.
pub fn reduce_motion(c: &Choices) -> bool {
    c.reduce_motion || c.simple_mode
}

/// Whether setting `key` to `v` must ask for the app's PIN first: turning Simple mode, or its lock, off while Simple
/// mode is locked. The app asks with App lock's own PIN pad, then sets it.
///
/// ```
/// use plenty_ui::accessibility::{needs_pin, SIMPLE_KEY};
/// use plenty_ui::settings::Value;
/// use plenty_ui::theme::Choices;
/// let locked = Choices { simple_mode: true, simple_locked: true, ..Choices::default() };
/// assert!(needs_pin(&locked, SIMPLE_KEY, &Value::Bool(false)));
/// assert!(!needs_pin(&locked, SIMPLE_KEY, &Value::Bool(true)));
/// assert!(!needs_pin(&Choices::default(), SIMPLE_KEY, &Value::Bool(false)));
/// ```
pub fn needs_pin(c: &Choices, key: &str, v: &Value) -> bool {
    let off = matches!(v, Value::Bool(false));
    c.simple_mode && c.simple_locked && off && (key == SIMPLE_KEY || key == SIMPLE_LOCK_KEY)
}

/// Accessibility's Simple mode card: the switch, then (while it's on) what moves to Settings and Lock Simple mode.
pub fn simple_section(c: &Choices) -> Section {
    let mut rows = vec![Row::Toggle {
        title: word("plenty_core_simple_mode").to_string(),
        info: Some(word("plenty_core_simple_mode_info").to_string()),
        key: SIMPLE_KEY,
        on: c.simple_mode,
        summary: Some(word("plenty_core_simple_mode_summary").to_string()),
    }];
    if c.simple_mode {
        let moves = simple_moves();
        rows.push(Row::Fixed {
            title: word("plenty_core_simple_moves").to_string(),
            info: Some(word("plenty_core_simple_moves_info").to_string()),
            value: if moves.is_empty() {
                word("plenty_core_simple_moves_none").to_string()
            } else {
                moves.join(", ")
            },
        });
        rows.push(Row::Toggle {
            title: word("plenty_core_simple_lock").to_string(),
            info: Some(word("plenty_core_simple_lock_info").to_string()),
            key: SIMPLE_LOCK_KEY,
            on: c.simple_locked,
            summary: Some(word("plenty_core_simple_lock_summary").to_string()),
        });
    }
    Section {
        label: Some(word("plenty_core_simple_mode").to_string()),
        rows,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn simple_mode_is_bigger_and_calmer_and_off_by_default() {
        let c = Choices::default();
        assert!(!c.simple_mode && !c.simple_locked);
        let t = Theme::from(&c, true);
        assert_eq!(touch(&c, &t), 48.0);
        assert_eq!(text_size(&c, &t), 1.0);
        let xl = Choices {
            simple_mode: true,
            font_size: 3,
            ..Choices::default()
        };
        let t = Theme::from(&xl, true);
        assert_eq!(text_size(&xl, &t), 1.3, "a bigger choice is kept");
    }

    #[test]
    fn the_card_says_what_moves_only_while_on() {
        let off = simple_section(&Choices::default());
        assert_eq!(off.rows.len(), 1);
        assert!(matches!(&off.rows[0], Row::Toggle { key, on: false, .. } if *key == SIMPLE_KEY));
        set_simple_moves(&["Statistics", " ", "Scheduled texts"]);
        let on = simple_section(&Choices {
            simple_mode: true,
            ..Choices::default()
        });
        assert_eq!(on.rows.len(), 3);
        assert!(
            matches!(&on.rows[1], Row::Fixed { value, .. } if value == "Statistics, Scheduled texts")
        );
        set_simple_moves(&[]);
        assert!(simple_moves().is_empty());
    }

    #[test]
    fn the_lock_asks_for_the_pin_only_to_turn_off() {
        let locked = Choices {
            simple_mode: true,
            simple_locked: true,
            ..Choices::default()
        };
        assert!(needs_pin(&locked, SIMPLE_LOCK_KEY, &Value::Bool(false)));
        assert!(!needs_pin(&locked, "plenty_bold", &Value::Bool(false)));
    }
}
