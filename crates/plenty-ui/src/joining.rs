//! Getting your things, in words (Plenty Core 0.35.4, the join-progress hook; Plenty Connect's A23, the redesign's
//! page 32): the one progress card over every app's first pull after joining (`ProgressCard`: "3 of 4 apps joined",
//! its bar, "1,204 of 1,330 things" and "About 20 s left") and each app's own line ("Joined · 212 contacts",
//! "Getting · 800 of 1,020", "Installing… joins by itself"). The counts are plenty_sync::join_progress's.
//!
//! ```
//! use plenty_sync::join_progress::{joining, AppJoin};
//! use plenty_ui::joining::{app_line, card};
//! let apps = [AppJoin::Joined { got: 212 }, AppJoin::Getting { so_far: 992, of: Some(1118) }, AppJoin::NotHere];
//! let c = card(&joining(&apps), Some(20));
//! assert_eq!(c.title, "1 of 3 apps joined");
//! assert_eq!(c.left_line, "1,204 of 1,330 things");
//! assert_eq!(c.right_line, "About 20 s left");
//! assert_eq!(app_line(&apps[0], "contact", "contacts"), "Joined · 212 contacts");
//! assert_eq!(app_line(&apps[2], "event", "events"), "Installing… joins by itself");
//! ```

use plenty_sync::join_progress::{AppJoin, Joining};

use crate::format::{count, plural};
use crate::words::{fill, word};

/// The progress card's words and how full its bar is.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// "3 of 4 apps joined".
    pub title: String,
    /// The bar, 0 to 1.
    pub fraction: f32,
    /// "1,204 of 1,330 things", or "1,204 things so far" before every total is counted.
    pub left_line: String,
    /// "About 20 s left", or "" when it can't be said yet.
    pub right_line: String,
}

/// The card for `j`, with the seconds left when the app can tell (from how fast things have come so far; see
/// [`seconds_left`]).
pub fn card(j: &Joining, seconds: Option<u64>) -> Card {
    let (n, m) = (count(j.joined as u64), count(j.apps as u64));
    let title = if j.apps == 1 {
        fill("plenty_core_joining_app", &[&n])
    } else {
        fill("plenty_core_joining_apps", &[&n, &m])
    };
    let things = j.so_far as u64;
    let left_line = match j.of {
        Some(of) if of > 0 => {
            let of = of.max(j.so_far) as u64;
            let key = if of == 1 {
                "plenty_core_joining_thing_of"
            } else {
                "plenty_core_joining_things_of"
            };
            fill(key, &[&count(things), &count(of)])
        }
        _ => fill(
            "plenty_core_joining_so_far",
            &[&plural(
                things,
                word("plenty_core_joining_thing"),
                word("plenty_core_joining_things"),
            )],
        ),
    };
    let right_line = match seconds {
        Some(_) if j.done => String::new(),
        Some(s) if s < 60 => fill(
            "plenty_core_joining_left_s",
            &[&count(s.max(5).div_ceil(5) * 5)],
        ),
        Some(s) => fill("plenty_core_joining_left_min", &[&count(s.div_ceil(60))]),
        None => String::new(),
    };
    Card {
        title,
        fraction: j.fraction.clamp(0.0, 1.0),
        left_line,
        right_line,
    }
}

/// The seconds left at the pace so far: `so_far` of `of` things in `elapsed_ms`. None before anything came, or
/// when the total isn't known.
pub fn seconds_left(so_far: usize, of: Option<usize>, elapsed_ms: u64) -> Option<u64> {
    let of = of?;
    if so_far == 0 || elapsed_ms == 0 {
        return None;
    }
    let left = of.saturating_sub(so_far) as u64;
    Some((left.saturating_mul(elapsed_ms) / so_far as u64).div_ceil(1000))
}

