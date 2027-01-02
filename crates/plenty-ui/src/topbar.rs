//! The top bar's actions (Plenty Core 0.34.0, plan 2.2; decision 9). Declan, 19 Dec: "Pick one order for top-bar
//! actions and use it in every app", and "one action needs no menu: show a refresh icon instead".
//!
//! The order is search, refresh, filter, sort, the app's own (in the order given), ⋮, the Settings cog. `TopBar` draws
//! its `actions` in that order whatever order they come in; [`arrange`] does the same in Rust and also folds a ⋮
//! that would hold one item into that item's own icon, for screens whose actions change as the app runs.
//!
//! ```
//! use plenty_ui::topbar::{arrange, Action, Kind};
//! let (bar, more) = arrange(
//!     vec![Action::new(Kind::Sort, "sort", "", "Sort"), Action::new(Kind::Refresh, "refresh", "", "Check now")],
//!     vec![Action::new(Kind::Own, "clear", "bin", "Clear history")],
//! );
//! let ids: Vec<&str> = bar.iter().map(|a| a.id.as_str()).collect();
//! assert_eq!(ids, ["refresh", "sort", "clear"]);
//! assert!(more.is_empty());
//! ```

/// How far the list under a main screen's big title must scroll before the title folds into the bar (Plenty Core
/// 0.35.5, from Talk 0.25.8), in px; `TopBar`'s `large` title does the same in Slint.
pub const FOLD_AT: f32 = 72.0;
/// How near the top it must come back before the title unfolds: far enough from [`FOLD_AT`] that the bar's own change
/// of height, which moves the list under it, can't fold and unfold it again and again (one point at 24px did).
pub const UNFOLD_AT: f32 = 4.0;

/// Whether the big title is folded, from how far the list has scrolled (`scrolled`, px) and whether it was.
///
/// ```
/// use plenty_ui::topbar::title_folded;
/// assert!(!title_folded(false, 40.0));
/// assert!(title_folded(false, 72.0));
/// assert!(title_folded(true, 40.0), "stays folded until back near the top");
/// assert!(!title_folded(true, 4.0));
/// ```
pub fn title_folded(was: bool, scrolled: f32) -> bool {
    if was {
        scrolled > UNFOLD_AT
    } else {
        scrolled >= FOLD_AT
    }
}

/// What a top-bar action is, in the family order (`BarKind` in Slint, the same order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Search (the magnifier).
    Search,
    /// Check again (refresh; a spinner while it checks).
    Refresh,
    /// Filter.
    Filter,
    /// Sort.
    Sort,
    /// The app's own, in the order given.
    Own,
    /// The ⋮ menu.
    More,
    /// The Settings cog, always last.
    Settings,
}

impl Kind {
    /// Every kind, in the family order.
    pub const ORDER: [Kind; 7] = [
        Kind::Search,
        Kind::Refresh,
        Kind::Filter,
        Kind::Sort,
        Kind::Own,
        Kind::More,
        Kind::Settings,
    ];

    /// The kind's own icon (Core's `ui/icons/`), used when an action gives none.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Search => "search",
            Kind::Refresh => "again",
            Kind::Filter => "filter",
            Kind::Sort => "sort",
            Kind::Own | Kind::More => "more",
            Kind::Settings => "gear",
        }
    }
}

/// One action, or one row of the ⋮ menu: its kind, the id the app hears, its icon's name (`""`: the kind's own;
/// a ⋮ row's icon is what it's drawn with if it ends up alone) and what a screen reader says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    /// What it is.
    pub kind: Kind,
    /// What the app hears when it's tapped.
    pub id: String,
    /// Its icon's name, or `""` for the kind's own.
    pub icon: String,
    /// What a screen reader says (and the ⋮ row's words).
    pub label: String,
}

impl Action {
    /// An action.
    pub fn new(kind: Kind, id: &str, icon: &str, label: &str) -> Self {
        Self {
            kind,
            id: id.into(),
            icon: icon.into(),
            label: label.into(),
        }
    }

    /// Its icon's name: its own, or its kind's.
    pub fn icon_name(&self) -> &str {
        if self.icon.is_empty() {
            self.kind.icon()
        } else {
            &self.icon
        }
    }
}

