//! Tiles in a grid (Plenty Core 0.34.0, plan 2.3; Declan: "tiles in a grid are always the same size"). The Slint
//! piece is `TileGrid`; these are its rules, written once more in Rust so they're tested (the Slint copies them):
//! columns by width, every tile one width, and where tile `i` sits.
//!
//! ```
//! use plenty_ui::tiles::{columns, tile_width};
//! assert_eq!(columns(360.0, 0), 2);
//! assert_eq!(columns(700.0, 0), 3);
//! assert_eq!(tile_width(360.0, 2, 12.0), 174.0);
//! ```

/// How many columns: the ones asked for, or by width (2 on a phone, 3 from 600, 4 from 900).
pub fn columns(width: f32, asked: usize) -> usize {
    if asked > 0 {
        asked
    } else if width >= 900.0 {
        4
    } else if width >= 600.0 {
        3
    } else {
        2
    }
}

/// Every tile's width: the grid's width less the gaps between, shared out evenly.
pub fn tile_width(width: f32, columns: usize, gap: f32) -> f32 {
    let n = columns.max(1) as f32;
    ((width - (n - 1.0) * gap) / n).max(0.0)
}

/// Where tile `i` is drawn: its column and row.
pub fn cell(i: usize, columns: usize) -> (usize, usize) {
    let c = columns.max(1);
    (i % c, i / c)
}

/// How many rows `count` tiles take.
pub fn rows(count: usize, columns: usize) -> usize {
    count.div_ceil(columns.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_follow_the_width_unless_asked() {
        assert_eq!(columns(320.0, 0), 2);
        assert_eq!(columns(599.0, 0), 2);
        assert_eq!(columns(600.0, 0), 3);
        assert_eq!(columns(900.0, 0), 4);
        assert_eq!(columns(360.0, 3), 3);
    }

    #[test]
    fn every_tile_is_one_width_and_the_row_fills_the_grid() {
        for (w, c) in [(360.0, 2), (411.0, 2), (700.0, 3), (1280.0, 4)] {
            let t = tile_width(w, c, 12.0);
            let used = t * c as f32 + 12.0 * (c as f32 - 1.0);
            assert!((used - w).abs() < 0.01, "{w} {c}");
        }
        assert_eq!(tile_width(0.0, 2, 12.0), 0.0);
    }

    #[test]
    fn tiles_go_along_then_down() {
        assert_eq!(cell(0, 2), (0, 0));
        assert_eq!(cell(1, 2), (1, 0));
        assert_eq!(cell(2, 2), (0, 1));
        assert_eq!(cell(7, 3), (1, 2));
        assert_eq!(rows(0, 2), 0);
        assert_eq!(rows(5, 2), 3);
        assert_eq!(rows(6, 3), 2);
    }
}
