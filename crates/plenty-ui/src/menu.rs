//! The one menu (Plenty Core 0.34.0, plan 2.1; Declan, 19 Dec: "in the centre of the screen, with a light blur over
//! what's behind", "Cancel in the bottom-right corner of the menu and tap-outside to close", and "top-right only when
//! the thing tapped is up there").
//!
//! - Sort, filter, +, Share and add menus open **centred**: [`width`] wide, as tall as their rows up to 70% of the
//!   screen, in the middle of what the status bar and the keyboard leave, the blurred backdrop behind, Cancel at the
//!   bottom right.
//! - Only the top bar's ⋮ and a row's own ⋮ open **anchored**: the menu's top-right corner at the button tapped,
//!   below it, or above it when there's no room.
//! - A tap outside cancels either; Back does too.
//!
//! The Slint piece is `Menu` (`ui/pieces/menus.slint`), which an app can put on a screen itself. Rust opens one with
//! [`crate::menu_glue!`]'s `open_centred`, `open_sort` and `open_anchored`; `PlentyWindow` draws it over everything.
//! The functions here are the piece's geometry, written once more in Rust so it's tested: the Slint copies them.
//!
//! ```
//! use plenty_ui::menu::{width, Screen};
//! assert_eq!(width(411.0), 360.0);
//! assert_eq!(width(360.0), 312.0);
//! let s = Screen { width: 360.0, height: 760.0, top: 24.0, bottom: 48.0 };
//! let r = s.centred(200.0);
//! assert_eq!(r.x + r.width / 2.0, 180.0);
//! ```

/// The widest a menu gets.
pub const MOST_WIDE: f32 = 360.0;
/// What a menu leaves at the sides together (24 each side).
pub const SIDES: f32 = 48.0;
/// The most of the screen's height a menu takes before its rows scroll.
pub const MOST_TALL: f32 = 0.7;
/// From an anchor's centre to the corner of its button (a 48 × 48 button, less a little).
pub const FROM_ANCHOR: f32 = 20.0;
/// The least a menu keeps from the screen's edges.
pub const EDGE: f32 = 8.0;

/// A menu's width on a screen this wide: `min(screen − 48, 360)`, never below 0.
pub fn width(screen_width: f32) -> f32 {
    (screen_width - SIDES).min(MOST_WIDE).max(0.0)
}

/// The screen a menu opens on, in logical pixels: its size, the status bar's height (`top`) and what's hidden at the
/// bottom (the gesture bar, or the keyboard while it's up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// The screen's width.
    pub width: f32,
    /// The screen's height.
    pub height: f32,
    /// The status bar's height.
    pub top: f32,
    /// The gesture bar's height, or the keyboard's while it's up.
    pub bottom: f32,
}

/// Where a menu's card is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

impl Screen {
    fn room(&self) -> f32 {
        (self.height - self.top - self.bottom).max(0.0)
    }

    /// How tall a menu with rows `wanted` tall is: no taller than 70% of the screen, nor than what's left above the
    /// keyboard less 16.
    pub fn height(&self, wanted: f32) -> f32 {
        let most = (self.height * MOST_TALL).min(self.room() - 16.0).max(0.0);
        wanted.min(most).max(0.0)
    }

    /// A centred menu (sort, filter, +, Share, add).
    pub fn centred(&self, wanted: f32) -> Place {
        let w = width(self.width);
        let h = self.height(wanted);
        Place {
            x: (self.width - w) / 2.0,
            y: self.top + (self.room() - h) / 2.0,
            width: w,
            height: h,
        }
    }

    /// A menu anchored to the button whose centre is (`x`, `y`): its top-right corner at the button's bottom-right
    /// corner, or its bottom-right at the button's top-right when there's no room below; never off the screen.
    pub fn anchored(&self, x: f32, y: f32, wanted: f32) -> Place {
        let w = width(self.width);
        let h = self.height(wanted);
        let left = (x + FROM_ANCHOR - w).clamp(EDGE, (self.width - w - EDGE).max(EDGE));
        // never up into the status bar
        let below = (y + FROM_ANCHOR).max(self.top);
        let top = if below + h <= self.height - self.bottom - EDGE {
            below
        } else {
            (y - FROM_ANCHOR - h).max(self.top + EDGE)
        };
        Place {
            x: left,
            y: top,
            width: w,
            height: h,
        }
    }
}

