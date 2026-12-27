//! What a QR code from the server's web page holds, and the order to try addresses in (the Kotlin
//! `ConnectProtocol`): `plentyconnect://join?s=<server id>&c=<code>&k=<fingerprint>&h=<home>&a=<away>&t=<home certificate>`.
//!
//! ```
//! use plenty_sync::link::JoinLink;
//! let l = JoinLink::parse("plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP&h=http%3A%2F%2F192.168.1.20%3A8787").unwrap();
//! assert_eq!(l.home.as_deref(), Some("http://192.168.1.20:8787"));
//! assert!(l.away.is_none());
//! ```

use crate::net::{is_local, parse_url};

/// What a join QR code holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinLink {
    /// The server's id (`srv_` and 16 characters).
    pub server_id: String,
    /// The one-use join code.
    pub code: String,
    /// The address at home, if it's a safe one.
    pub home: Option<String>,
    /// The address away from home (always https), if any.
    pub away: Option<String>,
    /// The server key's fingerprint (0.2.0 on).
    pub fingerprint: Option<String>,
    /// The home server's own certificate's SHA-256 (`t`, Plenty Connect 0.36.0 on), 64 lower-case hex letters,
    /// pinned for the home address ([`crate::pin`]); `None` when the link has none or it isn't one.
    pub home_cert: Option<String>,
}

