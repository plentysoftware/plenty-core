//! Clearing the clipboard after copying something sensitive (`plenty_clipboard_clear_ms`, 1 minute to start; Wallet,
//! Code Scanner, Notes). The app copies with the shell's `files::copy_sensitive` (marked sensitive, so Android's own
//! preview doesn't show it) and starts a [`ClipTimer`]; when it's due, the shell's `files::clear_copied` clears it,
//! but only if what's there is still what the app copied.
//!
//! ```
//! use plenty_privacy::clipboard::ClipTimer;
//! let mut t = ClipTimer::new(60_000);
//! t.copied(1_000);
//! assert!(!t.due(30_000));
//! assert!(t.due(61_000));
//! t.cleared();
//! assert!(!t.due(1_000_000));
//! ```

/// The choices offered (ms): never, 30 seconds, 1 minute, 2 minutes, 5 minutes.
pub const CHOICES: [i64; 5] = [0, 30_000, 60_000, 120_000, 300_000];

/// When to clear the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipTimer {
    after_ms: i64,
    copied_at: Option<i64>,
}

impl ClipTimer {
    /// A timer that clears `after_ms` after a copy (0: never).
    pub fn new(after_ms: i64) -> ClipTimer {
        ClipTimer {
            after_ms: after_ms.max(0),
            copied_at: None,
        }
    }

    /// Something sensitive was copied at `now_ms`: the wait starts again.
    pub fn copied(&mut self, now_ms: i64) {
        if self.after_ms > 0 {
            self.copied_at = Some(now_ms);
        }
    }

    /// Whether it's time to clear (a clock that went backwards counts as due, so nothing lingers).
    pub fn due(&self, now_ms: i64) -> bool {
        match self.copied_at {
            Some(at) => now_ms < at || now_ms - at >= self.after_ms,
            None => false,
        }
    }

    /// How long until it's due (ms), or None when nothing waits.
    ///
    /// ```
    /// let mut t = plenty_privacy::clipboard::ClipTimer::new(60_000);
    /// assert_eq!(t.left(0), None);
    /// t.copied(0);
    /// assert_eq!(t.left(45_000), Some(15_000));
    /// ```
    pub fn left(&self, now_ms: i64) -> Option<i64> {
        let at = self.copied_at?;
        Some((at + self.after_ms - now_ms).clamp(0, self.after_ms))
    }

    /// The clipboard was cleared (or the person copied something else): nothing waits.
    pub fn cleared(&mut self) {
        self.copied_at = None;
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn never_means_never() {
        let mut t = ClipTimer::new(0);
        t.copied(5);
        assert!(!t.due(i64::MAX));
        assert_eq!(t.left(5), None);
    }

    #[test]
    fn a_clock_going_back_clears() {
        let mut t = ClipTimer::new(60_000);
        t.copied(100_000);
        assert!(t.due(50_000));
    }
}
