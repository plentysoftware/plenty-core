//! What this app sent (always there in Privacy and security, for apps that reach outside services): every outside
//! address the app reached in the last month, how often and when. Kept on the phone in the app's own folder, never
//! synced or sent. Nothing personal: only the address's host ("api.open-meteo.com"), never the path, the question
//! asked, a place or a name. `plenty_sync::outside` notes each outside fetch through the app's recorder, which
//! calls [`record_in`].
//!
//! ```
//! use plenty_privacy::sent::SentLog;
//! let mut log = SentLog::default();
//! log.record("https://api.open-meteo.com/v1/forecast?latitude=-33.87", 1_000);
//! log.record("api.open-meteo.com", 2_000);
//! let list = log.summary();
//! assert_eq!(list[0].host, "api.open-meteo.com");
//! assert_eq!(list[0].times, 2);
//! assert_eq!(list[0].last, 2_000);
//! ```

use std::path::Path;

use serde_json::{json, Value};

/// How long things stay (31 days).
pub const KEEP_MS: i64 = 31 * 86_400_000;
/// The most addresses kept (the least recent go first).
pub const MAX_HOSTS: usize = 500;
const DAY_MS: i64 = 86_400_000;

/// One address, summed up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// The host.
    pub host: String,
    /// How many times in the month.
    pub times: u32,
    /// The first time in the month (ms since 1970).
    pub first: i64,
    /// The last time (ms since 1970).
    pub last: i64,
    /// Times on each day, newest first: (the day as days since 1970, times).
    pub days: Vec<(i64, u32)>,
}

/// The log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SentLog {
    // (host, day, times, first ms that day, last ms that day)
    rows: Vec<(String, i64, u32, i64, i64)>,
}

/// The host of an address, lower case, without user, port or path; "" when there's none. A bare host is taken as
/// it is.
///
/// ```
/// assert_eq!(plenty_privacy::sent::host("https://me@Tiles.Example.org:8443/a/b?q=1"), "tiles.example.org");
/// assert_eq!(plenty_privacy::sent::host("[fd00::1]:443"), "fd00::1");
/// ```
pub fn host(address: &str) -> String {
    let a = address.trim();
    let rest = a.split_once("://").map_or(a, |(_, r)| r);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
    let h = if let Some(v6) = auth.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        auth.split(':').next().unwrap_or("")
    };
    let h = h.trim_end_matches('.').to_ascii_lowercase();
    if h.len() > 253
        || !h
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b':')
    {
        return String::new();
    }
    h
}

impl SentLog {
    /// Notes one visit to `address` (only its host is kept) at `now_ms`, and forgets anything over a month old.
    pub fn record(&mut self, address: &str, now_ms: i64) {
        let h = host(address);
        if h.is_empty() {
            return;
        }
        let day = now_ms.div_euclid(DAY_MS);
        match self.rows.iter_mut().find(|r| r.0 == h && r.1 == day) {
            Some(r) => {
                r.2 = r.2.saturating_add(1);
                r.3 = r.3.min(now_ms);
                r.4 = r.4.max(now_ms);
            }
            None => self.rows.push((h, day, 1, now_ms, now_ms)),
        }
        self.forget_old(now_ms);
    }

    /// Forgets anything over a month old, and the least recent addresses beyond [`MAX_HOSTS`].
    pub fn forget_old(&mut self, now_ms: i64) {
        let oldest = now_ms.saturating_sub(KEEP_MS);
        self.rows.retain(|r| r.4 >= oldest);
        let summary = self.summary();
        if summary.len() > MAX_HOSTS {
            let keep: Vec<&str> = summary
                .iter()
                .take(MAX_HOSTS)
                .map(|s| s.host.as_str())
                .collect();
            let keep: Vec<String> = keep.into_iter().map(str::to_string).collect();
            self.rows.retain(|r| keep.contains(&r.0));
        }
    }

