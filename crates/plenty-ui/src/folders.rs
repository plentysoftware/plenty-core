//! Folder icons and colours, for any app with folders (Plenty Bookmarks handover §12.1 #7): a small set of icons
//! from the icon set and the chart palette as folder colours, each with the words a screen reader says.

use crate::words::{fill, word};

/// The folder icons, in the order the picker shows them (names in `plenty_ui::icons`).
pub const FOLDER_ICONS: [&str; 16] = [
    "folder", "home", "food", "baby", "car", "money", "work", "travel", "game", "music", "film",
    "book", "shopping", "tools", "heart", "star",
];

/// The folder colours: the chart palette (`dark`: true black's and dark's), each at least 3:1 on the card.
pub fn colours(dark: bool) -> [u32; 8] {
    crate::chart::palette(dark)
}

/// A colour as `#RRGGBB`.
pub fn hex(c: u32) -> String {
    format!("#{:06X}", c & 0xFF_FFFF)
}

/// Reads `#RRGGBB`.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    (h.len() == 6)
        .then(|| u32::from_str_radix(h, 16).ok())
        .flatten()
}

/// The colour kept for a folder shown in the other theme: the same place in the other palette.
pub fn for_theme(kept: &str, dark: bool) -> Option<u32> {
    let c = parse_hex(kept)?;
    let i = colours(true)
        .iter()
        .chain(colours(false).iter())
        .position(|x| *x == c)?
        % 8;
    colours(dark).get(i).copied()
}

/// What a screen reader says for a folder icon ("Icon: food").
pub fn icon_spoken(name: &str) -> String {
    let key = format!("plenty_core_folder_icon_{}", name.replace('-', "_"));
    fill("plenty_core_icon_named", &[word(&key)])
}

/// What a screen reader says for a colour ("Colour 3 of 8").
pub fn colour_spoken(i: usize, chosen: bool) -> String {
    let n = (i + 1).to_string();
    let s = fill("plenty_core_colour_n_of", &[&n, "8"]);
    if chosen {
        fill("plenty_core_chosen_after", &[&s])
    } else {
        s
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_in_the_set_and_has_words() {
        for n in FOLDER_ICONS {
            assert!(crate::icons::svg(n).is_some(), "{n}");
            assert!(
                crate::words::has(&format!("plenty_core_folder_icon_{n}")),
                "{n}"
            );
        }
        assert_eq!(icon_spoken("food"), "Icon: food");
    }

    #[test]
    fn colours_follow_the_theme() {
        let d = colours(true)[2];
        assert_eq!(for_theme(&hex(d), false), Some(colours(false)[2]));
        assert_eq!(parse_hex("#0f766e"), Some(0x0F766E));
        assert_eq!(parse_hex("teal"), None);
        assert_eq!(colour_spoken(2, true), "Colour 3 of 8, chosen");
    }
}