fn id_chars(s: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Decodes `%xx` and `+` as a form does; `None` if a `%` isn't followed by two hex digits or the text isn't UTF-8.
pub(crate) fn form_decode_pub(s: &str) -> Option<String> {
    form_decode(s)
}

fn form_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        match c {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            _ => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Encodes text for a query as Java's `URLEncoder` does (space as `+`).
///
/// ```
/// assert_eq!(plenty_sync::link::form_encode("0.1 beta/2"), "0.1+beta%2F2");
/// ```
pub fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => {
                out.push(char::from(b))
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl JoinLink {
    /// Reads a join link, or `None` if it isn't one (or has no address the phone may use).
    pub fn parse(text: &str) -> Option<JoinLink> {
        let text = text.trim();
        if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return None;
        }
        let (scheme, after) = text.split_once("://")?;
        if !scheme.eq_ignore_ascii_case("plentyconnect") {
            return None;
        }
        let (before_query, query) = after.split_once('?')?;
        let query = query.split('#').next().unwrap_or("");
        let host = before_query.split('/').next().unwrap_or("");
        if host != "join" {
            return None;
        }
        let mut q: Vec<(&str, String)> = Vec::new();
        for part in query.split('&') {
            let Some(i) = part.find('=') else { continue };
            if i == 0 {
                continue;
            }
            let (k, v) = part.split_at(i);
            let v = form_decode(v.get(1..).unwrap_or(""))?;
            // a key named twice keeps its last value, as Kotlin's toMap does
            q.retain(|(kk, _)| *kk != k);
            q.push((k, v));
        }
        let get = |k: &str| q.iter().find(|(kk, _)| *kk == k).map(|(_, v)| v.clone());
        let s = get("s")?;
        let c = get("c")?;
        if !(s.starts_with("srv_") && s.len() == 20 && id_chars(&s, 20, 20))
            || !id_chars(&c, 16, 64)
        {
            return None;
        }
        let home = get("h").filter(|h| ok_address(h, false));
        let away = get("a").filter(|a| ok_address(a, true));
        if home.is_none() && away.is_none() {
            return None;
        }
        let fingerprint = get("k").filter(|k| id_chars(k, 43, 43));
        let home_cert = get("t").and_then(|t| crate::pin::normalise(&t));
        Some(JoinLink {
            server_id: s,
            code: c,
            home,
            away,
            fingerprint,
            home_cert,
        })
    }

    /// Reads a join link however it came (Plenty Core 0.33.0, the one Join Plenty Connect flow): a QR code's text
    /// exactly as scanned, or a paste, which may carry more round it ("Join my server: plentyconnect://join?…",
    /// the link in quotes or angle brackets, spaces or a new line at either end). Both give the same join, or `None`
    /// when there's no join link in it.
    ///
    /// ```
    /// use plenty_sync::link::JoinLink;
    /// let scanned = "plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP&h=http%3A%2F%2F192.168.1.20%3A8787";
    /// let pasted = format!("Join our server:\n<{scanned}>.\n");
    /// assert_eq!(JoinLink::read(scanned), JoinLink::read(&pasted));
    /// assert!(JoinLink::read(scanned).is_some());
    /// assert!(JoinLink::read("https://example.com").is_none());
    /// ```
    pub fn read(text: &str) -> Option<JoinLink> {
        if let Some(l) = JoinLink::parse(text) {
            return Some(l);
        }
        // the first word that starts as a join link does, cut from whatever is round it
        let lower = text.to_ascii_lowercase();
        let at = lower.find("plentyconnect://")?;
        let rest = text.get(at..)?;
        let end = rest
            .find(|c: char| c.is_whitespace() || c.is_control() || "\"'<>`".contains(c))
            .unwrap_or(rest.len());
        let word = rest.get(..end)?;
        // a sentence's full stop or comma after the link isn't part of it
        let word = word.trim_end_matches(['.', ',', ';', ')', ']', '!', '?']);
        JoinLink::parse(word)
    }
}

/// Phones only use http:// at home; away from home is always https://.
///
/// ```
/// use plenty_sync::link::ok_address;
/// assert!(ok_address("http://192.168.1.20:8787", false));
/// assert!(!ok_address("http://192.168.1.20:8787", true));
/// assert!(ok_address("https://home.example.com", true));
/// ```
pub fn ok_address(address: &str, away: bool) -> bool {
    let Some(u) = parse_url(address) else {
        return false;
    };
    if away {
        u.scheme == "https"
    } else {
        u.scheme == "https" || (u.scheme == "http" && is_local(&u.host))
    }
}

/// Addresses to try, home first, then away; or the one that worked last time first.
///
/// ```
/// use plenty_sync::link::address_order;
/// assert_eq!(address_order(Some("h"), Some("a"), Some("a")), vec!["a", "h"]);
/// ```
pub fn address_order(
    home: Option<&str>,
    away: Option<&str>,
    last_worked: Option<&str>,
) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for a in [home, away].into_iter().flatten() {
        if !all.iter().any(|x| x == a) {
            all.push(a.to_string());
        }
    }
    match last_worked {
        Some(l) if all.iter().any(|x| x == l) => {
            let mut out = vec![l.to_string()];
            out.extend(all.into_iter().filter(|x| x != l));
            out
        }
        _ => all,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const S: &str = "srv_AAAAAAAAAAAAAAAA";

    #[test]
    fn join_links() {
        let ok = format!("plentyconnect://join?s={S}&c=ABCDEFGHIJKLMNOP&k={}&h=http://nas.lan:8787&a=https://x.example", "A".repeat(43));
        let l = JoinLink::parse(&ok).unwrap();
        assert_eq!(l.away.as_deref(), Some("https://x.example"));
        assert_eq!(l.fingerprint.unwrap().len(), 43);
        assert!(JoinLink::parse(&ok.replace("join?", "other?")).is_none());
        assert!(JoinLink::parse(&format!(
            "plentyconnect://join?s={S}&c=short&h=http://nas.lan"
        ))
        .is_none());
        assert!(
            JoinLink::parse(&format!(
                "plentyconnect://join?s={S}&c=ABCDEFGHIJKLMNOP&h=http://example.com"
            ))
            .is_none(),
            "http away from home"
        );
        assert!(JoinLink::parse(&format!(
            "plentyconnect://join?s={S}&c=ABCDEFGHIJKLMNOP&h=%zz"
        ))
        .is_none());
        let bad_k = JoinLink::parse(&format!(
            "PLENTYCONNECT://join?s={S}&c=ABCDEFGHIJKLMNOP&k=short&a=https://x.example"
        ))
        .unwrap();
        assert!(bad_k.fingerprint.is_none());
        assert!(bad_k.home_cert.is_none());
    }

    #[test]
    fn the_home_certificate_comes_with_the_link() {
        // Plenty Connect 0.36.0 (SEC-09) sends `t` as the admin typed it, colons and all, form-encoded
        let typed = "AB:".repeat(31) + "AB";
        let l = JoinLink::parse(&format!(
            "plentyconnect://join?s={S}&c=ABCDEFGHIJKLMNOP&h=https%3A%2F%2Fnas.example.org%3A8787&t={}",
            form_encode(&typed)
        ))
        .unwrap();
        assert_eq!(l.home_cert.as_deref(), Some("ab".repeat(32).as_str()));
        let plain = JoinLink::parse(&format!(
            "plentyconnect://join?s={S}&c=ABCDEFGHIJKLMNOP&h=https%3A%2F%2Fnas.example.org&t={}",
            "0f".repeat(32)
        ))
        .unwrap();
        assert_eq!(plain.home_cert, Some("0f".repeat(32)));
        let not_one = JoinLink::parse(&format!(
            "plentyconnect://join?s={S}&c=ABCDEFGHIJKLMNOP&h=https%3A%2F%2Fnas.example.org&t=1234"
        ))
        .unwrap();
        assert!(not_one.home_cert.is_none(), "a short `t` is no pin");
    }

    #[test]
    fn a_scanned_code_and_a_pasted_link_join_the_same() {
        let scanned = format!(
            "plentyconnect://join?s={S}&c=ABCDEFGHIJKLMNOP&k={}&h=http%3A%2F%2F192.168.1.20%3A8787&a=https%3A%2F%2Fx.example",
            "A".repeat(43)
        );
        let from_scan = JoinLink::read(&scanned).unwrap();
        for pasted in [
            scanned.clone(),
            format!("  {scanned}\n"),
            format!("\"{scanned}\""),
            format!("<{scanned}>"),
            format!("Join our Plenty Connect: {scanned}. See you there!"),
            format!("Here it is,\n{scanned}\nthanks"),
            scanned.replacen("plentyconnect://", "PlentyConnect://", 1),
        ] {
            assert_eq!(
                JoinLink::read(&pasted).as_ref(),
                Some(&from_scan),
                "{pasted}"
            );
        }
        // nothing that isn't a join link, even when it starts like one
        for bad in [
            "",
            "   ",
            "https://x.example/join?s=srv_AAAAAAAAAAAAAAAA&c=ABCDEFGHIJKLMNOP",
            "plentyconnect://join?s=srv_AAAAAAAAAAAAAAAA",
            "plentyconnect://",
            "see plentyconnect:// later",
        ] {
            assert!(JoinLink::read(bad).is_none(), "{bad}");
        }
    }
}
