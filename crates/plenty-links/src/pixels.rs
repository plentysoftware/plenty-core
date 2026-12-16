//! Tracking pixels (Plenty News handover §8.2, branch `news-core`): pictures 1 × 1 or 2 × 2, hidden pictures, or
//! pictures from known tracking hosts, taken out of a story's HTML before it's cleaned and shown, so they're never
//! loaded. Everything else is left exactly as it was.

/// Hosts that serve only counters and tracking pictures (and their subdomains).
pub const TRACKING_HOSTS: [&str; 16] = [
    "feeds.feedburner.com",
    "feedproxy.google.com",
    "pixel.wp.com",
    "stats.wordpress.com",
    "google-analytics.com",
    "pixel.quantserve.com",
    "sb.scorecardresearch.com",
    "doubleclick.net",
    "analytics.twitter.com",
    "pixel.mathtag.com",
    "ct.pinterest.com",
    "bat.bing.com",
    "mf.feeds.reuters.com",
    "pi.feedsportal.com",
    "da.feedsportal.com",
    "pixel.facebook.com",
];

fn host_tracks(src: &str) -> bool {
    let host = crate::clean::host_of(src);
    TRACKING_HOSTS
        .iter()
        .any(|t| host == *t || host.ends_with(&format!(".{t}")))
        || (host == "facebook.com" && src.contains("/tr"))
}

fn tiny(v: &str) -> Option<bool> {
    let digits: String = v.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u32>().ok().map(|n| n <= 2)
}

/// Whether a picture is a tracking pixel, from its `src`, `width`, `height` and `style`.
///
/// ```
/// use plenty_links::pixels::is_pixel;
/// assert!(is_pixel("https://e.com/p.gif", Some("1"), Some("1"), None));
/// assert!(is_pixel("https://pixel.wp.com/b.gif?v=1", None, None, None));
/// assert!(!is_pixel("https://e.com/photo.jpg", Some("640"), Some("1"), None));
/// assert!(!is_pixel("https://e.com/photo.jpg", None, None, None));
/// ```
pub fn is_pixel(src: &str, width: Option<&str>, height: Option<&str>, style: Option<&str>) -> bool {
    if host_tracks(src) {
        return true;
    }
    let sizes: Vec<bool> = [width, height]
        .into_iter()
        .flatten()
        .filter_map(tiny)
        .collect();
    if !sizes.is_empty() && sizes.iter().all(|t| *t) {
        return true;
    }
    let style = style.unwrap_or("").to_ascii_lowercase().replace(' ', "");
    style.contains("display:none")
        || style.contains("visibility:hidden")
        || (style.contains("width:1px") && style.contains("height:1px"))
        || (style.contains("width:0") && style.contains("height:0"))
}

/// The attributes of one tag's text (`<img a="b" c=d e>`), names lower-cased.
fn attrs(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let body = tag.trim_start_matches('<');
    let mut rest = body
        .find(|c: char| c.is_whitespace() || c == '/')
        .and_then(|i| body.get(i..))
        .unwrap_or("");
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() || rest.starts_with('>') {
            break;
        }
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '>' || c == '/')
            .unwrap_or(rest.len());
        let name = rest.get(..name_end).unwrap_or("").to_ascii_lowercase();
        rest = rest.get(name_end..).unwrap_or("").trim_start();
        let mut value = String::new();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            if let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') {
                let inner = after.get(1..).unwrap_or("");
                let end = inner.find(q).unwrap_or(inner.len());
                value = inner.get(..end).unwrap_or("").to_string();
                rest = inner.get(end + 1..).unwrap_or("");
            } else {
                let end = after
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(after.len());
                value = after.get(..end).unwrap_or("").to_string();
                rest = after.get(end..).unwrap_or("");
            }
        }
        if name.is_empty() {
            break;
        }
        out.push((name, value.replace("&amp;", "&")));
    }
    out
}

/// The HTML without its tracking pixels (`<img>` tags only; nothing else changes).
pub fn drop_pixels(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    while let Some(found) = lower.get(at..).and_then(|s| s.find("<img")) {
        let start = at + found;
        let next = lower.as_bytes().get(start + 4).copied().unwrap_or(b'>');
        let end = lower
            .get(start..)
            .and_then(|s| s.find('>'))
            .map_or(html.len(), |e| start + e + 1);
        out.push_str(html.get(at..start).unwrap_or(""));
        let tag = html.get(start..end).unwrap_or("");
        let is_img = next.is_ascii_whitespace() || next == b'/' || next == b'>';
        let a = attrs(tag);
        let get = |k: &str| a.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        if !(is_img
            && is_pixel(
                get("src").unwrap_or(""),
                get("width"),
                get("height"),
                get("style"),
            ))
        {
            out.push_str(tag);
        }
        at = end;
    }
    out.push_str(html.get(at..).unwrap_or(""));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_go_and_pictures_stay() {
        let html = concat!(
            "<p>Story</p>",
            "<img src=\"https://e.com/photo.jpg\" width=\"640\" height=\"360\" alt=\"A photo\">",
            "<IMG SRC='https://e.com/t.gif' WIDTH=1 HEIGHT=1>",
            "<img src=\"https://feeds.feedburner.com/~r/x/~4/abc\" height=\"1\" width=\"1\" alt=\"\"/>",
            "<img src=\"https://stats.wordpress.com/b.gif?x=1&amp;y=2\">",
            "<img src=\"https://e.com/h.gif\" style=\"display: none\">",
            "<img src=\"https://e.com/two.png\" width=\"2px\" height=\"2px\">",
            "<p>End <imgx keep></p>"
        );
        assert_eq!(
            drop_pixels(html),
            "<p>Story</p><img src=\"https://e.com/photo.jpg\" width=\"640\" height=\"360\" alt=\"A photo\"><p>End <imgx keep></p>"
        );
    }

    #[test]
    fn nothing_else_changes_and_broken_html_is_fine() {
        let html = "<p>No pictures here, just <b>text</b> & things</p>";
        assert_eq!(drop_pixels(html), html);
        assert_eq!(drop_pixels("<img src=x width=1 height=1"), "");
        assert_eq!(drop_pixels("<img"), "<img");
        assert_eq!(drop_pixels(""), "");
        assert_eq!(
            drop_pixels("<img src=\"https://e.com/a.jpg\">tail"),
            "<img src=\"https://e.com/a.jpg\">tail"
        );
    }

    #[test]
    fn known_hosts_and_subdomains() {
        assert!(is_pixel("https://ad.doubleclick.net/x", None, None, None));
        assert!(is_pixel(
            "https://www.facebook.com/tr?id=1",
            None,
            None,
            None
        ));
        assert!(!is_pixel(
            "https://www.facebook.com/photo.jpg",
            None,
            None,
            None
        ));
        assert!(!is_pixel(
            "https://notdoubleclick.net/x.jpg",
            None,
            None,
            None
        ));
    }
}
