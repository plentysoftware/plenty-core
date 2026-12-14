//! Arranging cards by hand (`ArrangeGrid` in `ui/plenty.slint`; Plenty To Do's lists first, then Notes, Recipes and
//! Wallet): the order maths behind holding a card, dragging it and Move earlier / Move later, which cards are
//! selected, how many columns fit, and what a screen reader hears.
//!
//! The grid never changes the order itself while a card is dragged: it only shows where it would land. When the card
//! is let go it calls `moved(from, to)` once, and the app moves it with [`move_item`] (or [`move_in_view`] when a
//! search or a chip shows only some of them), saves the order and gives the grid its new cards.
//!
//! Cards are kept in groups (pinned ones first): a card only ever moves among its own group, so pinned cards stay on
//! top. [`step`] and [`allowed`] follow that rule; the grid does too.
//!
//! ```
//! use plenty_ui::arrange::{move_item, step, Step};
//! let mut lists = vec!["House", "Errands", "Garden"];
//! assert!(move_item(&mut lists, 2, 0));
//! assert_eq!(lists, ["Garden", "House", "Errands"]);
//! // pinned (group 0) first: Errands can't move above the pinned House
//! assert_eq!(step(&[0, 1, 1], 1, Step::Earlier), None);
//! assert_eq!(step(&[0, 1, 1], 1, Step::Later), Some(2));
//! ```

use crate::words::{fill, word};

/// Moves the item at `from` to `to` (the others close up and make room). False, with nothing changed, when either is
/// past the end or they're the same.
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let it = items.remove(from);
    items.insert(to, it);
    true
}

/// Moves a card when the grid shows only some of them (a search, a chip): `view` is what the grid shows, in order;
/// `from` and `to` are places in it. The card is put just before (moving earlier) or just after (moving later) the
/// card it was dropped on, in the whole `order`. False, with nothing changed, if a place or a card can't be found.
///
/// ```
/// use plenty_ui::arrange::move_in_view;
/// let mut order = vec!["a", "b", "c", "d", "e"];
/// // the search shows b, d and e: d is dropped on b
/// assert!(move_in_view(&mut order, &["b", "d", "e"], 1, 0));
/// assert_eq!(order, ["a", "d", "b", "c", "e"]);
/// ```
pub fn move_in_view<T: PartialEq + Clone>(
    order: &mut Vec<T>,
    view: &[T],
    from: usize,
    to: usize,
) -> bool {
    let (Some(moving), Some(onto)) = (view.get(from), view.get(to)) else {
        return false;
    };
    if from == to {
        return false;
    }
    let Some(at) = order.iter().position(|x| x == moving) else {
        return false;
    };
    if !order.iter().any(|x| x == onto) {
        return false;
    }
    let it = order.remove(at);
    let Some(target) = order.iter().position(|x| x == onto) else {
        order.insert(at, it);
        return false;
    };
    let place = if to < from { target } else { target + 1 };
    order.insert(place.min(order.len()), it);
    true
}

/// Which way Move earlier and Move later go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// One place towards the start.
    Earlier,
    /// One place towards the end.
    Later,
}

/// May the card at `from` be dropped at `to`? Only within its own group (`groups`: each card's group, pinned ones
/// first, as the grid's cards carry it).
pub fn allowed(groups: &[i32], from: usize, to: usize) -> bool {
    matches!((groups.get(from), groups.get(to)), (Some(a), Some(b)) if a == b)
}

/// Where Move earlier or Move later takes the card at `at`, or None at the start or end of its group (the button is
/// then left out).
pub fn step(groups: &[i32], at: usize, way: Step) -> Option<usize> {
    let to = match way {
        Step::Earlier => at.checked_sub(1)?,
        Step::Later => at.checked_add(1)?,
    };
    allowed(groups, at, to).then_some(to)
}

/// Where the card shown in place `slot` comes from while the card at `from` is dragged over `to` (the others close up
/// behind it): the same sum the grid does, kept here to be tested.
pub fn shown_from(slot: usize, from: usize, to: usize) -> usize {
    if slot == to {
        from
    } else if from < to && slot >= from && slot < to {
        slot + 1
    } else if from > to && slot > to && slot <= from {
        slot - 1
    } else {
        slot
    }
}

/// How many columns of cards fit: one when the person chose one column; otherwise as many as fit at least 168 wide
/// (two on a phone, more on a tablet or sideways), at most six.
///
/// ```
/// use plenty_ui::arrange::columns;
/// assert_eq!(columns(411.0, false), 2, "a Pixel 9a upright");
/// assert_eq!(columns(915.0, false), 4, "sideways");
/// assert_eq!(columns(411.0, true), 1);
/// ```
pub fn columns(width: f32, one_column: bool) -> i32 {
    if one_column || !width.is_finite() {
        return 1;
    }
    // 168 for a card and its 12 of space, inside the page's own 12 each side
    let fit = ((width - 24.0) / 180.0).floor();
    if fit < 2.0 {
        // a very narrow screen still gets two, as the design draws them
        if width >= 300.0 {
            2
        } else {
            1
        }
    } else {
        (fit as i32).min(6)
    }
}

