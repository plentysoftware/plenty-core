//! Locked containers, on the phone (Plenty Bookmarks' locked folders, handover §7.5 and §12.1 #6; Wallet's ID cards
//! and Gallery's locked album may share it): which containers are open after the fingerprint, face or PIN, and for
//! how long; they lock again by themselves. While locked they're hidden from search (and from lists, if the person
//! asks). The sealing itself is `plenty_crypto::container`; the prompt is the shell's `biometric::unlock`.

use std::collections::{HashMap, HashSet};

/// The choices for "Lock again after", in seconds: straight away, 1 minute, 5 minutes.
pub const AFTER: [i64; 3] = [0, 60, 300];

/// Which containers are open, until when.
#[derive(Debug, Clone, Default)]
pub struct Opened {
    until: HashMap<String, i64>,
}

impl Opened {
    /// Opens a container after the prompt said yes: open until `now + secs` (straight away: until the app is left).
    pub fn open(&mut self, id: &str, now: i64, secs: i64) {
        let until = if secs <= 0 {
            i64::MAX
        } else {
            now + secs * 1000
        };
        self.until.insert(id.to_string(), until);
    }

    /// Whether a container is open now.
    pub fn is_open(&self, id: &str, now: i64) -> bool {
        self.until.get(id).is_some_and(|u| now < *u)
    }

    /// The app was left: "straight away" containers lock now; the rest keep their time from now.
    pub fn left(&mut self, now: i64, secs: i64) {
        if secs <= 0 {
            self.until.clear();
        } else {
            for u in self.until.values_mut() {
                *u = (*u).min(now + secs * 1000);
            }
        }
    }

    /// Locks every container now.
    pub fn lock_all(&mut self) {
        self.until.clear();
    }

    /// The containers open now.
    pub fn open_now(&self, now: i64) -> HashSet<String> {
        self.until
            .iter()
            .filter(|(_, u)| now < **u)
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// Of `locked`, the ones closed now (to leave out of search).
    pub fn closed<'a>(
        &self,
        locked: impl IntoIterator<Item = &'a str>,
        now: i64,
    ) -> HashSet<String> {
        locked
            .into_iter()
            .filter(|id| !self.is_open(id, now))
            .map(str::to_string)
            .collect()
    }
}

/// The "Lock again after" choice's words.
pub fn after_words(secs: i64) -> String {
    crate::words::word(match secs {
        s if s <= 0 => "plenty_core_lock_straight_away",
        s if s <= 60 => "plenty_core_lock_1_minute",
        _ => "plenty_core_lock_5_minutes",
    })
    .to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn open_for_a_while() {
        let mut o = Opened::default();
        o.open("f", 1000, 60);
        assert!(o.is_open("f", 1000));
        assert!(o.is_open("f", 60_999));
        assert!(!o.is_open("f", 61_000));
        assert!(!o.is_open("g", 1000));
        assert_eq!(o.closed(["f", "g"], 2000), ["g".to_string()].into());
        o.open("s", 0, 0);
        assert!(o.is_open("s", i64::MAX - 1));
        o.left(5000, 0);
        assert!(!o.is_open("s", 5001));
        o.open("f", 0, 300);
        o.left(1000, 60);
        assert!(!o.is_open("f", 61_001));
        o.open("f", 0, 300);
        o.lock_all();
        assert!(o.open_now(0).is_empty());
        assert_eq!(after_words(60), "1 minute");
    }
}
