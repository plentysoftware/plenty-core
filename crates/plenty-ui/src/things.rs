//! ThingLook (Plenty News handover §8.10, §12.1 #1): the 13 thing colours and the 48 thing icons any app can give its
//! folders, lists or books, separate from the app colour and accent. Each colour is at least 3:1 on a true-black card,
//! and its icon colour at least 3:1 on it; in the Light theme a tile gets a 1 px edge 20% darker. The Slint
//! `ThingLookPicker` draws the picker (13 round swatches, a 6-column icon grid, a preview); these are its rules and
//! words. Which apps use it is for each app's design round.

use crate::words::{fill, word};

/// The thing colours: key, colour, whether its icon is dark (#1A1206) rather than white.
pub const COLOURS: [(&str, u32, bool); 13] = [
    ("green", 0x2E8B57, false),
    ("teal", 0x0F7F8A, false),
    ("sky", 0x2B7BC4, false),
    ("blue", 0x3B5BDB, false),
    ("indigo", 0x6250D6, false),
    ("purple", 0x8A44C4, false),
    ("pink", 0xC23D7E, false),
    ("brick", 0xC0432F, false),
    ("orange", 0xD2601A, false),
    ("amber", 0xE3A21A, true),
    ("olive", 0x7C9A2D, false),
    ("brown", 0x8A5A3B, false),
    ("grey", 0x5F6B78, false),
];

/// The thing icons, in the picker's order (names `thing-<key>` in `plenty_ui::icons`).
pub const ICONS: [&str; 48] = [
    "folder",
    "newspaper",
    "globe",
    "flag",
    "landmark",
    "pin",
    "storm",
    "sun",
    "flame",
    "shield",
    "lock",
    "code",
    "terminal",
    "server",
    "chip",
    "phone",
    "home",
    "bolt",
    "rocket",
    "flask",
    "bulb",
    "cap",
    "book",
    "briefcase",
    "chart",
    "coin",
    "bag",
    "car",
    "send",
    "mountain",
    "leaf",
    "paw",
    "pram",
    "pulse",
    "utensils",
    "coffee",
    "trophy",
    "game",
    "music",
    "mic",
    "video",
    "tv",
    "camera",
    "palette",
    "people",
    "heart",
    "star",
    "feed",
];

/// The dark icon colour on a light tile (Amber).
pub const DARK_ICON: u32 = 0x1A1206;

/// A colour's place by its key (`green`) or `#RRGGBB`, ignoring case.
pub fn colour_index(key_or_hex: &str) -> Option<usize> {
    let k = key_or_hex.trim().to_ascii_lowercase();
    let hex = crate::folders::parse_hex(&k);
    COLOURS
        .iter()
        .position(|(name, c, _)| *name == k || hex == Some(*c))
}

/// A colour as `#RRGGBB` by its place.
pub fn colour_hex(i: usize) -> Option<String> {
    COLOURS.get(i).map(|(_, c, _)| crate::folders::hex(*c))
}

/// The icon's colour on a tile of colour `i`: white, or dark on Amber.
pub fn icon_colour(i: usize) -> u32 {
    match COLOURS.get(i) {
        Some((_, _, true)) => DARK_ICON,
        _ => 0xFFFFFF,
    }
}

/// The 1 px edge a tile gets in the Light theme: the colour 20% darker.
pub fn light_edge(c: u32) -> u32 {
    let ch = |shift: u32| (((c >> shift) & 0xFF) * 8 / 10) << shift;
    ch(16) | ch(8) | ch(0)
}

/// An icon's place by its key.
pub fn icon_index(key: &str) -> Option<usize> {
    ICONS.iter().position(|k| *k == key)
}

/// A new thing's look: the folder icon in the next colour along after the ones used last (`used`: colour places of
/// the things there are, in order).
pub fn next_colour(used: &[usize]) -> usize {
    used.last().map_or(0, |i| (i + 1) % COLOURS.len())
}

/// An icon's name ("News").
pub fn icon_name(key: &str) -> String {
    word(&format!("plenty_core_thing_icon_{key}")).to_string()
}

/// A colour's name ("Green").
pub fn colour_name(i: usize) -> String {
    COLOURS
        .get(i)
        .map(|(k, _, _)| word(&format!("plenty_core_thing_colour_{k}")).to_string())
        .unwrap_or_default()
}

/// What a screen reader says for an icon in the picker ("Icon: News", ", chosen").
pub fn icon_spoken(key: &str, chosen: bool) -> String {
    let s = fill("plenty_core_icon_named", &[&icon_name(key)]);
    if chosen {
        fill("plenty_core_chosen_after", &[&s])
    } else {
        s
    }
}

/// What a screen reader says for a colour ("Colour: Green", ", chosen").
pub fn colour_spoken(i: usize, chosen: bool) -> String {
    let s = fill("plenty_core_thing_colour_named", &[&colour_name(i)]);
    if chosen {
        fill("plenty_core_chosen_after", &[&s])
    } else {
        s
    }
}

/// Contrast between two colours (WCAG).
pub fn contrast(a: u32, b: u32) -> f64 {
    fn lum(c: u32) -> f64 {
        let ch = |shift: u32| {
            let x = f64::from((c >> shift) & 0xFF) / 255.0;
            if x <= 0.039_28 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
    }
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_in_the_set_and_has_a_name() {
        for k in ICONS {
            assert!(crate::icons::svg(&format!("thing-{k}")).is_some(), "{k}");
            assert!(
                crate::words::has(&format!("plenty_core_thing_icon_{k}")),
                "{k}"
            );
        }
        assert_eq!(icon_name("newspaper"), "News");
        assert_eq!(icon_spoken("storm", true), "Icon: Weather, chosen");
    }

    #[test]
    fn colours_are_readable_on_true_black_and_their_icons_on_them() {
        for (i, (k, c, _)) in COLOURS.iter().enumerate() {
            assert!(contrast(*c, 0) >= 3.0, "{k} on black");
            assert!(contrast(*c, icon_colour(i)) >= 3.0, "{k}'s icon");
            assert!(
                crate::words::has(&format!("plenty_core_thing_colour_{k}")),
                "{k}"
            );
        }
        assert_eq!(colour_index("Amber"), Some(9));
        assert_eq!(colour_index("#2e8b57"), Some(0));
        assert_eq!(colour_hex(1).as_deref(), Some("#0F7F8A"));
        assert_eq!(icon_colour(9), DARK_ICON);
        assert_eq!(colour_spoken(0, false), "Colour: Green");
    }

    #[test]
    fn light_edge_and_next_colour() {
        assert_eq!(light_edge(0x64_C8_FF), 0x50_A0_CC);
        assert_eq!(next_colour(&[]), 0);
        assert_eq!(next_colour(&[0, 4]), 5);
        assert_eq!(next_colour(&[12]), 0);
        assert_eq!(icon_index("feed"), Some(47));
    }
}