/// "2 of 6": a card's place, for screen readers (said after its name while arranging).
pub fn place_words(at: usize, of: usize) -> String {
    fill(
        "plenty_core_place",
        &[&(at + 1).to_string(), &of.to_string()],
    )
}

/// "Moved to 2 of 6", said after Move earlier, Move later or a drop.
pub fn moved_words(to: usize, of: usize) -> String {
    fill(
        "plenty_core_moved_to",
        &[&(to + 1).to_string(), &of.to_string()],
    )
}

/// The pin button's words: "Pin House" or "Unpin House".
pub fn pin_words(name: &str, pinned: bool) -> String {
    fill(
        if pinned {
            "plenty_core_unpin_named"
        } else {
            "plenty_core_pin_named"
        },
        &[name],
    )
}

/// The grid's own words, in the order its properties take them: Move earlier, Move later, and "Selected".
pub fn grid_words() -> (String, String, String) {
    (
        word("plenty_core_move_earlier").to_string(),
        word("plenty_core_move_later").to_string(),
        word("plenty_core_selected").to_string(),
    )
}

/// The cards selected while arranging (by the app's own ids, so they stay selected when the order or the filter
/// changes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    ids: Vec<String>,
}

impl Selection {
    /// Nothing selected.
    pub fn new() -> Selection {
        Selection::default()
    }

    /// Whether selecting is on (something is selected). The selection bar shows while it is.
    pub fn is_on(&self) -> bool {
        !self.ids.is_empty()
    }