/// The bar's actions in the family order, and the ⋮ menu's rows. A ⋮ with one row becomes that row as an action of
/// the app's own (after the others, where the ⋮ would have been); a ⋮ with none isn't drawn. Actions of kind `More`
/// are dropped: the ⋮ is made from `more`. Actions of one kind keep the order they came in.
pub fn arrange(actions: Vec<Action>, more: Vec<Action>) -> (Vec<Action>, Vec<Action>) {
    let mut bar: Vec<Action> = actions
        .into_iter()
        .filter(|a| a.kind != Kind::More)
        .collect();
    let more = if more.len() == 1 {
        bar.extend(more.into_iter().map(|a| Action {
            kind: Kind::Own,
            ..a
        }));
        Vec::new()
    } else {
        more
    };
    // a stable sort: the app's own keep the order given
    bar.sort_by_key(|a| a.kind);
    (bar, more)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(kind: Kind, id: &str) -> Action {
        Action::new(kind, id, "", id)
    }

    fn ids(v: &[Action]) -> Vec<&str> {
        v.iter().map(|a| a.id.as_str()).collect()
    }

    #[test]
    fn every_order_comes_out_in_the_family_order() {
        let kinds = [
            Kind::Settings,
            Kind::Own,
            Kind::Sort,
            Kind::Filter,
            Kind::Refresh,
            Kind::Search,
        ];
        // every rotation and its reverse, and every pair swapped
        for start in 0..kinds.len() {
            for reverse in [false, true] {
                let mut given: Vec<Kind> = kinds
                    .iter()
                    .cycle()
                    .skip(start)
                    .take(kinds.len())
                    .copied()
                    .collect();
                if reverse {
                    given.reverse();
                }
                let (bar, _) = arrange(
                    given.iter().map(|k| a(*k, &format!("{k:?}"))).collect(),
                    vec![],
                );
                let got: Vec<Kind> = bar.iter().map(|x| x.kind).collect();
                let want: Vec<Kind> = Kind::ORDER
                    .iter()
                    .copied()
                    .filter(|k| *k != Kind::More)
                    .collect();
                assert_eq!(got, want, "from {given:?}");
            }
        }
        for i in 0..kinds.len() {
            for j in 0..kinds.len() {
                let mut given = kinds.to_vec();
                given.swap(i, j);
                let (bar, _) = arrange(given.iter().map(|k| a(*k, "x")).collect(), vec![]);
                assert!(bar
                    .windows(2)
                    .all(|w| w.first().map(|x| x.kind) <= w.last().map(|x| x.kind)));
            }
        }
    }

    #[test]
    fn the_apps_own_keep_their_order() {
        let (bar, _) = arrange(
            vec![
                a(Kind::Own, "pin"),
                a(Kind::Settings, "settings"),
                a(Kind::Own, "colour"),
                a(Kind::Search, "search"),
                a(Kind::Own, "archive"),
            ],
            vec![],
        );
        assert_eq!(
            ids(&bar),
            ["search", "pin", "colour", "archive", "settings"]
        );
    }

    #[test]
    fn a_menu_of_one_is_its_own_icon_where_the_menu_was() {
        // News' Today: the ⋮ held only "Check now"
        let (bar, more) = arrange(
            vec![a(Kind::Settings, "settings"), a(Kind::Own, "read")],
            vec![Action::new(Kind::Own, "check", "again", "Check now")],
        );
        assert_eq!(ids(&bar), ["read", "check", "settings"]);
        assert!(more.is_empty());
        assert_eq!(bar.get(1).map(|x| x.icon_name()), Some("again"));
    }

    #[test]
    fn a_menu_of_two_or_none_stays_as_it_is() {
        let two = vec![a(Kind::Own, "rename"), a(Kind::Own, "delete")];
        let (bar, more) = arrange(vec![a(Kind::Sort, "sort")], two.clone());
        assert_eq!(ids(&bar), ["sort"]);
        assert_eq!(more, two);
        let (bar, more) = arrange(vec![a(Kind::Sort, "sort")], vec![]);
        assert_eq!(ids(&bar), ["sort"]);
        assert!(more.is_empty());
    }

    #[test]
    fn a_more_action_is_never_drawn_twice() {
        let (bar, more) = arrange(
            vec![a(Kind::More, "more"), a(Kind::Refresh, "refresh")],
            vec![a(Kind::Own, "one"), a(Kind::Own, "two")],
        );
        assert_eq!(ids(&bar), ["refresh"]);
        assert_eq!(ids(&more), ["one", "two"]);
    }

    #[test]
    fn each_kind_has_an_icon_core_carries() {
        for k in Kind::ORDER {
            assert!(crate::icons::svg(k.icon()).is_some(), "{k:?}: {}", k.icon());
        }
        assert_eq!(Action::new(Kind::Own, "x", "pin", "Pin").icon_name(), "pin");
    }

    /// A slow drag from the top to `to` and back, one pixel a frame, where folding the title makes the bar `bar` px
    /// shorter, so the same content reads as that much less scrolled (the feedback that made it jitter). Each frame
    /// settles for at most 10 rounds; the count is how often the title changed (Talk 0.25.8's test).
    fn drag(rule: &dyn Fn(bool, f32) -> bool, bar: f32, to: i32) -> usize {
        let mut folded = false;
        let mut changes = 0;
        let frame = |finger: f32, folded: &mut bool, changes: &mut usize| {
            for _ in 0..10 {
                let seen = finger - if *folded { bar } else { 0.0 };
                let next = rule(*folded, seen.max(0.0));
                if next == *folded {
                    break;
                }
                *folded = next;
                *changes += 1;
            }
        };
        for f in (0..=to).chain((0..=to).rev()) {
            frame(f as f32, &mut folded, &mut changes);
        }
        changes
    }

    #[test]
    fn the_big_title_folds_once_and_unfolds_once() {
        // 0.35.4's rule (folded from 24px) with a 40px bar: it flips back and forth many times around the point
        let old = |_: bool, s: f32| s >= 24.0;
        assert!(drag(&old, 40.0, 120) > 4, "0.35.4's jitter, for the record");
        // now: once down, once back up, for any bar change up to 60px
        for bar in [0.0, 24.0, 40.0, 60.0] {
            assert_eq!(drag(&title_folded, bar, 200), 2, "bar {bar}");
        }
        // a drag that never gets far enough never folds it
        assert_eq!(drag(&title_folded, 40.0, 60), 0);
    }

    #[test]
    fn the_slint_bar_folds_at_the_same_points() {
        let bars = include_str!("../ui/pieces/bars.slint");
        assert!(bars.contains("root.scrolled > 4px : root.scrolled >= 72px"));
        assert!(title_folded(false, FOLD_AT) && !title_folded(true, UNFOLD_AT));
    }
}
