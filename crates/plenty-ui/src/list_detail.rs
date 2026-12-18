//! A list and the thing chosen from it side by side on a tablet or sideways, one at a time on a phone held upright
//! (Plenty Core 0.33.0; the Slint `ListDetail` with a `ListPane` and a `DetailPane`). The rules here are the Slint
//! piece's, for the app's Back and for tests.
//!
//! ```
//! use plenty_ui::list_detail::{back, wide, Back};
//! assert!(wide(1280.0, 800.0));
//! assert!(!wide(412.0, 915.0));
//! assert_eq!(back(false, true), Back::CloseDetail);
//! assert_eq!(back(true, true), Back::Leave);
//! ```

/// Whether there's room for both columns: 600 px across held sideways, or 840 px across any way.
pub fn wide(width: f32, height: f32) -> bool {
    width >= 840.0 || (width >= 600.0 && width > height)
}

/// What Back does on a list-and-detail screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    /// Close the chosen thing and show the list again (a phone held upright).
    CloseDetail,
    /// Back goes on to whatever is under the screen (both columns show, or nothing is chosen).
    Leave,
}

/// Back on a list-and-detail screen: on a phone held upright with a thing open, it closes the thing; side by side,
/// the list is still there, so Back goes on.
pub fn back(wide: bool, showing: bool) -> Back {
    if showing && !wide {
        Back::CloseDetail
    } else {
        Back::Leave
    }
}

/// How many things Back can close (for the window's `depth`): one while a thing fills the screen.
pub fn depth(wide: bool, showing: bool) -> i32 {
    i32::from(back(wide, showing) == Back::CloseDetail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tablets_and_sideways_get_two_columns() {
        assert!(wide(900.0, 1200.0), "a tablet upright");
        assert!(wide(915.0, 412.0), "a phone sideways");
        assert!(!wide(599.0, 400.0), "a small phone sideways");
        assert!(!wide(700.0, 900.0), "a small tablet upright");
        assert_eq!(back(false, false), Back::Leave);
        assert_eq!(depth(false, true), 1);
        assert_eq!(depth(true, true), 0);
    }
}