/// One app's line under the card, with its own noun ("contact", "contacts"): "Joined · 212 contacts", "Getting ·
/// 800 of 1,020", "Getting · 800 so far", "Stopped · Can't reach the server.", "Not joined yet", "Installing…
/// joins by itself".
pub fn app_line(a: &AppJoin, one: &str, many: &str) -> String {
    match a {
        AppJoin::Joined { got } => fill(
            "plenty_core_joining_joined",
            &[&plural(*got as u64, one, many)],
        ),
        AppJoin::Getting {
            so_far,
            of: Some(of),
        } => fill(
            "plenty_core_joining_getting_of",
            &[&count(*so_far as u64), &count((*of).max(*so_far) as u64)],
        ),
        AppJoin::Getting { so_far, of: None } => {
            fill("plenty_core_joining_getting", &[&count(*so_far as u64)])
        }
        AppJoin::Stopped { problem, .. } => fill("plenty_core_joining_stopped", &[problem]),
        AppJoin::NotJoined => word("plenty_core_joining_not_joined").to_string(),
        AppJoin::NotHere => word("plenty_core_joining_not_here").to_string(),
    }
}

/// The page's title and its line: "Getting your things", "From The Rivers. You can use the apps while this runs."
pub fn page_words(house: &str) -> (String, String) {
    (
        word("plenty_core_joining_title").to_string(),
        fill("plenty_core_joining_line", &[house]),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use plenty_sync::join_progress::joining;

    #[test]
    fn the_card_as_drawn() {
        // the redesign's page 32, made up: three joined, one installing
        let apps = [
            AppJoin::Joined { got: 212 },
            AppJoin::Joined { got: 954 },
            AppJoin::Joined { got: 38 },
            AppJoin::NotHere,
        ];
        let c = card(&joining(&apps), None);
        assert_eq!(c.title, "3 of 4 apps joined");
        assert_eq!(c.left_line, "1,204 of 1,204 things");
        assert_eq!(c.right_line, "");
        assert!((c.fraction - 0.75).abs() < 1e-6);
        let (title, line) = page_words("The Rivers");
        assert_eq!(title, "Getting your things");
        assert_eq!(
            line,
            "From The Rivers. You can use the apps while this runs."
        );
    }

    #[test]
    fn counts_without_a_total_and_time_left() {
        let apps = [AppJoin::Getting {
            so_far: 1,
            of: None,
        }];
        let c = card(&joining(&apps), Some(20));
        assert_eq!(c.title, "0 of 1 app joined");
        assert_eq!(c.left_line, "1 thing so far");
        assert_eq!(c.right_line, "About 20 s left");
        assert_eq!(card(&joining(&apps), Some(3)).right_line, "About 5 s left");
        assert_eq!(
            card(&joining(&apps), Some(130)).right_line,
            "About 3 min left"
        );
        // everything in: no time left shown
        assert_eq!(
            card(&joining(&[AppJoin::Joined { got: 1 }]), Some(0)).right_line,
            ""
        );
        assert_eq!(seconds_left(100, Some(300), 10_000), Some(20));
        assert_eq!(seconds_left(0, Some(300), 10_000), None);
        assert_eq!(seconds_left(100, None, 10_000), None);
    }

    #[test]
    fn each_apps_line() {
        assert_eq!(
            app_line(&AppJoin::Joined { got: 1 }, "list", "lists"),
            "Joined · 1 list"
        );
        assert_eq!(
            app_line(
                &AppJoin::Getting {
                    so_far: 800,
                    of: Some(1020)
                },
                "event",
                "events"
            ),
            "Getting · 800 of 1,020"
        );
        assert_eq!(
            app_line(
                &AppJoin::Getting {
                    so_far: 800,
                    of: None
                },
                "event",
                "events"
            ),
            "Getting · 800 so far"
        );
        assert_eq!(
            app_line(
                &AppJoin::Stopped {
                    so_far: 1,
                    of: None,
                    problem: "Can't reach the server.".into()
                },
                "note",
                "notes"
            ),
            "Stopped · Can't reach the server."
        );
        assert_eq!(
            app_line(&AppJoin::NotJoined, "note", "notes"),
            "Not joined yet"
        );
    }
}
