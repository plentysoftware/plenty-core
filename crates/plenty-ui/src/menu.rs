//! The one menu (Plenty Core 0.34.0, plan 2.1; Declan, 19 Dec: "in the centre of the screen, with a light blur over
//! what's behind", "Cancel in the bottom-right corner of the menu and tap-outside to close", and "top-right only when
//! the thing tapped is up there").
//!
//! - Sort, filter, +, Share and add menus open **centred**: [`width`] wide, as tall as their rows up to 70% of the
//!   screen, in the middle of what the status bar and the keyboard leave, the blurred backdrop behind, Cancel at the
//!   bottom right.
//! - **Plenty Core 0.34.1: every menu is the one centred menu** (the Standard 4.7.0 §6.6; Declan, 21 Dec: "there's
//!   no corner or anchored menus … keep kind of the same menu regardless of where you click"): the top bar's ⋮, a
//!   row's own ⋮ and a hold on a row open centred too, with the backdrop and Cancel. `open_anchored` and
//!   [`Screen::anchored`] are kept so apps still compile; the piece no longer draws at the anchor.
//! - **Plenty Core 0.34.8: every menu and dialog is one width** (Declan's feedback 1 and 15, the Standard 5.0.0 §0c
//!   B8; it was as wide as its longest choice, look-book answer 12, now reversed): [`width`], the screen less 24 each
//!   side (312 on a 360 phone), at most 400, centred, never edge to edge. `roomy` (the share menu, feedback 3) gives
//!   72-high rows with a faint line between them.
//! - A pick-one list (sort, filter, a setting's value, the quick chooser) shows the family's choice circle on every
//!   row, filled on the current one; rows may have an icon before the name (the quick chooser).
//! - A tap outside cancels it; Back does too.
//!
//! The Slint piece is `Menu` (`ui/pieces/menus.slint`), which an app can put on a screen itself. Rust opens one with
//! [`crate::menu_glue!`]'s `open_centred`, `open_sort`, `open_hold`, `open_quick` and `open_anchored`; `PlentyWindow`
//! draws it over everything. The functions here are the piece's geometry, written once more in Rust so it's tested:
//! the Slint copies them.
//!
//! ```
//! use plenty_ui::menu::{width, Screen};
//! assert_eq!(width(411.0), 363.0);
//! assert_eq!(width(360.0), 312.0);
//! assert_eq!(width(900.0), 400.0);
//! let s = Screen { width: 360.0, height: 760.0, top: 24.0, bottom: 48.0 };
//! let r = s.centred(200.0);
//! assert_eq!(r.x + r.width / 2.0, 180.0);
//! ```

/// The widest a menu or dialog gets (400 since Plenty Core 0.34.8; it was 360).
pub const MOST_WIDE: f32 = 400.0;
/// What a menu leaves at the sides together (24 each side).
pub const SIDES: f32 = 48.0;
/// The most of the screen's height a menu takes before its rows scroll.
pub const MOST_TALL: f32 = 0.7;
/// From an anchor's centre to the corner of its button (a 48 × 48 button, less a little).
pub const FROM_ANCHOR: f32 = 20.0;
/// The least a menu keeps from the screen's edges.
pub const EDGE: f32 = 8.0;

/// Every menu's and dialog's width on a screen this wide: `min(screen − 48, 400)`, never below 0.
pub fn width(screen_width: f32) -> f32 {
    (screen_width - SIDES).clamp(0.0, MOST_WIDE)
}

