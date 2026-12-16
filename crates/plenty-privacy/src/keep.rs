//! Keep for (`plenty_keep_for_days`, off to start): things that pile up (a call log, messages, location history,
//! search history) are cleaned up after a set time. Each app clears its own things older than [`cutoff`].
//!
//! ```
//! use plenty_privacy::keep::cutoff;
//! assert_eq!(cutoff(0, 10 * 86_400_000), None);
//! assert_eq!(cutoff(7, 10 * 86_400_000), Some(3 * 86_400_000));
//! ```

/// The choices offered, in days (0: keep everything).
pub const CHOICES: [i64; 5] = [0, 7, 30, 90, 365];

const DAY_MS: i64 = 86_400_000;

/// Things older than this (ms since 1970) go, or None to keep everything.
pub fn cutoff(days: i64, now_ms: i64) -> Option<i64> {
    (days > 0).then(|| now_ms.saturating_sub(days.saturating_mul(DAY_MS)))
}

/// Whether a thing from `at_ms` goes now.
///
/// ```
/// assert!(plenty_privacy::keep::goes(30, 0, 31 * 86_400_000));
/// assert!(!plenty_privacy::keep::goes(0, 0, 31 * 86_400_000));
/// ```
pub fn goes(days: i64, at_ms: i64, now_ms: i64) -> bool {
    cutoff(days, now_ms).is_some_and(|c| at_ms < c)
}
