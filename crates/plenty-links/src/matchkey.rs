//! The match key (Plenty Bookmarks handover §8.2): two links are the same link when their keys are equal. The
//! scheme is dropped, the host lower-cased without a leading `www.`, a default port dropped, tracking bits taken
//! out and the other query keys sorted, a trailing `/` dropped, and the fragment kept only when it looks like a
//! route in a web app (`#/` or `#!`).

use crate::clean::clean;

/// The match key of an address.
///
/// ```
/// use plenty_links::matchkey::match_key;
/// assert_eq!(match_key("https://www.Example.com/a/?b=2&a=1#top"), match_key("http://example.com/a?a=1&b=2"));
/// assert_ne!(match_key("https://app.example.com/#/one"), match_key("https://app.example.com/#/two"));
/// ```
pub fn match_key(address: &str) -> String {
    let cleaned = clean(address.trim()).url;
    let Ok(u) = url::Url::parse(&cleaned) else {
        return cleaned.trim().to_lowercase();
    };
    let host = u.host_str().unwrap_or("").to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let mut key = host;
    if let Some(port) = u.port() {
        key.push(':');
        key.push_str(&port.to_string());
    }
    let path = u.path();
    let path = path.strip_suffix('/').unwrap_or(path);
    if u.cannot_be_a_base() {
        key.push_str(u.scheme());
        key.push(':');
    }
    key.push_str(path);
    if let Some(q) = u.query() {
        let mut pairs: Vec<&str> = q.split('&').filter(|p| !p.is_empty()).collect();
        pairs.sort_by(|a, b| {
            let ka = a.split('=').next().unwrap_or("");
            let kb = b.split('=').next().unwrap_or("");
            ka.cmp(kb).then_with(|| a.cmp(b))
        });
        if !pairs.is_empty() {
            key.push('?');
            key.push_str(&pairs.join("&"));
        }
    }
    if let Some(f) = u.fragment() {
        if f.starts_with('/') || f.starts_with('!') {
            key.push('#');
            key.push_str(f);
        }
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 60 pairs: (a, b, the same link?).
    const PAIRS: [(&str, &str, bool); 60] = [
        ("https://example.com", "http://example.com", true),
        ("https://example.com/", "https://example.com", true),
        ("https://www.example.com/a", "https://example.com/a", true),
        ("https://WWW.EXAMPLE.COM/a", "https://example.com/a", true),
        ("https://example.com:443/a", "https://example.com/a", true),
        ("http://example.com:80/a", "https://example.com/a", true),
        ("https://example.com:8443/a", "https://example.com/a", false),
        ("https://example.com/a/", "https://example.com/a", true),
        ("https://example.com/A", "https://example.com/a", false),
        (
            "https://example.com/a?x=1&y=2",
            "https://example.com/a?y=2&x=1",
            true,
        ),
        (
            "https://example.com/a?x=1",
            "https://example.com/a?x=2",
            false,
        ),
        (
            "https://example.com/a?utm_source=t",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?fbclid=1&id=3",
            "https://example.com/a?id=3",
            true,
        ),
        (
            "https://example.com/a#section",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a#/route",
            "https://example.com/a",
            false,
        ),
        (
            "https://example.com/#!/inbox",
            "https://example.com/#!/sent",
            false,
        ),
        ("https://example.com/#/a", "https://example.com/#/a", true),
        ("https://m.example.com/a", "https://example.com/a", false),
        ("https://blog.example.com", "https://example.com", false),
        ("https://example.com/a/b/", "https://example.com/a/b", true),
        ("https://example.com/a//", "https://example.com/a/", false),
        ("https://example.com/a?", "https://example.com/a", true),
        ("https://example.com/a?b", "https://example.com/a?b=", false),
        ("https://youtu.be/xyz?si=abc", "https://youtu.be/xyz", true),
        (
            "https://www.youtube.com/watch?v=1&si=2",
            "https://youtube.com/watch?v=1",
            true,
        ),
        (
            "https://youtube.com/watch?v=1",
            "https://youtube.com/watch?v=2",
            false,
        ),
        (
            "https://example.com/search?si=1",
            "https://example.com/search",
            false,
        ),
        (
            "https://open.spotify.com/track/9?si=x",
            "https://open.spotify.com/track/9",
            true,
        ),
        (
            "https://taste.com.au/recipes/ragu/",
            "https://www.taste.com.au/recipes/ragu",
            true,
        ),
        (
            "https://taste.com.au/recipes/ragu",
            "https://taste.com.au/recipes/ragu-2",
            false,
        ),
        ("  https://example.com/a  ", "https://example.com/a", true),
        (
            "https://example.com/a?b=1&a=2&c=3",
            "https://example.com/a?c=3&b=1&a=2",
            true,
        ),
        (
            "https://example.com/a?a=2&a=1",
            "https://example.com/a?a=1&a=2",
            true,
        ),
        ("https://example.com/p%20q", "https://example.com/p q", true),
        ("https://example.com/./a", "https://example.com/a", true),
        ("https://example.com/b/../a", "https://example.com/a", true),
        ("https://user@example.com/a", "https://example.com/a", true),
        (
            "https://example.com/a?gclid=1&utm_medium=2",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?mc_cid=1&mc_eid=2&p=3",
            "https://example.com/a?p=3",
            true,
        ),
        (
            "https://example.com/index.html",
            "https://example.com/",
            false,
        ),
        (
            "https://example.com/a.pdf",
            "https://example.com/a.PDF",
            false,
        ),
        ("https://example.org/a", "https://example.com/a", false),
        (
            "https://xn--bcher-kva.example/",
            "https://bücher.example/",
            true,
        ),
        ("https://example.com/a#", "https://example.com/a", true),
        (
            "https://example.com/a#top?x=1",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?q=a+b",
            "https://example.com/a?q=a%20b",
            false,
        ),
        (
            "https://192.168.1.10:8123/lovelace",
            "http://192.168.1.10:8123/lovelace/",
            true,
        ),
        ("http://localhost:3000/x", "http://localhost:3001/x", false),
        (
            "https://example.com/a?_hsenc=1&_hsmi=2",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?igshid=Z",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?ttclid=1&twclid=2&msclkid=3",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?mkt_tok=1&vero_id=2&wickedid=3",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?oly_anon_id=1&oly_enc_id=2",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?dclid=1&gbraid=2&wbraid=3&yclid=4",
            "https://example.com/a",
            true,
        ),
        (
            "https://example.com/a?ref=home",
            "https://example.com/a",
            false,
        ),
        (
            "https://example.com/a?page=2",
            "https://example.com/a?page=3",
            false,
        ),
        ("mailto:sam@example.com", "MAILTO:sam@example.com", true),
        (
            "https://Example.com/A?Q=1",
            "https://example.com/A?Q=1",
            true,
        ),
        (
            "https://example.com/a?Q=1",
            "https://example.com/a?q=1",
            false,
        ),
        ("not a link", "NOT A LINK", true),
    ];

    #[test]
    fn sixty_pairs() {
        for (a, b, same) in PAIRS {
            assert_eq!(
                match_key(a) == match_key(b),
                same,
                "{a} / {b}: {} vs {}",
                match_key(a),
                match_key(b)
            );
        }
    }

    #[test]
    fn the_key_itself() {
        assert_eq!(
            match_key("https://www.example.com:443/a/?b=2&a=1#/x"),
            "example.com/a?a=1&b=2#/x"
        );
        assert_eq!(match_key("https://example.com"), "example.com");
    }
}
