//! A link check's outcome (Plenty Bookmarks handover §8.5). The app asks with `HEAD`, then `GET` if `HEAD` isn't
//! allowed ([`use_get`]), following redirects one hop at a time, and hands the answers here.
//!
//! - **Working:** a 2xx after redirects that stay on the same address (ignoring http→https and `www.`).
//! - **Moved:** a permanent redirect (301 or 308) to somewhere else, or a final address on another website.
//! - **Broken:** 404 or 410, or a name that doesn't exist. No answer three checks in a row also counts as broken,
//!   which the app counts ([`NO_ANSWERS_TO_BROKEN`]).
//! - **Working, couldn't check:** 401, 403, 429 and 5xx (never broken).
//!
//! Also the Wayback Machine's addresses, for a dead link's copy (only when the person turns archive.org on).

use serde_json::Value;

use crate::matchkey::match_key;

/// No answer this many checks in a row and a link is broken.
pub const NO_ANSWERS_TO_BROKEN: u32 = 3;
/// Checks running at once at most.
pub const AT_ONCE: usize = 4;
/// Least time between two checks on the same website, in milliseconds.
pub const SAME_SITE_GAP_MS: i64 = 1000;

/// One answer on the way: its status, and where it pointed if it was a redirect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hop {
    /// The address asked.
    pub url: String,
    /// The HTTP status.
    pub status: u16,
    /// `Location`, made whole, for a redirect.
    pub location: Option<String>,
}

/// What asking gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The answers, in order; the last is the final one.
    Answers(Vec<Hop>),
    /// The website's name doesn't exist.
    NoSuchName,
    /// No answer (timed out, refused, cut off).
    NoAnswer,
}

/// A check's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It works.
    Working,
    /// It answered, but wouldn't say (a sign-in, too many requests, the server's own trouble): never broken.
    Unsure,
    /// It moved here.
    Moved(String),
    /// It's gone.
    Broken,
    /// Nothing answered this time.
    NoAnswer,
}

impl Outcome {
    /// The `state` kept on the link (`working`, `unsure`, `moved`, `broken`); `None` for no answer (counted).
    pub fn state(&self) -> Option<&'static str> {
        match self {
            Outcome::Working => Some("working"),
            Outcome::Unsure => Some("unsure"),
            Outcome::Moved(_) => Some("moved"),
            Outcome::Broken => Some("broken"),
            Outcome::NoAnswer => None,
        }
    }
}

/// Whether a `HEAD` answer means asking again with `GET`.
pub fn use_get(status: u16) -> bool {
    matches!(status, 400 | 403 | 405 | 501)
}

fn host(u: &str) -> String {
    crate::clean::host_of(u)
}

/// The outcome of a check of `address`.
///
/// ```
/// use plenty_links::check::{outcome, Asked, Hop, Outcome};
/// let a = Asked::Answers(vec![Hop { url: "https://e.com/a".into(), status: 404, location: None }]);
/// assert_eq!(outcome("https://e.com/a", &a), Outcome::Broken);
/// ```
pub fn outcome(address: &str, asked: &Asked) -> Outcome {
    let hops = match asked {
        Asked::NoSuchName => return Outcome::Broken,
        Asked::NoAnswer => return Outcome::NoAnswer,
        Asked::Answers(h) => h,
    };
    let Some(last) = hops.last() else {
        return Outcome::NoAnswer;
    };
    match last.status {
        404 | 410 => return Outcome::Broken,
        401 | 403 | 429 | 500..=599 => return Outcome::Unsure,
        200..=299 => {}
        _ => return Outcome::Unsure,
    }
    let start = match_key(address);
    for h in hops {
        if matches!(h.status, 301 | 308) {
            if let Some(to) = &h.location {
                if match_key(to) != start {
                    let final_url = last.url.clone();
                    return Outcome::Moved(final_url);
                }
            }
        }
    }
    if host(&last.url) != host(address) {
        return Outcome::Moved(last.url.clone());
    }
    Outcome::Working
}

/// The Wayback Machine's question for the newest copy of an address.
pub fn wayback_lookup(address: &str) -> String {
    let q: String = url::form_urlencoded::byte_serialize(address.as_bytes()).collect();
    format!("https://archive.org/wayback/available?url={q}")
}

