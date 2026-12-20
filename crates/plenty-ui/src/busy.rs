//! Something is happening (Plenty Core 0.34.0, plan 2.5; Declan: "a thin loading bar at the top of the screen
//! whenever anything takes more than a moment"). One count for the whole app: busy while it's above 0. A [`Guard`]
//! keeps it up while it lives, from any thread, and lets it down when it's dropped, so a job that ends early, fails or
//! panics never leaves the bar running.
//!
//! On screen, `PlentyBusy.count` (the Slint global) follows [`shared`]'s count once the app has called
//! `wire_busy(&window)` from [`crate::busy_glue!`]; `TopBar` then draws the `LoadingBar` along its bottom edge, and
//! first open and the join page draw it at their top. Long jobs run in `while_busy(work, then)` from the same macro:
//! `work` on its own thread, `then` back on the screen's thread with the answer, the bar up in between.
//!
//! ```
//! use plenty_ui::busy::Busy;
//! let busy = Busy::new();
//! assert!(!busy.is_busy());
//! let g = busy.start();
//! assert_eq!(busy.count(), 1);
//! drop(g);
//! assert_eq!(busy.count(), 0);
//! ```

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

type Tell = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Inner {
    count: AtomicUsize,
    tell: Mutex<Option<Tell>>,
}

/// A busy count. Cloning gives the same count.
#[derive(Clone, Default)]
pub struct Busy {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Busy")
            .field("count", &self.count())
            .finish()
    }
}

impl Busy {
    /// A count of its own (the app's one is [`shared`]).
    pub fn new() -> Self {
        Self::default()
    }

    /// Busy until the guard is dropped.
    #[must_use = "the count goes back down as soon as the guard is dropped"]
    pub fn start(&self) -> Guard {
        self.inner.count.fetch_add(1, Ordering::SeqCst);
        self.changed();
        Guard { busy: self.clone() }
    }

    /// How many jobs are running now.
    pub fn count(&self) -> usize {
        self.inner.count.load(Ordering::SeqCst)
    }

    /// Whether anything is running.
    pub fn is_busy(&self) -> bool {
        self.count() > 0
    }

    /// Whom to tell when the count changes (the window, through `busy_glue!`). It's told straight away too, so a
    /// window wired after a job started still shows it. The teller reads [`Busy::count`] itself: two changes from two
    /// threads may be told in either order, and the last telling always reads the count as it is now.
    pub fn tell(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.inner.tell.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
        self.changed();
    }

    fn changed(&self) {
        if let Some(f) = self
            .inner
            .tell
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            f();
        }
    }
}

/// Keeps a [`Busy`] count up while it lives. It can be sent to another thread and dropped there.
#[derive(Debug)]
#[must_use = "the count goes back down as soon as the guard is dropped"]
pub struct Guard {
    busy: Busy,
}

impl Drop for Guard {
    fn drop(&mut self) {
        // never below 0, whatever happens
        let _ = self
            .busy
            .inner
            .count
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
        self.busy.changed();
    }
}

/// The app's one busy count, which the window shows (Core's own long jobs hold a guard on it: the join runner, a
/// sync started from the screen, the donor asks and permission fixes).
pub fn shared() -> &'static Busy {
    static B: OnceLock<Busy> = OnceLock::new();
    B.get_or_init(Busy::new)
}

/// Busy on the app's count until the guard is dropped: `let _busy = plenty_ui::busy::start();`.
#[must_use = "the count goes back down as soon as the guard is dropped"]
pub fn start() -> Guard {
    shared().start()
}

