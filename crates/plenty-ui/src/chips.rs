//! A chip row with **Other** (`ChipsWithMore`; Plenty Refuel's fuel bar, handover §5.1 and §12.1 item 2; Weather's
//! places and Music's filters later): the person's starred items as chips, then a dashed **Other** chip that opens a
//! menu in sections, each row with a 48dp star; tapping a row's name looks once (it shows as a chosen chip until
//! another is chosen); starred chips that don't fit at the current text size move into the menu, their star kept.
//!
//! ```
//! use plenty_ui::chips::{fit, Item};
//! let items = vec![Item::new("u91", "U91", true), Item::new("charging", "Charging", true), Item::new("diesel", "Diesel", true)];
//! // room for 320 px: the Other chip takes 110, U91 70, Charging 120; Diesel doesn't fit
//! let (bar, menu) = fit(&items, &[70.0, 120.0, 90.0], 110.0, 320.0, 8.0, None);
//! assert_eq!(bar, vec!["u91", "charging"]);
//! assert!(menu.contains(&"diesel".to_string()));
//! ```

/// One item: a chip when starred, else a row in Other's menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Its id.
    pub id: String,
    /// Its words.
    pub label: String,
    /// Starred.
    pub starred: bool,
}

impl Item {
    /// A new item.
    pub fn new(id: &str, label: &str, starred: bool) -> Item {
        Item {
            id: id.into(),
            label: label.into(),
            starred,
        }
    }
}

/// About how wide a chip is at the current text size, in logical px (its words at ~0.55 em a letter, its padding,
/// and room for a bolt), for the row's first layout; Slint's own measure replaces it once drawn.
pub fn chip_width(label: &str, font_px: f32, icon: bool) -> f32 {
    let letters = label.chars().count() as f32;
    letters * font_px * 0.55 + 28.0 + if icon { font_px + 6.0 } else { 0.0 }
}

/// Which starred items fit in the bar (in order) and which go in Other's menu (every other item, in order). `widths`
/// are the items' chip widths (starred ones', in order of `items`), `more` the Other chip's, `room` the row's width,
/// `gap` between chips. A "look once" choice (`looking`) that isn't starred takes the first place.
pub fn fit(
    items: &[Item],
    widths: &[f32],
    more: f32,
    room: f32,
    gap: f32,
    looking: Option<&str>,
) -> (Vec<String>, Vec<String>) {
    let mut used = more;
    let mut bar: Vec<String> = Vec::new();
    let mut order: Vec<(usize, &Item)> = items
        .iter()
        .enumerate()
        .filter(|(_, i)| i.starred)
        .collect();
    if let Some(l) = looking {
        if let Some(pos) = items.iter().position(|i| i.id == l && !i.starred) {
            if let Some(it) = items.get(pos) {
                order.insert(0, (pos, it));
            }
        }
    }
    for (i, it) in order {
        let w = widths.get(i).copied().unwrap_or(80.0);
        if used + gap + w <= room {
            used += gap + w;
            bar.push(it.id.clone());
        } else {
            break;
        }
    }
    let menu = items
        .iter()
        .filter(|i| !bar.contains(&i.id) || !i.starred)
        .map(|i| i.id.clone())
        .collect();
    (bar, menu)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn look_once_takes_the_first_place_and_widths_grow_with_text() {
        let items = vec![
            Item::new("u91", "U91", true),
            Item::new("e85", "E85", false),
        ];
        let (bar, menu) = fit(&items, &[70.0, 70.0], 110.0, 400.0, 8.0, Some("e85"));
        assert_eq!(bar, vec!["e85", "u91"]);
        assert!(
            menu.contains(&"e85".to_string()),
            "a look-once item stays in the menu"
        );
        assert!(chip_width("Charging", 30.0, true) > chip_width("Charging", 15.0, true));
        let (bar, _) = fit(&items, &[500.0], 110.0, 400.0, 8.0, None);
        assert!(bar.is_empty(), "nothing fits: all in Other");
    }
}
