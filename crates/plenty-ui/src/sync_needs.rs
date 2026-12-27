//! Instant sync and when the background may sync, on Settings › Plenty Connect (Plenty Core 0.35.0, C1 and C13;
//! the redesign's pages 21 and 38): an Instant sync switch (on) with a line saying what it's doing, then Only on
//! Wi-Fi and Only while charging (both off: Wi-Fi and mobile data, charging or not). The shell
//! (`plenty_shell::sync_job`) keeps what they say ([`set`]) and answers the switches ([`set_hook`]); the page and
//! [`crate::shared_rows_glue!`]'s `toggled_shared` read them, so an app has nothing to add. Without the shell (a
//! test, the computer) nothing is set and the page shows none of these rows.
//!
//! ```
//! use plenty_ui::sync_needs::{rows, SyncExtras, CHARGING_ONLY, INSTANT, WIFI_ONLY};
//! let r = rows(&SyncExtras::default());
//! let keys: Vec<&str> = r.iter().filter_map(|r| match r {
//!     plenty_ui::settings::Row::Toggle { key, .. } => Some(*key),
//!     _ => None,
//! }).collect();
//! assert_eq!(keys, vec![INSTANT, WIFI_ONLY, CHARGING_ONLY]);
//! ```

use std::sync::{Arc, Mutex};

use plenty_sync::push::Instant;
use plenty_sync::schedule::SyncNeeds;

use crate::settings::Row;
use crate::words::word;

/// The Instant sync switch's key.
pub const INSTANT: &str = "sync_instant";
/// Only on Wi-Fi's key.
pub const WIFI_ONLY: &str = "sync_wifi_only";
/// Only while charging's key.
pub const CHARGING_ONLY: &str = "sync_charging_only";

/// What the rows show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncExtras {
    /// The Instant sync switch (on by default).
    pub instant_on: bool,
    /// What instant sync is doing, for its line (`None`: not known yet, no line).
    pub instant: Option<Instant>,
    /// Only on Wi-Fi and Only while charging (both off by default).
    pub needs: SyncNeeds,
}

impl Default for SyncExtras {
    fn default() -> SyncExtras {
        SyncExtras {
            instant_on: true,
            instant: None,
            needs: SyncNeeds::default(),
        }
    }
}

type Hook = Arc<dyn Fn(&str, bool) + Send + Sync>;

// One copy for the process; a test thread keeps its own, so tests of other Settings pages never see these rows
#[cfg(not(test))]
static KEPT: Mutex<Option<SyncExtras>> = Mutex::new(None);
#[cfg(not(test))]
static HOOK: Mutex<Option<Hook>> = Mutex::new(None);
#[cfg(test)]
thread_local! {
    static KEPT: Mutex<Option<SyncExtras>> = const { Mutex::new(None) };
    static HOOK: Mutex<Option<Hook>> = const { Mutex::new(None) };
}

#[cfg(not(test))]
fn with_kept<T>(f: impl FnOnce(&Mutex<Option<SyncExtras>>) -> T) -> T {
    f(&KEPT)
}
#[cfg(test)]
fn with_kept<T>(f: impl FnOnce(&Mutex<Option<SyncExtras>>) -> T) -> T {
    KEPT.with(f)
}
#[cfg(not(test))]
fn with_hook<T>(f: impl FnOnce(&Mutex<Option<Hook>>) -> T) -> T {
    f(&HOOK)
}
#[cfg(test)]
fn with_hook<T>(f: impl FnOnce(&Mutex<Option<Hook>>) -> T) -> T {
    HOOK.with(f)
}

/// Keeps what the rows show (the shell, each time something changes).
pub fn set(e: SyncExtras) {
    with_kept(|k| {
        if let Ok(mut k) = k.lock() {
            *k = Some(e);
        }
    });
}

/// What the rows show, or `None` when the shell never said (the rows are left out).
pub fn get() -> Option<SyncExtras> {
    with_kept(|k| k.lock().ok().and_then(|k| *k))
}

/// Who answers the switches (the shell): `(key, on)`.
pub fn set_hook(h: impl Fn(&str, bool) + Send + Sync + 'static) {
    with_hook(|k| {
        if let Ok(mut k) = k.lock() {
            *k = Some(Arc::new(h));
        }
    });
}

/// Whether `key` is one of these switches.
pub fn is_sync_switch(key: &str) -> bool {
    matches!(key, INSTANT | WIFI_ONLY | CHARGING_ONLY)
}

/// Answers one of these switches (false for any other, or with no shell to answer it). The rows are drawn from
/// the new state at once, before the shell's answer comes back.
pub fn toggled(key: &str, on: bool) -> bool {
    if !is_sync_switch(key) {
        return false;
    }
    let Some(h) = with_hook(|k| k.lock().ok().and_then(|h| h.clone())) else {
        return false;
    };
    let mut e = get().unwrap_or_default();
    match key {
        INSTANT => e.instant_on = on,
        WIFI_ONLY => e.needs.wifi_only = on,
        _ => e.needs.charging_only = on,
    }
    set(e);
    h(key, on);
    true
}

/// The rows, in the page's order.
pub fn rows(e: &SyncExtras) -> Vec<Row> {
    let mut out = vec![Row::Toggle {
        title: word("plenty_core_instant_sync").to_string(),
        info: Some(word("plenty_core_instant_sync_info").to_string()),
        key: INSTANT,
        on: e.instant_on,
        summary: None,
    }];
    if let Some(i) = e.instant.filter(|_| e.instant_on) {
        out.push(Row::Note {
            text: word(i.key()).to_string(),
        });
    }
    out.push(Row::Toggle {
        title: word("plenty_core_sync_wifi_only").to_string(),
        info: Some(word("plenty_core_sync_wifi_only_info").to_string()),
        key: WIFI_ONLY,
        on: e.needs.wifi_only,
        summary: None,
    });
    out.push(Row::Toggle {
        title: word("plenty_core_sync_charging_only").to_string(),
        info: Some(word("plenty_core_sync_charging_only_info").to_string()),
        key: CHARGING_ONLY,
        on: e.needs.charging_only,
        summary: None,
    });
    out.push(Row::Note {
        text: word("plenty_core_sync_now_always").to_string(),
    });
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_and_the_words() {
        let e = SyncExtras::default();
        assert!(e.instant_on && !e.needs.wifi_only && !e.needs.charging_only);
        let r = rows(&SyncExtras {
            instant: Some(Instant::NoPushApp),
            ..e
        });
        assert_eq!(r.len(), 5);
        for row in &r {
            let t = row.title();
            assert!(!t.is_empty() && !t.starts_with("plenty_core_"), "{t}");
        }
        for i in [
            Instant::On,
            Instant::Starting,
            Instant::Off,
            Instant::NoPushApp,
            Instant::Refused,
            Instant::ServerOff,
            Instant::NotJoined,
        ] {
            assert!(crate::words::has(i.key()), "{}", i.key());
        }
        // instant sync off: no line about it
        let off = rows(&SyncExtras {
            instant_on: false,
            instant: Some(Instant::Off),
            ..e
        });
        assert_eq!(off.len(), 4);
    }

    #[test]
    fn switches_reach_the_shell() {
        assert!(!toggled("something_else", true));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        set_hook(move |k, on| s.lock().unwrap().push((k.to_string(), on)));
        assert!(toggled(WIFI_ONLY, true));
        assert!(get().unwrap().needs.wifi_only);
        assert!(toggled(INSTANT, false));
        assert!(!get().unwrap().instant_on);
        assert_eq!(seen.lock().unwrap().len(), 2);
        assert!(!toggled("plenty_backup_password", true));
    }
}
