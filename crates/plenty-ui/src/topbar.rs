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
}