/// A menu's width for rows whose widest wants `wanted`: since Plenty Core 0.34.8 always [`width`], whatever its rows
/// want (one width for every menu and dialog: Declan's feedback 1 and 15; 0.34.1 to 0.34.7 made it only as wide as
/// its longest choice). Kept so apps still compile.
///
/// ```
/// assert_eq!(plenty_ui::menu::width_for(360.0, 150.0), 312.0);
/// assert_eq!(plenty_ui::menu::width_for(360.0, 900.0), 312.0);
/// ```
pub fn width_for(screen_width: f32, _wanted: f32) -> f32 {
    width(screen_width)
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
/// - `open_hold(&window, title, items, then)`: a held row's menu, titled with the row's name (the same choices in the
///   same order as the row's ⋮);
/// - `open_quick(&window, title, items, icons, then)`: a quick chooser (where a call's sound goes): a pick-one list
///   with an icon before each name, the ticked row the one in use; a tap switches at once and closes;
/// - `open_anchored(&window, x, y, items, then)`: a row's own ⋮ (centred since 0.34.1; `x` and `y` are kept for
///   apps that still pass them);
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
        #[allow(clippy::too_many_arguments)]
        fn plenty_menu_open(
            w: &$window,
            place: MenuPlace,
            title: &str,
            items: Vec<MenuItem>,
            groups: Vec<GroupedItem>,
            icons: Vec<slint::Image>,
            pick: bool,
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
            // no word alone on a row's last line (Plenty Core 0.34.8, the Standard 5.0.0 §0c B12)
            use $crate::words::no_lone_word;
            let items: Vec<MenuItem> = items
                .into_iter()
                .map(|mut i| {
                    i.title = no_lone_word(&i.title).into();
                    i.line = no_lone_word(&i.line).into();
                    i
                })
                .collect();
            let groups: Vec<GroupedItem> = groups
                .into_iter()
                .map(|mut i| {
                    i.title = no_lone_word(&i.title).into();
                    i.line = no_lone_word(&i.line).into();
                    i
                })
                .collect();
            g.set_place(place);
            g.set_title(no_lone_word(title).into());
            g.set_items(slint::ModelRc::new(slint::VecModel::from(items)));
            g.set_groups(slint::ModelRc::new(slint::VecModel::from(groups)));
            g.set_icons(slint::ModelRc::new(slint::VecModel::from(icons)));
            g.set_pick(pick);
            // every menu but the share menu has the normal rows (share_menu_glue! makes its own roomy)
            g.set_roomy(false);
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
            // a menu with a ticked row is a pick-one list (a filter, a setting's value): every row gets the circle
            let pick = items.iter().any(|i| i.ticked);
            plenty_menu_open(
                w,
                MenuPlace::Centred,
                title,
                items,
                Vec::new(),
                Vec::new(),
                pick,
                (0.0, 0.0),
                Box::new(then),
            );
        }

        /// Opens a held row's menu, titled with the row's name (the Standard 4.7.0 §6.6 pattern 2): the same choices,
        /// in the same order, as the row's ⋮; `then` gets the row picked, or `None`.
        #[allow(dead_code)]
        pub(crate) fn open_hold(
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
                Vec::new(),
                false,
                (0.0, 0.0),
                Box::new(then),
            );
        }

        /// Opens a quick chooser (the Standard 4.7.0 §6.6 pattern 7; Talk's sound chooser, DB-01): a pick-one list
        /// with `icons[i]` before row i's name (fewer icons: the rest have none), the ticked row the one in use. A
        /// tap picks and closes at once; `then` gets the row, or `None`.
        #[allow(dead_code)]
        pub(crate) fn open_quick(
            w: &$window,
            title: &str,
            items: Vec<MenuItem>,
            icons: Vec<slint::Image>,
            then: impl FnOnce(Option<usize>) + 'static,
        ) {
            plenty_menu_open(
                w,
                MenuPlace::Centred,
                title,
                items,
                Vec::new(),
                icons,
                true,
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
                Vec::new(),
                true,
                (0.0, 0.0),
                Box::new(then),
            );
        }

        /// Opens a row's own ⋮ menu. Since Plenty Core 0.34.1 it opens centred like every menu; (`x`, `y`), the ⋮'s
        /// centre in the window, is kept for apps that pass it.
        #[allow(dead_code)]
        pub(crate) fn open_anchored(
            w: &$window,
            x: f32,
            y: f32,
            items: Vec<MenuItem>,
            then: impl FnOnce(Option<usize>) + 'static,
        ) {
            let pick = items.iter().any(|i| i.ticked);
            plenty_menu_open(
                w,
                MenuPlace::Centred,
                "",
                items,
                Vec::new(),
                Vec::new(),
                pick,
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
    fn a_menu_is_never_wider_than_400_nor_the_screen_less_48() {
        for w in [
            0.0, 20.0, 48.0, 200.0, 320.0, 360.0, 393.0, 411.0, 600.0, 1280.0,
        ] {
            let m = width(w);
            assert!(m <= MOST_WIDE, "{w}: {m}");
            assert!(m <= (w - SIDES).max(0.0), "{w}: {m}");
            assert!(m >= 0.0);
        }
        assert_eq!(width(360.0), 312.0, "the Pixel 3a, upright");
        assert_eq!(width(411.0), 363.0, "a bigger phone: proportional");
        assert_eq!(width(800.0), 400.0, "capped, so it never sprawls");
    }

    #[test]
    fn every_menu_is_one_width_whatever_its_choices() {
        // Declan's feedback 1 and 15 (Plenty Core 0.34.8): four short words and a long choice, the same width
        assert_eq!(width_for(360.0, 113.0), 312.0, "four short words");
        assert_eq!(
            width_for(360.0, 2000.0),
            312.0,
            "a long choice wraps at the screen less 48"
        );
        assert_eq!(width_for(800.0, 2000.0), MOST_WIDE);
        assert_eq!(width_for(20.0, 100.0), 0.0);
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
