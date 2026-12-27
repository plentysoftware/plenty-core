//! How often an app syncs in the background (Plenty Core 0.34.0, plan 1.6): one default for the whole family, 15
//! minutes, kept per phone in Core's state file ([`crate::state::SyncState::every`]) and never in an app's own
//! settings. The shell's `sync_job` schedules the repeat from it; Settings' "How often" and the door's `interval`
//! change it.
//!
//! ```
//! use plenty_sync::schedule::{adopt, chosen, DEFAULT_SYNC_MINUTES};
//! assert_eq!(DEFAULT_SYNC_MINUTES, 15);
//! assert_eq!(chosen(0), 15);
//! assert_eq!(chosen(360), 360);
//! // Notes' and Voice Recorder's kept 60 was their default, not a choice
//! assert_eq!(adopt(60, 60), 15);
//! assert_eq!(adopt(60, 15), 60);
//! ```

/// The family's one default.
pub const DEFAULT_SYNC_MINUTES: i64 = 15;

/// The choices, in minutes (Android's floor for a repeat is 15).
pub const INTERVALS: &[i64] = &[15, 30, 60, 360, 720, 1440];

/// The background job's name, the same in every app (the shell's `PlentyWorker` runs the round for it).
pub const JOB: &str = "plenty.sync";

/// The minutes to use for a kept value: a choice from [`INTERVALS`], else the default.
pub fn chosen(kept: i64) -> i64 {
    if INTERVALS.contains(&kept) {
        kept
    } else {
        DEFAULT_SYNC_MINUTES
    }
}

/// An app's own old choice (`old`), moved into Core once: its old default (`old_default`) wasn't a choice, so it
/// becomes the family's; anything else on the list is kept.
pub fn adopt(old: i64, old_default: i64) -> i64 {
    if old == old_default {
        DEFAULT_SYNC_MINUTES
    } else {
        chosen(old)
    }
}

/// The kept choice for the app kept in `dir`, the default when there's none.
pub fn minutes(dir: &std::path::Path) -> i64 {
    chosen(crate::state::SyncState::read(dir).every)
}

/// Keeps `minutes` (normalised to a choice) for the app kept in `dir`; returns what was kept.
pub fn set_minutes(dir: &std::path::Path, minutes: i64) -> i64 {
    let m = chosen(minutes);
    crate::state::SyncState::update(dir, |s| s.every = m);
    m
}

/// Moves an app's own old choice into Core, once (`old_default`: the app's old default). Later calls change nothing.
/// Returns the minutes now kept.
pub fn adopt_once(dir: &std::path::Path, old: Option<i64>, old_default: i64) -> i64 {
    let s = crate::state::SyncState::update(dir, |s| {
        if !s.adopted {
            if let Some(o) = old {
                s.every = adopt(o, old_default);
            }
            s.adopted = true;
        }
    });
    chosen(s.every)
}

/// When the background may sync (Plenty Core 0.35.0, C13; Settings › Plenty Connect): by default on Wi-Fi and
/// mobile data, charging or not. Kept per phone in the app's folder (`plenty-sync-needs.json`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyncNeeds {
    /// Only on Wi-Fi (off by default: saves mobile data).
    pub wifi_only: bool,
    /// Only while charging (off by default: saves battery).
    pub charging_only: bool,
}

/// Where [`SyncNeeds`] are kept.
pub const NEEDS_FILE: &str = "plenty-sync-needs.json";

/// The kept [`SyncNeeds`] for the app kept in `dir` (the defaults, both off, when there are none).
pub fn needs(dir: &std::path::Path) -> SyncNeeds {
    let v = std::fs::read(dir.join(NEEDS_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let on = |k: &str| {
        v.as_ref()
            .and_then(|v| v.get(k))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    };
    SyncNeeds {
        wifi_only: on("wifiOnly"),
        charging_only: on("chargingOnly"),
    }
}

/// Keeps new [`SyncNeeds`]; true when they were kept.
pub fn set_needs(dir: &std::path::Path, n: SyncNeeds) -> bool {
    let v = serde_json::json!({ "wifiOnly": n.wifi_only, "chargingOnly": n.charging_only });
    let tmp = dir.join(format!("{NEEDS_FILE}.tmp"));
    serde_json::to_vec(&v)
        .ok()
        .is_some_and(|b| std::fs::write(&tmp, b).is_ok())
        && std::fs::rename(&tmp, dir.join(NEEDS_FILE)).is_ok()
}

/// Whether a round may run now for `why`, on `network`, `charging` or not. Sync now and Resync always run (the
/// person asked: "Sync now always works, whatever these say"); the repeat, a ping, the app opening and the join's
/// first round follow the choices. A connection not known (a computer, a test) counts as Wi-Fi.
pub fn may_run(
    n: SyncNeeds,
    why: crate::round::Why,
    network: crate::addresses::Network,
    charging: bool,
) -> bool {
    use crate::round::Why;
    if matches!(why, Why::SyncNow | Why::Resync) {
        return true;
    }
    let wifi_ok = !n.wifi_only || network != crate::addresses::Network::Mobile;
    let power_ok = !n.charging_only || charging;
    wifi_ok && power_ok
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn sync_needs_default_off_and_are_kept() {
        use crate::addresses::Network;
        use crate::round::Why;
        let d = tempfile::tempdir().unwrap();
        let n = needs(d.path());
        assert_eq!(n, SyncNeeds::default());
        assert!(!n.wifi_only && !n.charging_only);
        // the defaults: any network, charging or not
        assert!(may_run(n, Why::Scheduled, Network::Mobile, false));
        let wifi = SyncNeeds {
            wifi_only: true,
            charging_only: false,
        };
        assert!(set_needs(d.path(), wifi));
        assert_eq!(needs(d.path()), wifi);
        assert!(!may_run(wifi, Why::Scheduled, Network::Mobile, true));
        assert!(may_run(wifi, Why::Scheduled, Network::Wifi, false));
        assert!(may_run(wifi, Why::Opened, Network::Unknown, false));
        // Sync now always works
        assert!(may_run(wifi, Why::SyncNow, Network::Mobile, false));
        let power = SyncNeeds {
            wifi_only: false,
            charging_only: true,
        };
        assert!(!may_run(power, Why::Scheduled, Network::Wifi, false));
        assert!(may_run(power, Why::Scheduled, Network::Mobile, true));
        assert!(may_run(power, Why::Resync, Network::Mobile, false));
    }

    #[test]
    fn the_default_and_a_choice_that_survives() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(minutes(d.path()), 15);
        assert_eq!(set_minutes(d.path(), 360), 360);
        // a restart reads the file again
        assert_eq!(minutes(d.path()), 360);
        // something not on the list is the default
        assert_eq!(set_minutes(d.path(), 7), 15);
    }

    #[test]
    fn an_old_choice_moves_once() {
        let d = tempfile::tempdir().unwrap();
        // Notes kept 60, its own default: 15 now
        assert_eq!(adopt_once(d.path(), Some(60), 60), 15);
        set_minutes(d.path(), 720);
        // the next start doesn't move it again
        assert_eq!(adopt_once(d.path(), Some(60), 60), 720);
        // Clock's 360 was a choice
        let e = tempfile::tempdir().unwrap();
        assert_eq!(adopt_once(e.path(), Some(360), 15), 360);
        // nothing kept: the default
        let f = tempfile::tempdir().unwrap();
        assert_eq!(adopt_once(f.path(), None, 15), 15);
    }
}