/// Makes, for the app's window type, `wire_busy(&window)` (the window's `PlentyBusy.count` follows
/// [`shared`]'s count, and `PlentyBusy.spoken` gets Core's "Loading") and `while_busy(work, then)` (`work` on its own
/// thread with the loading bar up, then `then(answer)` on the screen's thread). The app's `.slint` exports
/// `PlentyBusy` beside `PlentyTheme`.
///
/// ```ignore
/// slint::include_modules!();
/// plenty_ui::busy_glue!(WeatherWindow);
/// wire_busy(&win);
/// let weak = win.as_weak();
/// while_busy(move || fetch_sources(), move |sources| {
///     if let Some(w) = weak.upgrade() { show(&w, sources) }
/// });
/// ```
#[macro_export]
macro_rules! busy_glue {
    ($window:ty) => {
        thread_local! {
            static PLENTY_BUSY_THEN: std::cell::RefCell<(
                u64,
                std::collections::HashMap<u64, Box<dyn FnOnce(Box<dyn std::any::Any + Send>)>>,
            )> = std::cell::RefCell::new((0, std::collections::HashMap::new()));
        }

        /// The window's loading bar follows the app's busy count.
        #[allow(dead_code)]
        pub(crate) fn wire_busy(w: &$window) {
            use slint::ComponentHandle;
            w.global::<PlentyBusy>()
                .set_spoken($crate::words::word("plenty_core_loading").into());
            let weak = w.as_weak();
            $crate::busy::shared().tell(move || {
                let _ = weak.upgrade_in_event_loop(|w| {
                    let n = $crate::busy::shared().count();
                    w.global::<PlentyBusy>()
                        .set_count(i32::try_from(n).unwrap_or(i32::MAX));
                });
            });
        }

        /// `work` on its own thread with the loading bar up; then `then(answer)` on the screen's thread, and the bar
        /// comes down (unless something else is still running).
        #[allow(dead_code)]
        pub(crate) fn while_busy<T: Send + 'static>(
            work: impl FnOnce() -> T + Send + 'static,
            then: impl FnOnce(T) + 'static,
        ) {
            let guard = $crate::busy::start();
            let id = PLENTY_BUSY_THEN.with(|m| {
                let mut m = m.borrow_mut();
                m.0 += 1;
                let id = m.0;
                m.1.insert(
                    id,
                    Box::new(move |answer: Box<dyn std::any::Any + Send>| {
                        if let Ok(t) = answer.downcast::<T>() {
                            then(*t);
                        }
                    }),
                );
                id
            });
            std::thread::spawn(move || {
                let answer = work();
                let _ = slint::invoke_from_event_loop(move || {
                    let then = PLENTY_BUSY_THEN.with(|m| m.borrow_mut().1.remove(&id));
                    if let Some(then) = then {
                        then(Box::new(answer));
                    }
                    drop(guard);
                });
            });
        }
    };
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn guards_count_across_threads_and_drop_to_nothing() {
        let busy = Busy::new();
        let mut workers = Vec::new();
        for _ in 0..8 {
            let g = busy.start();
            workers.push(std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(5));
                drop(g);
            }));
        }
        assert!(busy.count() <= 8);
        for w in workers {
            w.join().unwrap();
        }
        assert_eq!(busy.count(), 0);
        assert!(!busy.is_busy());
    }

    #[test]
    fn guards_made_on_other_threads_count_too() {
        let busy = Busy::new();
        let b = busy.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let held = std::thread::spawn(move || {
            let g = b.start();
            tx.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
            drop(g);
        });
        rx.recv().unwrap();
        assert!(
            busy.is_busy(),
            "busy while the other thread holds its guard"
        );
        held.join().unwrap();
        assert_eq!(busy.count(), 0);
    }

    #[test]
    fn a_panicking_job_still_lets_the_count_down() {
        let busy = Busy::new();
        let b = busy.clone();
        let r = std::thread::spawn(move || {
            let _g = b.start();
            panic!("the job failed");
        })
        .join();
        assert!(r.is_err());
        assert_eq!(busy.count(), 0);
    }

    #[test]
    fn the_window_is_told_of_every_change_and_straight_away() {
        let busy = Busy::new();
        let told = Arc::new(AtomicUsize::new(0));
        let t = told.clone();
        busy.tell(move || {
            t.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(told.load(Ordering::SeqCst), 1, "told when wired");
        let a = busy.start();
        let b = busy.start();
        drop(a);
        drop(b);
        assert_eq!(told.load(Ordering::SeqCst), 5);
        assert_eq!(busy.count(), 0);
    }

    #[test]
    fn the_shared_count_is_one_count() {
        let g = start();
        assert!(shared().is_busy());
        assert!(std::ptr::eq(shared(), shared()));
        drop(g);
    }
}
