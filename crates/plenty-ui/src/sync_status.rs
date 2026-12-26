//! The honest sync status (Plenty Core 0.34.0, plan 1.3): one line, from the round's kept state only
//! ([`plenty_sync::state::SyncState`]), used by every app's Plenty Connect page, the Connect app's rows and Calendar's
//! per-calendar lines. "Synced" means the last round ended and the server kept everything; a refused record, a
//! restore that didn't finish or a server that couldn't be reached says so in words.
//!
//! ```
//! use plenty_sync::state::{Counts, SyncState};
//! use plenty_ui::sync_status::line;
//! let mut s = SyncState::default();
//! assert_eq!(line(&s, 0), "Not synced yet");
//! s.last_ok = 1_000;
//! s.last_try = 1_000;
//! s.last = Some(Counts { received: 14, ..Counts::default() });
//! assert_eq!(line(&s, 20_000), "Synced just now · 14 brought down");
//! s.syncing = true;
//! assert_eq!(line(&s, 20_000), "Syncing…");
//! ```

use plenty_sync::state::SyncState;

use crate::words::{fill, word};

/// "just now", "20 minutes ago".
fn when(then: i64, now: i64) -> String {
    crate::settings::ago(then, now)
}

/// The status line.
pub fn line(state: &SyncState, now_ms: i64) -> String {
    if state.syncing {
        return word("plenty_core_sync_syncing").to_string();
    }
    // the last try stopped: when, and why
    if let Some(p) = &state.problem {
        if state.last_try > 0 {
            return fill(
                "plenty_core_sync_last_tried",
                &[&when(state.last_try, now_ms), p],
            );
        }
        return fill("plenty_core_sync_not_synced", &[p]);
    }
    if let Some(first) = state.refused.first() {
        return fill("plenty_core_sync_not_synced", &[first]);
    }
    if let Some(r) = &state.restore_problem {
        return fill("plenty_core_sync_not_synced", &[r]);
    }
    // came down but can't go into the phone yet: the app's own words (Plenty Core 0.34.6)
    if let Some(w) = &state.waiting {
        return w.clone();
    }
    if state.last_ok == 0 {
        return word("plenty_core_sync_not_yet").to_string();
    }
    let ago = when(state.last_ok, now_ms);
    match state.last.map(|c| c.brought_down()).unwrap_or(0) {
        0 => fill("plenty_core_sync_synced", &[&ago]),
        1 => fill("plenty_core_sync_synced_count_one", &[&ago]),
        n => fill("plenty_core_sync_synced_count", &[&ago, &n.to_string()]),
    }
}

/// Every problem, one line each: why the last try stopped, each refused record in words, and the restore. What's
/// waiting to go into the phone isn't a problem (it waits on the person): it's `state.waiting`, shown as its own
/// heading on the Plenty Connect card.
pub fn problems(state: &SyncState) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(p) = &state.problem {
        out.push(p.clone());
    }
    out.extend(state.refused.iter().cloned());
    if let Some(r) = &state.restore_problem {
        out.push(r.clone());
    }
    out
}

/// [`fill_connect`], with what's waiting asked of the app now rather than read from the last round (Plenty Core
/// 0.34.9; Declan's Pixel 9a, 26 Dec 2026: Talk's page said "Allow Plenty Talk to change your contacts" with contacts
/// allowed). The app's [`plenty_sync::round::SyncApp::waiting`] checks what it needs as it's asked (the permission,
/// the default-app role) and names a permission only when it's missing; this keeps the answer, so the next round
/// and the join page agree. Build the Plenty Connect page with it each time the page is shown and when the app comes
/// back to the front ([`crate::lock::on_comeback`]).
pub fn fill_connect_live(
    c: &mut crate::settings::Connect,
    state: &SyncState,
    now: i64,
    app: &dyn plenty_sync::round::SyncApp,
) {
    // asked now and kept, telling no watcher: drawing the page never makes it draw again (Plenty Core 0.34.9;
    // Talk's page redrew without end when this told the watchers)
    let mut state = state.clone();
    state.waiting = plenty_sync::round::keep_waiting(app);
    fill_connect(c, &state, now);
    c.waiting_for = state.waiting;
}

/// Whether the line is good news ("Synced…"), for the card's tick.
pub fn ok(state: &SyncState) -> bool {
    !state.syncing && state.last_ok > 0 && problems(state).is_empty() && state.waiting.is_none()
}

