//! Taking tracking bits out of an address (Plenty Bookmarks handover §8.1). Only the query keys on the list go;
//! everything else stays exactly as it was typed or shared: the order of the other keys, their spelling and
//! percent-encoding, the path, the fragment and the case of the host.

/// Query keys that only track people, matched without regard to case. Keys starting `utm_` go too ([`is_tracking`]).
pub const TRACKING: [&str; 20] = [
    "fbclid",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "igshid",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_id",
    "wickedid",
    // Twitter's and X's "where this link was shared from" (Plenty News handover §8.2, branch news-core)
    "ref_src",
];

/// Websites where `si` is a sharing tracker (elsewhere it can mean anything, so it stays).
pub const SI_HOSTS: [&str; 3] = ["youtube.com", "youtu.be", "open.spotify.com"];

/// An address after cleaning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    /// The address without its tracking bits.
    pub url: String,
    /// Whether anything was taken out ("Tracking bits taken out").
    pub changed: bool,
}

/// The host of an address, lower-cased, without a leading `www.` (`""` when there's none).
pub fn host_of(url: &str) -> String {
    match url::Url::parse(url.trim()) {
        Ok(u) => u
            .host_str()
            .map(|h| h.to_ascii_lowercase())
            .map(|h| h.strip_prefix("www.").map(str::to_string).unwrap_or(h))
            .unwrap_or_default(),
        Err(_) => String::new(),
    }
}

fn si_tracks(host: &str) -> bool {
    let h = host.strip_prefix("m.").unwrap_or(host);
    SI_HOSTS
        .iter()
        .any(|s| h == *s || h.ends_with(&format!(".{s}")))
}

/// Whether a query key is a tracker on this host (`host` lower-cased, `www.` dropped).
///
/// ```
/// assert!(plenty_links::clean::is_tracking("UTM_Source", "example.com"));
/// assert!(plenty_links::clean::is_tracking("si", "youtu.be"));
/// assert!(!plenty_links::clean::is_tracking("si", "example.com"));
/// ```
pub fn is_tracking(key: &str, host: &str) -> bool {
    let k = percent_decode(key).to_ascii_lowercase();
    k.starts_with("utm_") || TRACKING.contains(&k.as_str()) || (k == "si" && si_tracks(host))
}

/// Undoes `%XX` in a query key (keys are compared decoded, so `%75tm_source` is still a tracker).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if c == b'%' {
            let hex = b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok());
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if c == b'+' { b' ' } else { c });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Takes the tracking keys out of an address's query, leaving everything else exactly as it was.
///
/// ```
/// let c = plenty_links::clean::clean("https://Example.com/a?id=7&utm_source=x&fbclid=y#top");
/// assert_eq!(c.url, "https://Example.com/a?id=7#top");
/// assert!(c.changed);
/// ```
pub fn clean(url: &str) -> Cleaned {
    let (before_frag, frag) = match url.find('#') {
        Some(i) => (url.get(..i).unwrap_or(url), url.get(i..).unwrap_or("")),
        None => (url, ""),
    };
    let Some(q) = before_frag.find('?') else {
        return Cleaned {
            url: url.to_string(),
            changed: false,
        };
    };
    let base = before_frag.get(..q).unwrap_or(before_frag);
    let query = before_frag.get(q + 1..).unwrap_or("");
    let host = host_of(url);
    let mut kept = Vec::new();
    let mut changed = false;
    for pair in query.split('&') {
        let key = pair.split('=').next().unwrap_or("");
        if !key.is_empty() && is_tracking(key, &host) {
            changed = true;
        } else {
            kept.push(pair);
        }
    }
    if !changed {
        return Cleaned {
            url: url.to_string(),
            changed: false,
        };
    }
    let mut out = base.to_string();
    let rest: Vec<&str> = kept.into_iter().filter(|p| !p.is_empty()).collect();
    if !rest.is_empty() {
        out.push('?');
        out.push_str(&rest.join("&"));
    }
    out.push_str(frag);
    Cleaned { url: out, changed }
}

