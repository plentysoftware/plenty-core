//! Doing something to thousands of selected things at once (Plenty Core 0.34.7): the work on a thread of its own,
//! never the screen's, with the page's message saying how far it is ("Deleting 1,240 of 2,500…") and then how many
//! went ("2,500 deleted"). Talk deleted 2,500 selected contacts one at a time on the screen's thread and closed
//! (Declan, 25 Dec 2026). Selection's bulk actions (Delete, Move to the bin, Mark read) go through [`crate::bulk_glue!`]'s `run_bulk`, and the
//! removes themselves through `plenty_shell::bulk` (chunks of 400, a failed chunk losing none of the rest).
//!
//! ```
//! use plenty_ui::bulk::{deleted, deleting};
//! assert_eq!(deleting(1240, 2500), "Deleting 1,240 of 2,500…");
//! assert_eq!(deleted(2500, 0), "2,500 deleted");
//! assert_eq!(deleted(2480, 20), "2,480 deleted. 20 couldn't be: try them again");
//! ```

use std::time::{Duration, Instant};

use crate::words::fill;

/// A count with its thousands marked ("1,240").
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The message while it goes: "Deleting 1,240 of 2,500…".
pub fn deleting(done: usize, of: usize) -> String {
    let (n, m) = (grouped(done), grouped(of.max(done)));
    fill("plenty_core_bulk_deleting", &[&n, &m])
}

/// The message once it's done: "2,500 deleted", or with how many couldn't be.
pub fn deleted(done: usize, failed: usize) -> String {
    if failed == 0 {
        return fill("plenty_core_bulk_deleted", &[&grouped(done)]);
    }
    let (n, f) = (grouped(done), grouped(failed));
    fill("plenty_core_bulk_deleted_some", &[&n, &f])
}

/// How often the message changes while it goes, at most.
pub const EVERY: Duration = Duration::from_millis(150);

/// Runs selection's bulk actions off the screen's thread for the app's window type (see [`crate::bulk`]):
/// `run_bulk(&window, work, progress, finished)` runs `work` on a thread of its own. `work` gets a `tell(done, of)`
/// to call as it goes (after each chunk); `progress(&window, done, of)` then runs on the screen's thread, at most
/// every [`EVERY`] (and always for the last). When `work` gives back (done, failed), `finished(&window, done,
/// failed)` runs on the screen's thread.
///
/// ```ignore
/// plenty_ui::bulk_glue!(TalkWindow);
/// let work = move |tell: &mut dyn FnMut(usize, usize)| {
///     let gone = plenty_shell::bulk::remove_contacts(phone, &ids, tell);
///     (gone.done, gone.failed.len())
/// };
/// run_bulk(&win, work, |w, n, of| w.set_message(deleting(n, of).into()), |w, n, f| w.set_message(deleted(n, f).into()));
/// ```
#[macro_export]
macro_rules! bulk_glue {
    ($window:ty) => {
        /// Runs `work` on a thread of its own, telling the screen how it goes, then that it's done.
        #[allow(dead_code)]
        pub(crate) fn run_bulk(
            w: &$window,
            work: impl FnOnce(&mut dyn FnMut(usize, usize)) -> (usize, usize) + Send + 'static,
            progress: impl Fn(&$window, usize, usize) + Send + Sync + 'static,
            finished: impl FnOnce(&$window, usize, usize) + Send + 'static,
        ) {
            use slint::ComponentHandle;
            let weak = w.as_weak();
            let progress = std::sync::Arc::new(progress);
            std::thread::spawn(move || {
                let mut last: Option<std::time::Instant> = None;
                let step = weak.clone();
                let mut tell = |done: usize, of: usize| {
                    let now = std::time::Instant::now();
                    if !$crate::bulk::due(last, now, done >= of) {
                        return;
                    }
                    last = Some(now);
                    let p = std::sync::Arc::clone(&progress);
                    let _ = step.upgrade_in_event_loop(move |w| p(&w, done, of));
                };
                let (done, failed) = work(&mut tell);
                let _ = weak.upgrade_in_event_loop(move |w| finished(&w, done, failed));
            });
        }
    };
}

/// Whether to tell the screen now: the first time, the last, and then at most every [`EVERY`].
pub fn due(last: Option<Instant>, now: Instant, last_one: bool) -> bool {
    match last {
        None => true,
        Some(at) => last_one || now.saturating_duration_since(at) >= EVERY,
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
    fn the_counts_read_as_words() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(3000), "3,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(deleting(400, 3000), "Deleting 400 of 3,000…");
        assert_eq!(deleted(3000, 0), "3,000 deleted");
    }

    #[test]
    fn the_message_changes_at_most_every_150_ms() {
        let t = Instant::now();
        assert!(due(None, t, false));
        assert!(!due(Some(t), t + Duration::from_millis(40), false));
        assert!(due(Some(t), t + Duration::from_millis(40), true));
        assert!(due(Some(t), t + EVERY, false));
    }
}