/// The Plenty Connect page's card fields from the kept state (plan 1.3: `last_sync`, `last_problem`, `sync_now`
/// and `every` come from the round, never from an app's own copy). `now`: the time (ms).
pub fn fill_connect(c: &mut crate::settings::Connect, state: &SyncState, now: i64) {
    c.last_sync = state.last_ok;
    c.now = now;
    c.last_problem = problems(state).first().cloned();
    if state.waiting.is_some() {
        c.waiting_for = state.waiting.clone();
    }
    c.sync_now = if state.syncing {
        crate::settings::SyncNow::Syncing
    } else {
        crate::settings::SyncNow::Idle
    };
    c.every = plenty_sync::schedule::chosen(state.every);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use plenty_sync::state::Counts;

    const MIN: i64 = 60_000;

    fn synced(at: i64, received: usize) -> SyncState {
        SyncState {
            last_ok: at,
            last_try: at,
            last: Some(Counts {
                received,
                ..Counts::default()
            }),
            ..SyncState::default()
        }
    }

    #[test]
    fn what_is_waiting_shows_until_it_goes_in() {
        let mut s = synced(MIN, 40);
        s.waiting = Some("40 calls are waiting.".into());
        assert_eq!(line(&s, MIN), "40 calls are waiting.");
        assert!(!ok(&s));
        // waiting is not a problem
        assert!(problems(&s).is_empty());
        s.waiting = None;
        assert!(ok(&s));
    }

    #[test]
    fn every_case_in_words() {
        assert_eq!(line(&SyncState::default(), 0), "Not synced yet");
        assert_eq!(line(&synced(MIN, 0), 21 * MIN), "Synced 20 minutes ago");
        assert_eq!(
            line(&synced(MIN, 1), MIN),
            "Synced just now · 1 brought down"
        );
        assert_eq!(
            line(&synced(MIN, 14), MIN),
            "Synced just now · 14 brought down"
        );
        let mut s = synced(MIN, 0);
        s.syncing = true;
        assert_eq!(line(&s, MIN), "Syncing…");
        // the last try couldn't reach the server: when, and the address it tried
        let mut s = synced(MIN, 3);
        s.last_try = 10 * MIN;
        s.problem = Some("Can't reach the server at 192.168.1.20:8787.".into());
        assert_eq!(
            line(&s, 12 * MIN),
            "Last tried 2 minutes ago: Can't reach the server at 192.168.1.20:8787."
        );
        assert!(!ok(&s));
        // a refused record is never "Synced"
        let mut s = synced(MIN, 0);
        s.refused = vec!["This is too big to keep on your Plenty Connect server.".into()];
        assert_eq!(
            line(&s, MIN),
            "Not synced: This is too big to keep on your Plenty Connect server."
        );
        assert_eq!(problems(&s).len(), 1);
        // a restore that didn't finish
        let mut s = synced(MIN, 0);
        s.restore_problem = Some("Couldn't bring back your things.".into());
        assert!(line(&s, MIN).starts_with("Not synced: Couldn't bring back"));
        assert!(ok(&synced(MIN, 0)));
    }

    #[test]
    fn the_connect_card_reads_the_round() {
        let mut s = synced(5 * MIN, 2);
        s.every = 60;
        s.refused = vec!["Too big.".into()];
        let mut c = crate::settings::Connect {
            description: None,
            note: None,
            joined: true,
            needs_rejoin: false,
            server: None,
            person: None,
            device: None,
            home: None,
            away: None,
            in_use: None,
            encrypted: crate::settings::Encrypted::Yes,
            last_sync: 0,
            now: 0,
            last_problem: None,
            sync_now: crate::settings::SyncNow::Synced,
            waiting_for: None,
            every: 15,
            kinds: vec![],
            stays_here: vec![],
            welcome_back: None,
        };
        fill_connect(&mut c, &s, 6 * MIN);
        assert_eq!((c.last_sync, c.every, c.now), (5 * MIN, 60, 6 * MIN));
        assert_eq!(c.last_problem.as_deref(), Some("Too big."));
        assert_eq!(c.sync_now, crate::settings::SyncNow::Idle);
        assert_eq!(c.waiting_for, None);
        s.refused.clear();
        s.waiting = Some("120 texts are waiting.".into());
        fill_connect(&mut c, &s, 6 * MIN);
        assert_eq!(c.last_problem, None);
        assert_eq!(c.waiting_for.as_deref(), Some("120 texts are waiting."));
    }
}
