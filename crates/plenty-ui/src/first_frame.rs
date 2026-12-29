//! Start work that waits until the app's first frame is on the screen (Plenty Core 0.34.4; Declan: apps start too
//! slowly). Everything an app does before its window shows delays the first frame: on a Pixel 3a, the GL driver
//! only began to load once the sample's own start checks were done. Work that the first screen doesn't need
//! (setting shortcuts, scheduling the sync job, checks, a crash note) goes to [`after_first_frame`] and runs on a
//! thread of its own once the frame is drawn.
//!
//! The window says when its first frame is drawn: [`first_frame_glue!`](crate::first_frame_glue) gives
//! `wire_first_frame(&window)`, which an app calls once after making its window. If no frame comes within
//! [`AT_MOST_MS`] (a window that never shows, a test), the work runs anyway, so nothing waits for ever.
//!
//! **Each window has its own first frame (Plenty Core 0.35.1, C-T9).** A warm start (Back, then open again) makes a new
//! window in the same process: `wire_first_frame` calls [`new_window`], so work given to [`after_first_frame`] waits for
//! that window's first frame (with its own [`AT_MOST_MS`]) instead of running at once beside it (Talk's warm first
//! frame went over 1,000 ms).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// The longest the work waits for the first frame.
pub const AT_MOST_MS: u64 = 3_000;

type Job = Box<dyn FnOnce() + Send + 'static>;

static WAITING: Mutex<Vec<Job>> = Mutex::new(Vec::new());
static DRAWN: AtomicBool = AtomicBool::new(false);
static TIMER: AtomicBool = AtomicBool::new(false);
// which window's first frame is awaited: a timer started for an earlier window gives up quietly
static WINDOW: AtomicU64 = AtomicU64::new(0);

/// A new window is made: work given to [`after_first_frame`] from now on waits for its first frame (or
/// [`AT_MOST_MS`]). `wire_first_frame` calls it; an app with a rendering notifier of its own calls it when it makes
/// each window.
///
/// ```
/// use std::sync::mpsc;
/// use plenty_ui::first_frame::{after_first_frame, first_frame_drawn, new_window};
/// first_frame_drawn();
/// new_window();
/// let (tx, rx) = mpsc::channel();
/// after_first_frame(move || tx.send("ran").unwrap_or(()));
/// assert!(rx.recv_timeout(std::time::Duration::from_millis(100)).is_err(), "waits for the new window's frame");
/// first_frame_drawn();
/// assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Ok("ran"));
/// ```
pub fn new_window() {
    WINDOW.fetch_add(1, Ordering::SeqCst);
    DRAWN.store(false, Ordering::SeqCst);
    TIMER.store(false, Ordering::SeqCst);
}

/// Runs `job` on a thread of its own once the first frame is drawn (at once, on a thread, if it already was).
///
/// ```
/// use std::sync::mpsc;
/// let (tx, rx) = mpsc::channel();
/// plenty_ui::first_frame::after_first_frame(move || tx.send("ran").unwrap_or(()));
/// plenty_ui::first_frame::first_frame_drawn();
/// assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Ok("ran"));
/// ```
pub fn after_first_frame(job: impl FnOnce() + Send + 'static) {
    if DRAWN.load(Ordering::SeqCst) {
        run(Box::new(job));
        return;
    }
    if let Ok(mut w) = WAITING.lock() {
        w.push(Box::new(job));
    }
    // a second look: the frame may have been drawn while the job was put in
    if DRAWN.load(Ordering::SeqCst) {
        drain();
        return;
    }
    if !TIMER.swap(true, Ordering::SeqCst) {
        let window = WINDOW.load(Ordering::SeqCst);
        let _ = std::thread::Builder::new()
            .name("plenty-first-frame".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(AT_MOST_MS));
                if WINDOW.load(Ordering::SeqCst) == window {
                    first_frame_drawn();
                }
            });
    }
}

/// The window's first frame is on the screen: everything waiting starts. Called by `wire_first_frame`'s notifier;
/// calling it again does nothing more until [`new_window`].
pub fn first_frame_drawn() {
    DRAWN.store(true, Ordering::SeqCst);
    drain();
}

/// Whether the first frame has been drawn (or the wait gave up).
pub fn drawn() -> bool {
    DRAWN.load(Ordering::SeqCst)
}

fn drain() {
    let jobs: Vec<Job> = match WAITING.lock() {
        Ok(mut w) => std::mem::take(&mut *w),
        Err(_) => Vec::new(),
    };
    for job in jobs {
        run(job);
    }
}

fn run(job: Job) {
    let _ = std::thread::Builder::new()
        .name("plenty-after-first-frame".into())
        .spawn(job);
}

/// `wire_first_frame(&window)`: tells [`first_frame_drawn`] when `$window`'s first frame has been drawn, through
/// Slint's rendering notifier (taken by this; an app with a notifier of its own calls
/// `plenty_ui::first_frame::first_frame_drawn()` from it instead).
#[macro_export]
macro_rules! first_frame_glue {
    ($window:ty) => {
        /// Starts the work waiting for the first frame once `w` has drawn it (Plenty Core 0.34.4).
        #[allow(dead_code)]
        fn wire_first_frame(w: &$window) {
            use slint::ComponentHandle as _;
            // this window's own first frame (Plenty Core 0.35.1, C-T9)
            $crate::first_frame::new_window();
            let _ = w.window().set_rendering_notifier(|state, _| {
                if matches!(state, slint::RenderingState::AfterRendering) {
                    $crate::first_frame::first_frame_drawn();
                }
            });
        }
    };
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn work_waits_for_the_frame_then_runs_once_each() {
        // (the statics are shared with the doctest only, which runs in a process of its own)
        let (tx, rx) = mpsc::channel();
        for i in 0..3 {
            let tx = tx.clone();
            after_first_frame(move || tx.send(i).unwrap_or(()));
        }
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "ran before the frame"
        );
        first_frame_drawn();
        first_frame_drawn();
        let mut got: Vec<i32> = (0..3)
            .map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap())
            .collect();
        got.sort_unstable();
        assert_eq!(got, [0, 1, 2]);
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "a job ran twice"
        );
        // after the frame, at once
        let tx2 = tx.clone();
        after_first_frame(move || tx2.send(9).unwrap_or(()));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), 9);
        assert!(drawn());
        // a warm start: a new window waits for its own first frame
        new_window();
        assert!(!drawn());
        let tx3 = tx.clone();
        after_first_frame(move || tx3.send(7).unwrap_or(()));
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "ran before the new window's frame"
        );
        first_frame_drawn();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), 7);
    }
}
