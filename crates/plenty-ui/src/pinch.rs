//! Text size by pinch (Plenty Core 0.35.1, T27; Talk handover §4.15): two fingers resize a conversation's text, a
//! pill "Text size 120%" shows while pinching, and letting go keeps the size as the app's own Text size
//! (Make it yours › Text size, `font_size`), so it's also reachable there. `PinchTextSize` draws it; it snaps to the
//! sizes Text size offers ([`SIZES`]) as the fingers move, so what's shown is what's kept.
//!
//! ```
//! use plenty_ui::pinch::{font_size_for, percent, snapped};
//! assert_eq!(snapped(1.0 * 1.12), 1.15);
//! assert_eq!(snapped(1.0 * 3.0), 1.3); // never past the largest
//! assert_eq!(font_size_for(1.15), 2);
//! assert_eq!(percent(1.15), "Text size 115%");
//! ```

/// The app's Text sizes (Make it yours › Text size), smallest first; `font_size` is the index.
pub const SIZES: [f32; 4] = [0.85, 1.0, 1.15, 1.3];

/// The Text size nearest `wanted` (the size the pinch started at times its scale).
pub fn snapped(wanted: f32) -> f32 {
    let mut best = 1.0;
    let mut gap = f32::MAX;
    for s in SIZES {
        let d = (s - wanted).abs();
        if d < gap {
            gap = d;
            best = s;
        }
    }
    best
}

/// The `font_size` choice (0 to 3) for a size.
pub fn font_size_for(size: f32) -> i64 {
    let s = snapped(size);
    SIZES
        .iter()
        .position(|x| (*x - s).abs() < 0.001)
        .map_or(1, |i| i as i64)
}

/// The pill's words: "Text size 115%".
pub fn percent(size: f32) -> String {
    format!("Text size {}%", (snapped(size) * 100.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_is_its_own_choice() {
        for (i, s) in SIZES.iter().enumerate() {
            assert_eq!(snapped(*s), *s);
            assert_eq!(font_size_for(*s), i as i64);
        }
        assert_eq!(snapped(0.1), 0.85);
        assert_eq!(snapped(1.07), 1.0);
        assert_eq!(snapped(1.08), 1.15);
        assert_eq!(percent(0.85), "Text size 85%");
    }
}