/// The Wayback Machine's answer: the newest copy's address, if it has one that worked.
///
/// ```
/// let a = r#"{"archived_snapshots":{"closest":{"available":true,"url":"http://web.archive.org/web/2024/https://e.com/","status":"200"}}}"#;
/// assert_eq!(plenty_links::check::wayback_copy(a).as_deref(), Some("https://web.archive.org/web/2024/https://e.com/"));
/// ```
pub fn wayback_copy(answer: &str) -> Option<String> {
    let v: Value = serde_json::from_str(answer).ok()?;
    let c = v.get("archived_snapshots")?.get("closest")?;
    if c.get("available").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    if c.get("status")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.starts_with('2'))
    {
        return None;
    }
    let u = c.get("url")?.as_str()?;
    Some(match u.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => u.to_string(),
    })
}

/// The Wayback Machine's address for saving a page (Settings › Page copies › Also send to the Wayback Machine).
pub fn wayback_save(address: &str) -> String {
    format!("https://web.archive.org/save/{address}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hop(url: &str, status: u16, location: Option<&str>) -> Hop {
        Hop {
            url: url.into(),
            status,
            location: location.map(str::to_string),
        }
    }

    fn one(status: u16) -> Outcome {
        outcome(
            "https://e.com/a",
            &Asked::Answers(vec![hop("https://e.com/a", status, None)]),
        )
    }

    #[test]
    fn every_status() {
        for s in [200, 201, 203, 204, 206, 299] {
            assert_eq!(one(s), Outcome::Working, "{s}");
        }
        for s in [404, 410] {
            assert_eq!(one(s), Outcome::Broken, "{s}");
        }
        for s in [401, 403, 429, 500, 502, 503, 504, 520, 599] {
            assert_eq!(one(s), Outcome::Unsure, "{s}");
        }
        for s in [400, 405, 418, 451, 300, 304, 100] {
            assert_eq!(one(s), Outcome::Unsure, "{s}");
        }
        assert_eq!(
            outcome("https://e.com/a", &Asked::NoSuchName),
            Outcome::Broken
        );
        assert_eq!(
            outcome("https://e.com/a", &Asked::NoAnswer),
            Outcome::NoAnswer
        );
        assert_eq!(
            outcome("https://e.com/a", &Asked::Answers(vec![])),
            Outcome::NoAnswer
        );
    }

    #[test]
    fn redirects() {
        // http → https and www. are the same address
        let same = Asked::Answers(vec![
            hop("http://e.com/a", 301, Some("https://www.e.com/a/")),
            hop("https://www.e.com/a/", 200, None),
        ]);
        assert_eq!(outcome("http://e.com/a", &same), Outcome::Working);
        // a permanent move to another page
        let moved = Asked::Answers(vec![
            hop("https://e.com/a", 308, Some("https://e.com/b")),
            hop("https://e.com/b", 200, None),
        ]);
        assert_eq!(
            outcome("https://e.com/a", &moved),
            Outcome::Moved("https://e.com/b".into())
        );
        // a temporary redirect on the same website is still working
        let temp = Asked::Answers(vec![
            hop("https://e.com/a", 302, Some("https://e.com/login?next=a")),
            hop("https://e.com/login?next=a", 200, None),
        ]);
        assert_eq!(outcome("https://e.com/a", &temp), Outcome::Working);
        // ending on another website is a move, even by a temporary redirect
        let away = Asked::Answers(vec![
            hop("https://old.example/a", 302, Some("https://new.example/a")),
            hop("https://new.example/a", 200, None),
        ]);
        assert_eq!(
            outcome("https://old.example/a", &away),
            Outcome::Moved("https://new.example/a".into())
        );
        // a move that ends at a dead page is broken
        let dead = Asked::Answers(vec![
            hop("https://e.com/a", 301, Some("https://e.com/b")),
            hop("https://e.com/b", 404, None),
        ]);
        assert_eq!(outcome("https://e.com/a", &dead), Outcome::Broken);
    }

    #[test]
    fn head_then_get() {
        assert!(use_get(405));
        assert!(use_get(501));
        assert!(!use_get(200));
        assert!(!use_get(404));
    }

    #[test]
    fn wayback() {
        assert_eq!(
            wayback_lookup("https://e.com/a?b=1"),
            "https://archive.org/wayback/available?url=https%3A%2F%2Fe.com%2Fa%3Fb%3D1"
        );
        assert_eq!(wayback_copy(r#"{"archived_snapshots":{}}"#), None);
        assert_eq!(wayback_copy("not json"), None);
        assert_eq!(
            wayback_copy(
                r#"{"archived_snapshots":{"closest":{"available":true,"url":"https://w/x","status":"404"}}}"#
            ),
            None
        );
        assert_eq!(
            wayback_save("https://e.com/"),
            "https://web.archive.org/save/https://e.com/"
        );
    }
}