/// Every address in a piece of text (a shared message with several links): `http` and `https` only, without
/// trailing punctuation, each once, in the order they appear.
///
/// ```
/// let found = plenty_links::clean::links_in("Try https://a.example/x, and (https://b.example/y).");
/// assert_eq!(found, vec!["https://a.example/x", "https://b.example/y"]);
/// ```
pub fn links_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let lower = text.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = next_start(&lower, at) {
        let rest = text.get(i..).unwrap_or("");
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''))
            .unwrap_or(rest.len());
        let mut cand = rest.get(..end).unwrap_or("");
        loop {
            let trimmed = cand.trim_end_matches(['.', ',', ';', ':', '!', '?']);
            let trimmed = if trimmed.ends_with(')')
                && trimmed.matches(')').count() > trimmed.matches('(').count()
            {
                trimmed.get(..trimmed.len() - 1).unwrap_or(trimmed)
            } else {
                trimmed
            };
            if trimmed == cand {
                break;
            }
            cand = trimmed;
        }
        if url::Url::parse(cand).is_ok_and(|u| u.host_str().is_some())
            && !out.iter().any(|o| o == cand)
        {
            out.push(cand.to_string());
        }
        at = i + end.max(1);
    }
    out
}

fn next_start(lower: &str, from: usize) -> Option<usize> {
    let rest = lower.get(from..)?;
    let a = rest.find("https://");
    let b = rest.find("http://");
    let i = match (a, b) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    Some(from + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_on_the_list_goes() {
        for k in TRACKING {
            let c = clean(&format!("https://example.com/p?a=1&{k}=abc&b=2"));
            assert_eq!(c.url, "https://example.com/p?a=1&b=2", "{k}");
            assert!(c.changed);
            let upper = clean(&format!(
                "https://example.com/p?{}=abc",
                k.to_ascii_uppercase()
            ));
            assert_eq!(upper.url, "https://example.com/p", "{k} upper");
        }
        for k in [
            "utm_source",
            "utm_medium",
            "utm_campaign",
            "utm_term",
            "utm_content",
            "UTM_ID",
            "utm_whatever",
        ] {
            assert_eq!(
                clean(&format!("https://e.com/?{k}=1")).url,
                "https://e.com/"
            );
        }
    }

    #[test]
    fn si_only_on_youtube_and_spotify() {
        assert_eq!(
            clean("https://youtu.be/abc?si=XYZ").url,
            "https://youtu.be/abc"
        );
        assert_eq!(
            clean("https://www.youtube.com/watch?v=1&si=2").url,
            "https://www.youtube.com/watch?v=1"
        );
        assert_eq!(
            clean("https://m.youtube.com/watch?v=1&si=2").url,
            "https://m.youtube.com/watch?v=1"
        );
        assert_eq!(
            clean("https://open.spotify.com/track/1?si=abc").url,
            "https://open.spotify.com/track/1"
        );
        let other = clean("https://example.com/search?si=units");
        assert_eq!(other.url, "https://example.com/search?si=units");
        assert!(!other.changed);
    }

    #[test]
    fn nothing_else_changes() {
        for u in [
            "https://Example.COM/Path/?b=2&a=1",
            "https://example.com/a%20b?q=x%2By&z",
            "http://example.com:8080/p;params?x=1#frag?utm_source=1",
            "https://example.com/?",
            "https://example.com/#/route?fbclid=1",
            "ftp://files.example.com/a.txt",
            "not a link",
            "https://example.com/?utmsource=1&butm_x=2",
        ] {
            let c = clean(u);
            assert_eq!(c.url, u);
            assert!(!c.changed, "{u}");
        }
        let c = clean("https://example.com/p?b=%20x&utm_source=1&a=Y&&c#Top");
        assert_eq!(c.url, "https://example.com/p?b=%20x&a=Y&c#Top");
        let encoded = clean("https://example.com/?%75tm_source=1&k=v");
        assert_eq!(encoded.url, "https://example.com/?k=v");
    }

    #[test]
    fn several_links_in_one_text() {
        let t = "Look: https://a.com/x?utm_source=s.\nhttp://b.org/y)\nhttps://a.com/x?utm_source=s again, www.c.com no";
        assert_eq!(
            links_in(t),
            vec!["https://a.com/x?utm_source=s", "http://b.org/y"]
        );
        assert!(links_in("nothing here").is_empty());
        assert_eq!(
            links_in("(see https://en.wikipedia.org/wiki/Pavlova_(food))"),
            vec!["https://en.wikipedia.org/wiki/Pavlova_(food)"]
        );
    }

    #[test]
    fn hosts() {
        assert_eq!(host_of("https://WWW.Example.com/x"), "example.com");
        assert_eq!(host_of("nonsense"), "");
    }
}
