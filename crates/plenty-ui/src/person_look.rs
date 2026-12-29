//! A look for one person (Plenty Core 0.35.1, N1; Talk handover §6.15, off by default): their bubbles, yours, a soft
//! glow of their colour behind the conversation and the icons in their colour, in their messages, card and calls
//! only. The top bar keeps the app's colour, and Answer, End call and a control that's on keep theirs, so a colour
//! never changes what something means. Words on a bubble pick dark or light by themselves ([`words_on`]), so they
//! stay easy to read. The app keeps one per person ([`PersonLook::to_json`]) and gives `TimelineList` its colours
//! ([`PersonLook::shown`]).
//!
//! ```
//! use plenty_ui::person_look::{PersonLook, COLOURS};
//! let off = PersonLook::default();
//! assert!(!off.on);
//! assert!(off.shown(0x4C8DF6, 0x2FBF71).is_none());
//! let sky = COLOURS[0].0;
//! let look = PersonLook { on: true, theirs: Some(sky), ..PersonLook::default() };
//! let shown = look.shown(0x4C8DF6, 0x2FBF71).unwrap_or_default();
//! assert_eq!(shown.theirs, sky);
//! assert_eq!(shown.mine, 0x2FBF71); // yours stay the app's accent unless chosen
//! assert!(plenty_ui::theme::contrast(shown.theirs, shown.theirs_words) >= 4.5);
//! assert_eq!(PersonLook::from_json(&look.to_json()), look);
//! ```

use crate::theme::{contrast, mix};
use serde_json::{json, Value};

/// The ten colours the picker offers, with their names (the Colour wheel gives any other).
pub const COLOURS: [(u32, &str); 10] = [
    (0x6EC6FF, "Sky blue"),
    (0xF2994A, "Orange"),
    (0x2FBF71, "Green"),
    (0x1FB5A8, "Teal"),
    (0x8B6CF2, "Violet"),
    (0xE5566B, "Rose"),
    (0xE3B341, "Gold"),
    (0xF48FB1, "Pink"),
    (0x8A9A5B, "Olive"),
    (0x9AA5B1, "Slate"),
];

/// One person's look. Off by default; nothing chosen means the app's own colours.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PersonLook {
    /// Use a look for this person.
    pub on: bool,
    /// Their bubbles' colour (none: their colour from Contacts).
    pub theirs: Option<u32>,
    /// Your bubbles' colour in their conversation (none: the app's accent).
    pub mine: Option<u32>,
    /// The soft glow of their colour behind the conversation and their call.
    pub glow: bool,
    /// The icons' colour (none: their bubbles' colour).
    pub icon: Option<u32>,
}

/// The colours a conversation is drawn in with a look on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shown {
    /// Their bubbles.
    pub theirs: u32,
    /// The words on their bubbles.
    pub theirs_words: u32,
    /// Your bubbles.
    pub mine: u32,
    /// The words on yours.
    pub mine_words: u32,
    /// The glow behind (none: no glow).
    pub glow: Option<u32>,
    /// The icons.
    pub icon: u32,
}

/// Dark or light words on `c`, whichever reads better: the darkest and lightest of the family's words, so a bubble
/// never looks pasted on (both pass 4.5:1 on any colour the picker or the wheel gives, or the better of the two).
pub fn words_on(c: u32) -> u32 {
    const DARK: u32 = 0x10151C;
    const LIGHT: u32 = 0xFFFFFF;
    if contrast(DARK, c) >= contrast(LIGHT, c) {
        DARK
    } else {
        LIGHT
    }
}

/// `c` made to read as words or an icon on `page` (3:1): darkened on a light page, lightened on a dark one (a name's
/// colour in a group, the icons; handover §4.10 "Light theme: name colours darken to pass contrast").
pub fn readable_on(c: u32, page: u32) -> u32 {
    let towards = if crate::theme::luminance(page) > 0.5 {
        0x000000
    } else {
        0xFFFFFF
    };
    let mut out = c & 0xFF_FFFF;
    for _ in 0..20 {
        if contrast(out, page) >= 3.0 {
            break;
        }
        out = mix(out, towards, 0.08);
    }
    out
}

impl PersonLook {
    /// The colours to draw their conversation in (none while the look is off). `their_colour` is their colour from
    /// Contacts, `accent` the app's.
    pub fn shown(&self, their_colour: u32, accent: u32) -> Option<Shown> {
        if !self.on {
            return None;
        }
        let theirs = self.theirs.unwrap_or(their_colour) & 0xFF_FFFF;
        let mine = self.mine.unwrap_or(accent) & 0xFF_FFFF;
        Some(Shown {
            theirs,
            theirs_words: words_on(theirs),
            mine,
            mine_words: words_on(mine),
            glow: self.glow.then_some(theirs),
            icon: self.icon.unwrap_or(theirs) & 0xFF_FFFF,
        })
    }

    /// As kept in the app's data (colours as "#RRGGBB").
    pub fn to_json(&self) -> Value {
        let hex =
            |c: Option<u32>| c.map_or(Value::Null, |c| json!(format!("#{:06X}", c & 0xFF_FFFF)));
        json!({
            "on": self.on,
            "theirs": hex(self.theirs),
            "mine": hex(self.mine),
            "glow": self.glow,
            "icon": hex(self.icon),
        })
    }

    /// From [`PersonLook::to_json`]; anything missing or broken is the default (off).
    pub fn from_json(v: &Value) -> PersonLook {
        let hex = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .and_then(|s| s.strip_prefix('#'))
                .filter(|s| s.len() == 6)
                .and_then(|s| u32::from_str_radix(s, 16).ok())
        };
        PersonLook {
            on: v.get("on").and_then(Value::as_bool).unwrap_or(false),
            theirs: hex("theirs"),
            mine: hex("mine"),
            glow: v.get("glow").and_then(Value::as_bool).unwrap_or(false),
            icon: hex("icon"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_read_on_every_colour_offered() {
        for (c, name) in COLOURS {
            assert!(contrast(c, words_on(c)) >= 4.5, "{name}");
        }
        // the wheel's extremes
        for c in [0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0x808080] {
            assert!(contrast(c, words_on(c)) >= 4.5, "{c:06X}");
        }
    }

    #[test]
    fn names_darken_on_light_and_lighten_on_dark() {
        let gold = 0xE3B341;
        let light = readable_on(gold, 0xF4F6F9);
        assert!(contrast(light, 0xF4F6F9) >= 3.0);
        assert!(crate::theme::luminance(light) < crate::theme::luminance(gold));
        let dark = readable_on(0x3A2E8C, 0x0F1724);
        assert!(contrast(dark, 0x0F1724) >= 3.0);
    }

    #[test]
    fn kept_and_read_back() {
        let look = PersonLook {
            on: true,
            theirs: Some(0x6EC6FF),
            mine: Some(0xF2994A),
            glow: true,
            icon: None,
        };
        assert_eq!(PersonLook::from_json(&look.to_json()), look);
        assert_eq!(
            PersonLook::from_json(&json!("rubbish")),
            PersonLook::default()
        );
        assert_eq!(
            PersonLook::from_json(&json!({"on": true, "theirs": "#12"})).theirs,
            None
        );
        let shown = look.shown(0, 0).unwrap_or_default();
        assert_eq!(shown.glow, Some(0x6EC6FF));
        assert_eq!(shown.icon, 0x6EC6FF);
    }
}