    /// Every address, the most recent first.
    pub fn summary(&self) -> Vec<Sent> {
        let mut out: Vec<Sent> = Vec::new();
        for (h, day, times, first, last) in &self.rows {
            match out.iter_mut().find(|s| &s.host == h) {
                Some(s) => {
                    s.times = s.times.saturating_add(*times);
                    s.first = s.first.min(*first);
                    s.last = s.last.max(*last);
                    s.days.push((*day, *times));
                }
                None => out.push(Sent {
                    host: h.clone(),
                    times: *times,
                    first: *first,
                    last: *last,
                    days: vec![(*day, *times)],
                }),
            }
        }
        for s in &mut out {
            s.days.sort_by_key(|d| std::cmp::Reverse(d.0));
        }
        out.sort_by(|a, b| b.last.cmp(&a.last).then(a.host.cmp(&b.host)));
        out
    }

    /// Forgets everything (Clear this list).
    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// As JSON, for the app's folder.
    pub fn to_json(&self) -> Value {
        let rows: Vec<Value> = self
            .rows
            .iter()
            .map(|(h, d, t, f, l)| json!([h, d, t, f, l]))
            .collect();
        json!({ "v": 1, "rows": rows })
    }

    /// From [`SentLog::to_json`]'s JSON; anything it can't read is left out.
    pub fn from_json(v: &Value) -> SentLog {
        let rows = v
            .get("rows")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        let h = host(r.get(0)?.as_str()?);
                        if h.is_empty() {
                            return None;
                        }
                        Some((
                            h,
                            r.get(1)?.as_i64()?,
                            u32::try_from(r.get(2)?.as_u64()?).ok()?,
                            r.get(3)?.as_i64()?,
                            r.get(4)?.as_i64()?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        SentLog { rows }
    }

    /// Reads the log kept at `path` (an empty one when there's none or it can't be read).
    pub fn load(path: &Path) -> SentLog {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map(|v| SentLog::from_json(&v))
            .unwrap_or_default()
    }

    /// Keeps the log at `path` (written beside it, then moved over, so a crash never leaves half a file).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_json().to_string())?;
        std::fs::rename(&tmp, path)
    }
}

/// Notes one visit in the log kept at `path` (what the app's recorder for `plenty_sync::outside` calls).
pub fn record_in(path: &Path, address: &str, now_ms: i64) -> std::io::Result<()> {
    let mut log = SentLog::load(path);
    log.record(address, now_ms);
    log.save(path)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_month_is_kept_and_no_more() {
        let mut log = SentLog::default();
        log.record("https://a.example/x", 0);
        log.record("https://b.example/x", 10 * DAY_MS);
        log.record("https://b.example/y", 10 * DAY_MS + 5);
        log.record("https://c.example/", 32 * DAY_MS);
        let s = log.summary();
        let hosts: Vec<&str> = s.iter().map(|x| x.host.as_str()).collect();
        assert_eq!(hosts, vec!["c.example", "b.example"]);
        assert_eq!(s[1].times, 2);
    }

    #[test]
    fn nothing_personal_is_kept() {
        let mut log = SentLog::default();
        log.record("https://api.example/forecast?lat=-33.87&name=Declan", 1);
        let text = log.to_json().to_string();
        assert!(!text.contains("33.87") && !text.contains("Declan") && !text.contains("forecast"));
        log.record("not a host!", 2);
        log.record("", 2);
        assert_eq!(log.summary().len(), 1);
    }

    #[test]
    fn it_survives_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sent.json");
        record_in(&p, "https://x.example/", 100).unwrap();
        record_in(&p, "https://x.example/", 200).unwrap();
        let s = SentLog::load(&p).summary();
        assert_eq!((s[0].times, s[0].first, s[0].last), (2, 100, 200));
        std::fs::write(&p, b"{broken").unwrap();
        assert!(SentLog::load(&p).summary().is_empty());
    }

    #[test]
    fn the_list_is_capped() {
        let mut log = SentLog::default();
        for i in 0..(MAX_HOSTS + 20) {
            log.record(&format!("h{i}.example"), i as i64);
        }
        let s = log.summary();
        assert_eq!(s.len(), MAX_HOSTS);
        assert_eq!(s[0].host, format!("h{}.example", MAX_HOSTS + 19));
    }
}
