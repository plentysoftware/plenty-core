//! The Back rule (Plenty Core 0.34.7; Talk's loop on the Pixel 9a, 25 Dec 2026: Back from a conversation's details
//! opened the conversation, whose Back opened the details again, and the app could never be left): **Back only
//! ever goes up a page, never down**, and **opening a page that's already open below goes back to it** in place of
//! stacking a copy. An app's own pages keep their stack in a [`Stack`] (Settings' `shared::Nav` does); the screens
//! walk presses Back from the deepest page it reached until the app closes, and fails when a page comes twice.
//!
//! ```
//! use plenty_ui::pages::Stack;
//! let mut s: Stack = Stack::default();
//! s.open("chats");
//! s.open("chat:ann");
//! s.open("details:ann");
//! s.open("chat:ann"); // the conversation again, from its details: back to it, not a copy
//! assert_eq!(s.pages(), ["chats", "chat:ann"]);
//! assert_eq!(s.back(), Some("chats".to_string()));
//! assert_eq!(s.back(), None, "Back on the first page leaves the app");
//! ```

/// Opens `page` on `stack`: back to it when it's already there (everything above it closes), else on top.
pub fn open<T: PartialEq>(stack: &mut Vec<T>, page: T) {
    match stack.iter().position(|p| *p == page) {
        Some(at) => stack.truncate(at + 1),
        None => stack.push(page),
    }
}

/// An app's pages, first page at the bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stack<T: PartialEq = String> {
    pages: Vec<T>,
}

impl<T: PartialEq> Default for Stack<T> {
    fn default() -> Self {
        Stack { pages: Vec::new() }
    }
}

impl<T: PartialEq> Stack<T> {
    /// Opens a page: back to it if it's open already, else on top.
    pub fn open(&mut self, page: impl Into<T>) {
        open(&mut self.pages, page.into());
    }

    /// Back: the page on top closes. The page now on top, or `None` when the first page closed (Back leaves the
    /// app). Never opens anything.
    pub fn back(&mut self) -> Option<T>
    where
        T: Clone,
    {
        self.pages.pop();
        self.pages.last().cloned()
    }

    /// The page on top.
    pub fn top(&self) -> Option<&T> {
        self.pages.last()
    }

    /// Every page open, first at the bottom.
    pub fn pages(&self) -> &[T] {
        &self.pages
    }

    /// How many pages are open.
    pub fn depth(&self) -> usize {
        self.pages.len()
    }

    /// Back to the first page (a tab tapped).
    pub fn to_first(&mut self) {
        self.pages.truncate(1);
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
    fn a_page_is_never_stacked_twice() {
        let mut s: Stack = Stack::default();
        for p in ["calls", "card:ann", "chat:ann", "details:ann", "card:ann"] {
            s.open(p);
        }
        assert_eq!(s.pages(), ["calls", "card:ann"]);
        assert_eq!(s.depth(), 2);
    }

    #[test]
    fn back_only_goes_up_and_then_leaves() {
        let mut s: Stack = Stack::default();
        s.open("calls");
        s.open("card:ann");
        s.open("chat:ann");
        let mut seen = Vec::new();
        while let Some(p) = s.back() {
            assert!(!seen.contains(&p), "{p} came twice");
            seen.push(p);
        }
        assert_eq!(seen, ["card:ann", "calls"]);
        assert_eq!(s.depth(), 0);
        assert_eq!(s.back(), None);
    }

    #[test]
    fn the_same_page_opened_again_stays_one() {
        let mut v = vec![1, 2];
        open(&mut v, 2);
        assert_eq!(v, [1, 2]);
        open(&mut v, 3);
        assert_eq!(v, [1, 2, 3]);
        let mut s: Stack = Stack::default();
        s.open("a");
        s.open("b");
        s.to_first();
        assert_eq!(s.top().map(String::as_str), Some("a"));
    }
}
