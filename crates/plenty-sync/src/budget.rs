//! A call budget for a rate-limited free API (Plenty Refuel's NSW Fuel API, 2,500 calls a month; Refuel handover
//! §12.1 item 5): calls counted per key per calendar month, kept in a small file beside the app's other state, and
//! a "slow down" signal that spaces what's left of the month's calls over what's left of the month.
//!
//! Keys themselves are never kept here: the caller names each key by an id that doesn't give it away (a short hash).
//! The month and the time left in it come from the caller, in whichever zone the API's month runs.
//!
//! ```
//! use plenty_sync::budget::{CallBudget, Spacing};
//! let mut b = CallBudget::new(2500, 2400);
//! b.spend("k1", "2026-12", 1);
//! assert_eq!(b.used("k1", "2026-12"), 1);
//! assert_eq!(b.used("k1", "2027-01"), 0, "a new month starts again");
//! // 30 minutes wanted, 15 days and 1,000 calls left: 30 minutes is fine
//! let s = b.spacing("k1", "2026-12", 15 * 86_400_000, 30 * 60_000, 1);
//! assert!(!s.slowed && !s.stopped);
//! ```

use std::collections::BTreeMap;

use serde_json::{json, Value};

/// What's been spent, per key, in its newest month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallBudget {
    /// The API's own limit a month (NSW: 2,500).
    pub limit: u32,
    /// What this app aims to stay under, leaving room for mistakes (NSW: 2,400).
    pub target: u32,
    months: BTreeMap<String, (String, u32)>,
}

/// How far apart refreshes should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spacing {
    /// Wait at least this long between refreshes (ms).
    pub every_ms: i64,
    /// Slower than the person asked for, to keep within the month ("NSW: slowed to save this month's calls").
    pub slowed: bool,
    /// Nothing left this month: no more calls until it ends.
    pub stopped: bool,
}

impl CallBudget {
    /// A new, empty budget.
    pub fn new(limit: u32, target: u32) -> CallBudget {
        CallBudget {
            limit,
            target: target.min(limit),
            months: BTreeMap::new(),
        }
    }

    /// Calls spent on `key` in `month` ("2026-12").
    pub fn used(&self, key: &str, month: &str) -> u32 {
        match self.months.get(key) {
            Some((m, n)) if m == month => *n,
            _ => 0,
        }
    }

    /// Calls left under the target this month.
    pub fn left(&self, key: &str, month: &str) -> u32 {
        self.target.saturating_sub(self.used(key, month))
    }

    /// Counts `n` calls made. A new month starts the count again.
    pub fn spend(&mut self, key: &str, month: &str, n: u32) {
        let e = self
            .months
            .entry(key.to_string())
            .or_insert_with(|| (month.to_string(), 0));
        if e.0 != month {
            *e = (month.to_string(), 0);
        }
        e.1 = e.1.saturating_add(n);
    }

    /// Whether `n` more calls fit under the target this month (the hard stop).
    pub fn can_spend(&self, key: &str, month: &str, n: u32) -> bool {
        self.used(key, month).saturating_add(n) <= self.target
    }

    /// How far apart refreshes should be: what's left of the month spread evenly over the calls left (each refresh
    /// costing `per_refresh` calls), never closer than `wanted_ms`.
    pub fn spacing(
        &self,
        key: &str,
        month: &str,
        ms_left: i64,
        wanted_ms: i64,
        per_refresh: u32,
    ) -> Spacing {
        let refreshes_left = i64::from(self.left(key, month) / per_refresh.max(1));
        let ms_left = ms_left.max(0);
        if refreshes_left == 0 {
            return Spacing {
                every_ms: ms_left.max(wanted_ms),
                slowed: true,
                stopped: true,
            };
        }
        let even = ms_left / refreshes_left;
        if even > wanted_ms {
            Spacing {
                every_ms: even,
                slowed: true,
                stopped: false,
            }
        } else {
            Spacing {
                every_ms: wanted_ms,
                slowed: false,
                stopped: false,
            }
        }
    }

    /// The file's JSON.
    pub fn to_json(&self) -> String {
        let keys: serde_json::Map<String, Value> = self
            .months
            .iter()
            .map(|(k, (m, n))| (k.clone(), json!({ "month": m, "used": n })))
            .collect();
        json!({ "limit": self.limit, "target": self.target, "keys": keys }).to_string()
    }

    /// From the file's JSON; anything unreadable starts empty (never a crash), keeping `limit` and `target`.
    pub fn read(json: &str, limit: u32, target: u32) -> CallBudget {
        let mut b = CallBudget::new(limit, target);
        let Ok(v) = serde_json::from_str::<Value>(json) else {
            return b;
        };
        if let Some(keys) = v.get("keys").and_then(Value::as_object) {
            for (k, e) in keys {
                let m = e.get("month").and_then(Value::as_str);
                let n = e.get("used").and_then(Value::as_u64);
                if let (Some(m), Some(n)) = (m, n) {
                    b.months.insert(
                        k.clone(),
                        (m.to_string(), u32::try_from(n).unwrap_or(u32::MAX)),
                    );
                }
            }
        }
        b
    }
}

/// A short id for a key that doesn't give it away: the first 12 hex digits of its SHA-256.
pub fn key_id(key: &str) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(key.as_bytes());
    d.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400_000;
    const MIN: i64 = 60_000;

    #[test]
    fn counts_per_key_per_month() {
        let mut b = CallBudget::new(2500, 2400);
        b.spend("a", "2026-12", 3);
        b.spend("b", "2026-12", 1);
        b.spend("a", "2026-12", 2);
        assert_eq!(b.used("a", "2026-12"), 5);
        assert_eq!(b.left("a", "2026-12"), 2395);
        b.spend("a", "2027-01", 1);
        assert_eq!(b.used("a", "2027-01"), 1);
        assert_eq!(b.used("a", "2026-12"), 0, "only the newest month is kept");
        assert!(b.can_spend("b", "2026-12", 2399));
        assert!(!b.can_spend("b", "2026-12", 2400));
    }

    #[test]
    fn slows_down_near_the_end_of_the_calls() {
        let mut b = CallBudget::new(2500, 2400);
        // every 15 minutes for a 31-day month would be 2,976 calls: too many, so it slows
        let s = b.spacing("k", "2026-12", 31 * DAY, 15 * MIN, 1);
        assert!(s.slowed);
        assert!(s.every_ms > 15 * MIN && s.every_ms <= 19 * MIN);
        // every 30 minutes fits (1,488)
        assert!(!b.spacing("k", "2026-12", 31 * DAY, 30 * MIN, 1).slowed);
        // most of the month's calls gone with 10 days left
        b.spend("k", "2026-12", 2300);
        let s = b.spacing("k", "2026-12", 10 * DAY, 30 * MIN, 1);
        assert!(s.slowed && s.every_ms == 10 * DAY / 100);
        b.spend("k", "2026-12", 100);
        let s = b.spacing("k", "2026-12", 10 * DAY, 30 * MIN, 1);
        assert!(s.stopped && s.every_ms == 10 * DAY);
    }

    #[test]
    fn the_file_round_trips_and_bad_files_start_empty() {
        let mut b = CallBudget::new(2500, 2400);
        b.spend(&key_id("secret-key"), "2026-12", 42);
        let json = b.to_json();
        assert!(!json.contains("secret-key"), "keys are never kept");
        assert_eq!(CallBudget::read(&json, 2500, 2400), b);
        assert_eq!(
            CallBudget::read("nope", 2500, 2400),
            CallBudget::new(2500, 2400)
        );
        assert_eq!(key_id("x").len(), 12);
    }
}