    /// Whether this card is selected.
    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|x| x == id)
    }

    /// Selects it (a hold).
    pub fn add(&mut self, id: &str) {
        if !self.has(id) {
            self.ids.push(id.to_string());
        }
    }

    /// A tap while selecting: selected if it wasn't, otherwise not. Taking away the last one ends selecting.
    pub fn toggle(&mut self, id: &str) {
        if self.has(id) {
            self.ids.retain(|x| x != id);
        } else {
            self.ids.push(id.to_string());
        }
    }

    /// Select all (the selection bar's ⋮).
    pub fn all<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        for id in ids {
            self.add(id);
        }
    }

    /// × or Back: selecting ends.
    pub fn clear(&mut self) {
        self.ids.clear();
    }

    /// Keeps only cards that are still there (after a sync, a delete or Undo).
    pub fn keep<'a>(&mut self, present: impl IntoIterator<Item = &'a str>) {
        let present: Vec<&str> = present.into_iter().collect();
        self.ids.retain(|x| present.contains(&x.as_str()));
    }

    /// The selected ids, in the order they were picked.
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// How many are selected.
    pub fn count(&self) -> usize {
        self.ids.len()
    }

    /// What a screen reader hears for a card in any list while selecting (Wallet's stacked cards): "FreshMart
    /// Rewards, selected", or just its name when it isn't. The selection bar, its actions and its ⋮ are `SelectBar`,
    /// `BarAction` and `PlentyMenu`, for any list, not only the arranging grid.
    ///
    /// ```
    /// use plenty_ui::arrange::Selection;
    /// let mut s = Selection::new();
    /// s.add("fr");
    /// assert_eq!(s.spoken("fr", "FreshMart Rewards"), "FreshMart Rewards, selected");
    /// assert_eq!(s.spoken("hg", "Hardware gift card"), "Hardware gift card");
    /// ```
    pub fn spoken(&self, id: &str, name: &str) -> String {
        if self.has(id) {
            fill("plenty_core_named_selected", &[name])
        } else {
            name.to_string()
        }
    }

    /// "2 selected", for the selection bar.
    pub fn count_words(&self) -> String {
        fill("plenty_core_selected_count", &[&self.ids.len().to_string()])
    }

    /// The place (in `shown`, the grid's cards in order) of the one selected card, for Move earlier and Move later;
    /// -1 when none or several are selected or it isn't shown. The grid's `only-selected`.
    pub fn only(&self, shown: &[&str]) -> i32 {
        match self.ids.as_slice() {
            [one] => shown
                .iter()
                .position(|x| x == one)
                .and_then(|p| i32::try_from(p).ok())
                .unwrap_or(-1),
            _ => -1,
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn moving_one_item() {
        let mut v = vec![1, 2, 3, 4];
        assert!(move_item(&mut v, 0, 3));
        assert_eq!(v, [2, 3, 4, 1]);
        assert!(move_item(&mut v, 3, 1));
        assert_eq!(v, [2, 1, 3, 4]);
        assert!(!move_item(&mut v, 1, 1));
        assert!(!move_item(&mut v, 4, 0));
        assert!(!move_item(&mut v, 0, 9));
        assert_eq!(v, [2, 1, 3, 4]);
        let mut empty: Vec<i32> = vec![];
        assert!(!move_item(&mut empty, 0, 0));
    }

    #[test]
    fn moving_in_a_filtered_view() {
        let mut order = vec!["a", "b", "c", "d", "e"];
        // dropped later: just after the card it lands on
        assert!(move_in_view(&mut order, &["b", "d", "e"], 0, 2));
        assert_eq!(order, ["a", "c", "d", "e", "b"]);
        // the whole list as the view: the same as move_item
        let mut whole = vec!["a", "b", "c"];
        let view = whole.clone();
        assert!(move_in_view(&mut whole, &view, 0, 2));
        assert_eq!(whole, ["b", "c", "a"]);
        // out of range, the same place, or a card gone from the order: nothing changes
        let mut o = vec!["a", "b"];
        assert!(!move_in_view(&mut o, &["a", "b"], 0, 5));
        assert!(!move_in_view(&mut o, &["a", "b"], 1, 1));
        assert!(!move_in_view(&mut o, &["a", "x"], 0, 1));
        assert!(!move_in_view(&mut o, &["x", "a"], 0, 1));
        assert_eq!(o, ["a", "b"]);
    }

    #[test]
    fn groups_keep_pinned_cards_on_top() {
        let groups = [0, 0, 1, 1, 1];
        assert!(allowed(&groups, 0, 1));
        assert!(!allowed(&groups, 1, 2));
        assert!(allowed(&groups, 4, 2));
        assert!(!allowed(&groups, 4, 9));
        assert_eq!(step(&groups, 0, Step::Earlier), None);
        assert_eq!(step(&groups, 0, Step::Later), Some(1));
        assert_eq!(step(&groups, 1, Step::Later), None, "end of the pinned");
        assert_eq!(step(&groups, 2, Step::Earlier), None);
        assert_eq!(step(&groups, 4, Step::Later), None);
        assert_eq!(step(&groups, 3, Step::Earlier), Some(2));
        assert_eq!(step(&[], 0, Step::Later), None);
    }

    #[test]
    fn what_each_place_shows_while_dragging() {
        // a b c d e, b (1) dragged over d (3): a c d b e
        let shown: Vec<usize> = (0..5).map(|s| shown_from(s, 1, 3)).collect();
        assert_eq!(shown, [0, 2, 3, 1, 4]);
        // d (3) dragged over a (0): d a b c e
        let shown: Vec<usize> = (0..5).map(|s| shown_from(s, 3, 0)).collect();
        assert_eq!(shown, [3, 0, 1, 2, 4]);
        // and the grid's picture is exactly what move_item then makes
        let mut v = vec![0, 1, 2, 3, 4];
        move_item(&mut v, 3, 0);
        assert_eq!(v, [3, 0, 1, 2, 4]);
        assert_eq!(shown_from(2, 2, 2), 2);
    }

    #[test]
    fn columns_that_fit() {
        assert_eq!(columns(360.0, false), 2);
        assert_eq!(columns(320.0, false), 2);
        assert_eq!(columns(280.0, false), 1);
        assert_eq!(columns(800.0, false), 4, "a tablet upright");
        assert_eq!(columns(2000.0, false), 6);
        assert_eq!(columns(f32::NAN, false), 1);
    }

    #[test]
    fn words_for_screen_readers() {
        assert_eq!(place_words(1, 6), "2 of 6");
        assert_eq!(moved_words(0, 3), "Moved to 1 of 3");
        assert_eq!(pin_words("House", false), "Pin House");
        assert_eq!(pin_words("House", true), "Unpin House");
        let (a, b, c) = grid_words();
        assert_eq!(
            (a.as_str(), b.as_str(), c.as_str()),
            ("Move earlier", "Move later", "Selected")
        );
    }

    #[test]
    fn selecting() {
        let mut s = Selection::new();
        assert!(!s.is_on());
        s.add("house");
        s.add("house");
        assert_eq!(s.count(), 1);
        assert_eq!(s.count_words(), "1 selected");
        assert_eq!(s.only(&["errands", "house"]), 1);
        assert_eq!(s.only(&["errands"]), -1, "not shown");
        s.toggle("garden");
        assert_eq!(s.ids(), ["house", "garden"]);
        assert_eq!(s.only(&["house", "garden"]), -1, "two selected");
        s.toggle("house");
        assert_eq!(s.ids(), ["garden"]);
        s.all(["a", "garden", "b"]);
        assert_eq!(s.count_words(), "3 selected");
        s.keep(["a", "b"]);
        assert_eq!(s.ids(), ["a", "b"]);
        s.clear();
        assert!(!s.is_on());
        assert_eq!(s.only(&[]), -1);
    }
}