/// Makes, for the app's window type, the menus Rust opens (drawn by `PlentyWindow` over every screen):
/// - `open_centred(&window, title, items, then)`: a +, Share, add or filter menu;
/// - `open_sort(&window, groups, then)`: a sort menu (Notes' Sort by and Show as, with ticks), centred;
/// - `open_anchored(&window, x, y, items, then)`: a row's own ⋮, its button's centre at (`x`, `y`) in the window;
/// - `close_menu(&window)`: cancels the one open;
/// - `set_blur(&window, on)`: the blur behind, or a plain dim when it's too slow on a phone.
///
/// `then` gets the row picked (its place in the list given), or `None` when the menu was cancelled (Cancel, a tap
/// outside, Back, or another menu opened over it). The app's `.slint` exports `PlentyMenuHost` and `PlentyBackdrop`
/// beside `PlentyTheme`. Menus drawn by the app itself (`Menu { … }` in its `.slint`) need none of this.
///
/// ```ignore
/// slint::include_modules!();
/// plenty_ui::menu_glue!(NotesWindow);
/// open_sort(&win, sort_groups(), move |picked| if let Some(i) = picked { sort_by(i) });
/// ```
#[macro_export]
macro_rules! menu_glue {
    ($window:ty) => {
        thread_local! {
            static PLENTY_MENU_THEN: std::cell::RefCell<Option<Box<dyn FnOnce(Option<usize>)>>> =
                const { std::cell::RefCell::new(None) };
        }

        #[allow(dead_code)]
        fn plenty_menu_open(
            w: &$window,
            place: MenuPlace,
            title: &str,
            items: Vec<MenuItem>,
            groups: Vec<GroupedItem>,
            at: (f32, f32),
            then: Box<dyn FnOnce(Option<usize>)>,
        ) {
            use slint::ComponentHandle;
            // a menu already open is cancelled first
            if let Some(old) = PLENTY_MENU_THEN.with(|t| t.borrow_mut().take()) {
                old(None);
            }
            let g = w.global::<PlentyMenuHost>();
            g.on_picked(|i| {
                if let Some(then) = PLENTY_MENU_THEN.with(|t| t.borrow_mut().take()) {
                    then(usize::try_from(i).ok());
                }
            });
            g.set_place(place);
            g.set_title(title.into());
            g.set_items(slint::ModelRc::new(slint::VecModel::from(items)));
            g.set_groups(slint::ModelRc::new(slint::VecModel::from(groups)));
            g.set_anchor_x(at.0);
            g.set_anchor_y(at.1);
            g.set_cancel_label($crate::words::word("cancel").into());
            PLENTY_MENU_THEN.with(|t| *t.borrow_mut() = Some(then));
            g.set_open(true);
        }

        /// Opens a centred menu (+, Share, add, filter); `then` gets the row picked, or `None`.
        #[allow(dead_code)]
        pub(crate) fn open_centred(
            w: &$window,
            title: &str,
            items: Vec<MenuItem>,
            then: impl FnOnce(Option<usize>) + 'static,
        ) {
            plenty_menu_open(
                w,
                MenuPlace::Centred,
                title,
                items,
                Vec::new(),
                (0.0, 0.0),
                Box::new(then),
            );
        }

        /// Opens a sort menu in groups (with ticks), centred; `then` gets the row's place in `groups`, or `None`.
        #[allow(dead_code)]
        pub(crate) fn open_sort(
            w: &$window,
            groups: Vec<GroupedItem>,
            then: impl FnOnce(Option<usize>) + 'static,
        ) {
            plenty_menu_open(
                w,
                MenuPlace::Centred,
                "",
                Vec::new(),
                groups,
                (0.0, 0.0),
                Box::new(then),
            );
        }

        /// Opens a menu anchored to the button whose centre is (`x`, `y`) in the window (a row's own ⋮).
        #[allow(dead_code)]
        pub(crate) fn open_anchored(
            w: &$window,
            x: f32,
            y: f32,
            items: Vec<MenuItem>,
            then: impl FnOnce(Option<usize>) + 'static,
        ) {
            plenty_menu_open(
                w,
                MenuPlace::Anchored,
                "",
                items,
                Vec::new(),
                (x, y),
                Box::new(then),
            );
        }

        /// Cancels the menu Rust opened, if one is open.
        #[allow(dead_code)]
        pub(crate) fn close_menu(w: &$window) {
            use slint::ComponentHandle;
            let g = w.global::<PlentyMenuHost>();
            if g.get_open() {
                g.invoke_close_with(-1);
            }
        }

        /// The blur behind menus and dialogs (`true`), or a plain 40% dim (`false`).
        #[allow(dead_code)]
        pub(crate) fn set_blur(w: &$window, on: bool) {
            use slint::ComponentHandle;
            w.global::<PlentyBackdrop>().set_blurred(on);
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: Screen = Screen {
        width: 360.0,
        height: 760.0,
        top: 24.0,
        bottom: 48.0,
    };

    #[test]
    fn a_menu_is_never_wider_than_360_nor_the_screen_less_48() {
        for w in [
            0.0, 20.0, 48.0, 200.0, 320.0, 360.0, 393.0, 411.0, 600.0, 1280.0,
        ] {
            let m = width(w);
            assert!(m <= MOST_WIDE, "{w}: {m}");
            assert!(m <= (w - SIDES).max(0.0), "{w}: {m}");
            assert!(m >= 0.0);
        }
        assert_eq!(width(360.0), 312.0, "the Pixel 3a, upright");
        assert_eq!(width(800.0), 360.0);
    }

    #[test]
    fn a_centred_menu_sits_in_the_middle_of_what_is_left() {
        let p = PHONE.centred(300.0);
        assert_eq!(p.x + p.width / 2.0, 180.0);
        let middle = PHONE.top + (PHONE.height - PHONE.top - PHONE.bottom) / 2.0;
        assert!((p.y + p.height / 2.0 - middle).abs() < 0.01);
        assert_eq!(p.height, 300.0);
    }

    #[test]
    fn a_long_menu_stops_at_70_percent_and_scrolls() {
        let p = PHONE.centred(5000.0);
        assert!((p.height - 760.0 * MOST_TALL).abs() < 0.01);
        // with the keyboard up, what's left above it wins
        let typing = Screen {
            bottom: 400.0,
            ..PHONE
        };
        let p = typing.centred(5000.0);
        assert_eq!(p.height, 760.0 - 24.0 - 400.0 - 16.0);
        assert!(p.y >= typing.top);
        assert!(p.y + p.height <= typing.height - typing.bottom);
    }

    #[test]
    fn an_anchored_menu_hangs_from_its_buttons_corner() {
        // the top bar's ⋮ at the right
        let p = PHONE.anchored(336.0, 52.0, 200.0);
        assert_eq!(
            p.x + p.width,
            336.0 + FROM_ANCHOR - (336.0 + FROM_ANCHOR - 352.0).max(0.0)
        );
        assert!(p.x + p.width <= PHONE.width - EDGE);
        assert_eq!(p.y, 52.0 + FROM_ANCHOR);
        // a row's ⋮ in the middle of the screen: its corner exactly
        let p = PHONE.anchored(300.0, 300.0, 200.0);
        assert_eq!(p.x + p.width, 320.0);
        assert_eq!(p.y, 320.0);
    }

    #[test]
    fn an_anchored_menu_near_the_bottom_opens_above_its_button() {
        let p = PHONE.anchored(300.0, 650.0, 200.0);
        assert_eq!(p.y + p.height, 650.0 - FROM_ANCHOR);
    }

    #[test]
    fn an_anchored_menu_never_leaves_the_screen() {
        for (x, y) in [(0.0, 0.0), (10.0, 700.0), (360.0, 760.0), (180.0, 380.0)] {
            let p = PHONE.anchored(x, y, 400.0);
            assert!(
                p.x >= EDGE && p.x + p.width <= PHONE.width - EDGE + 0.01,
                "{x},{y}: {p:?}"
            );
            assert!(p.y >= PHONE.top, "{x},{y}: {p:?}");
        }
    }
}
