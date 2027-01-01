//! Getting your things (Plenty Core 0.35.4, the join-progress hook; Plenty Connect's A23, the redesign's page 32):
//! after joining, each Plenty app's first pull runs on its own, and each keeps how far it has got
//! ([`crate::state::Getting`], written by the round). The Plenty Connect app asks every app on the phone through the
//! family door (`state`, read back with [`crate::family::state_from`]) and shows one progress card over them all:
//! "3 of 4 apps joined", "1,204 of 1,330 things", and each app's own line (`plenty_ui::joining` has the words).
//!
//! ```
//! use plenty_sync::join_progress::{app_join, joining, AppJoin};
//! use plenty_sync::state::{Getting, SyncState};
//! let talk = SyncState { last_ok: 1, getting: Some(Getting { so_far: 212, of: Some(212), done: true }), ..SyncState::default() };
//! let calendar = SyncState { syncing: true, getting: Some(Getting { so_far: 800, of: Some(1020), done: false }), ..SyncState::default() };
//! let apps = [app_join(Some(&talk)), app_join(Some(&calendar)), AppJoin::NotHere];
//! assert_eq!(apps[0], AppJoin::Joined { got: 212 });
//! let all = joining(&apps);
//! assert_eq!((all.joined, all.apps, all.so_far, all.of), (1, 3, 1012, Some(1232)));
//! ```

use crate::state::SyncState;

/// Where one app is with joining.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppJoin {
    /// Not on the phone yet (being installed from the Plenty store): it joins by itself once it's there.
    NotHere,
    /// On the phone, not joined yet (or an app from before Plenty Core 0.34.0, which doesn't answer `state`).
    NotJoined,
    /// Its first pull is running: how many things so far, and of how many once the server counts them.
    Getting {
        /// Brought down so far.
        so_far: usize,
        /// In all (None until the server counts them, and from an older server).
        of: Option<usize>,
    },
    /// Its first pull stopped (the phone lost its signal, the server said no): its words; the next round carries on.
    Stopped {
        /// Brought down before it stopped.
        so_far: usize,
        /// In all, when known.
        of: Option<usize>,
        /// Why, in words.
        problem: String,
    },
    /// Joined, and its first pull has finished: how many things came down.
    Joined {
        /// What came down.
        got: usize,
    },
}

/// One app's place in joining, from its `state` answer (None: an app that doesn't answer `state`).
pub fn app_join(state: Option<&SyncState>) -> AppJoin {
    let Some(s) = state else {
        return AppJoin::NotJoined;
    };
    if s.removed {
        return AppJoin::NotJoined;
    }
    match s.getting {
        Some(g) if g.done => AppJoin::Joined { got: g.so_far },
        Some(g) => match (&s.problem, s.syncing) {
            (Some(p), false) => AppJoin::Stopped {
                so_far: g.so_far,
                of: g.of,
                problem: p.clone(),
            },
            _ => AppJoin::Getting {
                so_far: g.so_far,
                of: g.of,
            },
        },
        // joined before Plenty Core 0.35.4 kept this: joined once a round has worked
        None if s.last_ok > 0 => AppJoin::Joined {
            got: s.last.map_or(0, |c| c.brought_down()),
        },
        None if s.syncing => AppJoin::Getting {
            so_far: 0,
            of: None,
        },
        None => AppJoin::NotJoined,
    }
}

/// Every app's joining as one card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Joining {
    /// Apps joined with their first pull done.
    pub joined: usize,
    /// Apps counted (those on the phone and those on their way).
    pub apps: usize,
    /// Things brought down so far, across the apps.
    pub so_far: usize,
    /// Things in all, when every app getting its things knows its total; None otherwise.
    pub of: Option<usize>,
    /// How far along the whole is, 0 to 1: each app counts as one part, an app still getting its things by how far
    /// it has got.
    pub fraction: f32,
    /// Every app has joined.
    pub done: bool,
}

/// The card over `apps`.
pub fn joining(apps: &[AppJoin]) -> Joining {
    let mut joined = 0usize;
    let mut so_far = 0usize;
    let mut of = Some(0usize);
    let mut parts = 0.0f64;
    for a in apps {
        match a {
            AppJoin::Joined { got } => {
                joined += 1;
                so_far += got;
                of = of.map(|m| m + got);
                parts += 1.0;
            }
            AppJoin::Getting { so_far: n, of: m }
            | AppJoin::Stopped {
                so_far: n, of: m, ..
            } => {
                so_far += n;
                of = of.zip(*m).map(|(all, m)| all + m.max(*n));
                if let Some(m) = m.filter(|m| *m > 0) {
                    #[allow(clippy::cast_precision_loss)]
                    let part = (*n as f64 / m as f64).min(1.0);
                    parts += part;
                }
            }
            AppJoin::NotHere | AppJoin::NotJoined => {}
        }
    }
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let fraction = if apps.is_empty() {
        1.0
    } else {
        (parts / apps.len() as f64) as f32
    };
    Joining {
        joined,
        apps: apps.len(),
        so_far,
        of,
        fraction,
        done: joined == apps.len(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use crate::state::{Counts, Getting};

    fn getting(so_far: usize, of: Option<usize>, done: bool) -> SyncState {
        SyncState {
            syncing: !done,
            last_ok: i64::from(done),
            getting: Some(Getting { so_far, of, done }),
            ..SyncState::default()
        }
    }

    #[test]
    fn each_app_says_where_it_is() {
        assert_eq!(app_join(None), AppJoin::NotJoined);
        assert_eq!(app_join(Some(&SyncState::default())), AppJoin::NotJoined);
        assert_eq!(
            app_join(Some(&getting(38, Some(38), true))),
            AppJoin::Joined { got: 38 }
        );
        assert_eq!(
            app_join(Some(&getting(400, None, false))),
            AppJoin::Getting {
                so_far: 400,
                of: None
            }
        );
        let mut stopped = getting(400, Some(900), false);
        stopped.syncing = false;
        stopped.problem = Some("Can't reach the server.".into());
        assert_eq!(
            app_join(Some(&stopped)),
            AppJoin::Stopped {
                so_far: 400,
                of: Some(900),
                problem: "Can't reach the server.".into()
            }
        );
        // joined before 0.35.4: no progress kept, but a round worked
        let old = SyncState {
            last_ok: 5,
            last: Some(Counts {
                received: 12,
                ..Counts::default()
            }),
            ..SyncState::default()
        };
        assert_eq!(app_join(Some(&old)), AppJoin::Joined { got: 12 });
        // taken off the server: not joined, whatever it kept
        let mut removed = getting(38, Some(38), true);
        removed.removed = true;
        assert_eq!(app_join(Some(&removed)), AppJoin::NotJoined);
    }

    #[test]
    fn the_card_counts_every_app() {
        // the redesign's page 32: three joined, one on its way
        let apps = [
            AppJoin::Joined { got: 212 },
            AppJoin::Joined { got: 1020 },
            AppJoin::Joined { got: 38 },
            AppJoin::NotHere,
        ];
        let j = joining(&apps);
        assert_eq!((j.joined, j.apps, j.so_far, j.of), (3, 4, 1270, Some(1270)));
        assert!((j.fraction - 0.75).abs() < 1e-6);
        assert!(!j.done);
        // one app without a total: no "of"
        let j = joining(&[
            AppJoin::Joined { got: 10 },
            AppJoin::Getting {
                so_far: 5,
                of: None,
            },
        ]);
        assert_eq!((j.so_far, j.of), (15, None));
        assert!((j.fraction - 0.5).abs() < 1e-6);
        // halfway through the second of two
        let j = joining(&[
            AppJoin::Joined { got: 10 },
            AppJoin::Getting {
                so_far: 50,
                of: Some(100),
            },
        ]);
        assert!((j.fraction - 0.75).abs() < 1e-6);
        assert_eq!(j.of, Some(110));
        assert!(joining(&[AppJoin::Joined { got: 1 }]).done);
        assert!(joining(&[]).done);
    }
}
