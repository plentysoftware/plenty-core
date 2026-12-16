//! A saved page's details (Plenty Bookmarks handover §8.3): its title (`og:title`, then `<title>`), description, site
//! name, preview picture (`og:image`) and site icon (`apple-touch-icon`, then `icon`, then `/favicon.ico`), read from
//! the page's HTML. The fetch itself is the app's (one GET through Plenty Core's network piece); the rules it keeps
//! are here: [`MAX_REDIRECTS`], [`TIMEOUT_SECS`], [`MAX_BYTES`] and [`may_fetch`].

use scraper::{Html, Selector};

/// Redirects followed at most.
pub const MAX_REDIRECTS: usize = 5;
/// Seconds a fetch may take.
pub const TIMEOUT_SECS: u64 = 10;
/// Bytes read from a page at most.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// The widest a preview picture is kept.
pub const PICTURE_WIDTH: u32 = 1200;
/// The size a site icon is kept at.
pub const ICON_SIZE: u32 = 96;
/// The longest title kept (handover §8.11).
pub const TITLE_MAX: usize = 500;

/// What a page says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    /// The title (`og:title`, then `<title>`), tidied, at most [`TITLE_MAX`] characters.
    pub title: Option<String>,
    /// The description (`og:description`, then `description`).
    pub description: Option<String>,
    /// The site's own name (`og:site_name`, then `application-name`).
    pub site: Option<String>,
    /// The preview picture's address, made whole.
    pub image: Option<String>,
    /// Site icons to try, best first, ending with `/favicon.ico`.
    pub icons: Vec<String>,
    /// The page's own idea of its address (`og:url`, then `canonical`).
    pub canonical: Option<String>,
}

fn sel(s: &str) -> Option<Selector> {
    Selector::parse(s).ok()
}

/// Spaces squeezed, the ends trimmed, cut to `max` characters.
pub fn tidy(s: &str, max: usize) -> String {
    let squeezed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    squeezed.chars().take(max).collect()
}

fn meta(doc: &Html, keys: &[&str]) -> Option<String> {
    let s = sel("meta")?;
    for key in keys {
        for m in doc.select(&s) {
            let e = m.value();
            let name = e
                .attr("property")
                .or_else(|| e.attr("name"))
                .or_else(|| e.attr("itemprop"))
                .unwrap_or("");
            if name.eq_ignore_ascii_case(key) {
                if let Some(c) = e
                    .attr("content")
                    .map(|c| tidy(c, 2000))
                    .filter(|c| !c.is_empty())
                {
                    return Some(c);
                }
            }
        }
    }
    None
}

/// Makes `href` whole against `base` (`None` if it can't be, or isn't http or https).
pub fn resolve(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with("data:") || href.starts_with("javascript:") {
        return None;
    }
    let u = match url::Url::parse(base) {
        Ok(b) => b.join(href).ok()?,
        Err(_) => url::Url::parse(href).ok()?,
    };
    matches!(u.scheme(), "http" | "https").then(|| u.to_string())
}

fn rel_has(rel: &str, want: &str) -> bool {
    rel.split_whitespace().any(|r| r.eq_ignore_ascii_case(want))
}

/// Reads a page's details. `address` is where the page was finally fetched from (after redirects).
///
/// ```
/// let d = plenty_links::details::read(
///     "https://example.com/a",
///     r#"<title> Ragu </title><meta property="og:image" content="/r.jpg"><link rel="icon" href="i.png">"#,
/// );
/// assert_eq!(d.title.as_deref(), Some("Ragu"));
/// assert_eq!(d.image.as_deref(), Some("https://example.com/r.jpg"));
/// assert_eq!(d.icons, vec!["https://example.com/i.png", "https://example.com/favicon.ico"]);
/// ```
pub fn read(address: &str, html: &str) -> Details {
    let doc = Html::parse_document(html);
    let title = meta(&doc, &["og:title", "twitter:title"])
        .or_else(|| {
            let s = sel("title")?;
            doc.select(&s).next().map(|t| t.text().collect::<String>())
        })
        .map(|t| tidy(&t, TITLE_MAX))
        .filter(|t| !t.is_empty());
    let description = meta(
        &doc,
        &["og:description", "description", "twitter:description"],
    );
    let site = meta(&doc, &["og:site_name", "application-name"]);
    let image = meta(
        &doc,
        &[
            "og:image",
            "og:image:url",
            "og:image:secure_url",
            "twitter:image",
        ],
    )
    .and_then(|i| resolve(address, &i));
    let canonical = meta(&doc, &["og:url"])
        .and_then(|c| resolve(address, &c))
        .or_else(|| {
            let s = sel("link[rel]")?;
            doc.select(&s)
                .find(|l| rel_has(l.value().attr("rel").unwrap_or(""), "canonical"))
                .and_then(|l| l.value().attr("href"))
                .and_then(|h| resolve(address, h))
        });
    let mut icons: Vec<String> = Vec::new();
    if let Some(s) = sel("link[rel]") {
        let links: Vec<_> = doc.select(&s).collect();
        for want in ["apple-touch-icon", "apple-touch-icon-precomposed", "icon"] {
            for l in &links {
                let e = l.value();
                if rel_has(e.attr("rel").unwrap_or(""), want) {
                    if let Some(h) = e.attr("href").and_then(|h| resolve(address, h)) {
                        if !icons.contains(&h) {
                            icons.push(h);
                        }
                    }
                }
            }
        }
    }
    if let Some(f) = resolve(address, "/favicon.ico") {
        if !icons.contains(&f) {
            icons.push(f);
        }
    }
    Details {
        title,
        description,
        site,
        image,
        icons,
        canonical,
    }
}

/// Whether a host is on the phone itself or the person's own network: an address there is fetched only when the
/// person typed it (handover §8.3). Names are checked here; the caller checks the address a name resolves to.
///
/// ```
/// use plenty_links::details::is_own_network_host;
/// assert!(is_own_network_host("192.168.1.10"));
/// assert!(is_own_network_host("homeassistant.local"));
/// assert!(!is_own_network_host("example.com"));
/// ```
pub fn is_own_network_host(host: &str) -> bool {
    let h = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v) => {
                v.is_private()
                    || v.is_loopback()
                    || v.is_link_local()
                    || v.is_unspecified()
                    || v.octets()[0] == 100 && (64..128).contains(&v.octets()[1])
            }
            std::net::IpAddr::V6(v) => {
                let first = v.segments()[0];
                v.is_loopback()
                    || v.is_unspecified()
                    || (first & 0xfe00) == 0xfc00
                    || (first & 0xffc0) == 0xfe80
            }
        };
    }
    h == "localhost"
        || !h.contains('.')
        || [
            ".local",
            ".lan",
            ".home",
            ".internal",
            ".home.arpa",
            ".localhost",
        ]
        .iter()
        .any(|s| h.ends_with(s))
}

/// Whether the app may fetch this address: http or https, and not on the person's own network unless they typed
/// it themselves.
pub fn may_fetch(address: &str, typed: bool) -> bool {
    let Ok(u) = url::Url::parse(address) else {
        return false;
    };
    if !matches!(u.scheme(), "http" | "https") {
        return false;
    }
    let host = u.host_str().unwrap_or("");
    !host.is_empty() && (typed || !is_own_network_host(host))
}

/// Whether an answer is a PDF (by its `Content-Type`, or an address ending `.pdf`).
pub fn is_pdf(content_type: Option<&str>, address: &str) -> bool {
    let by_type = content_type
        .map(|t| {
            t.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .eq_ignore_ascii_case("application/pdf")
        })
        .unwrap_or(false);
    let path = address.split(['?', '#']).next().unwrap_or("");
    by_type || path.to_ascii_lowercase().ends_with(".pdf")
}

/// The words to show for a site: its own name if the page gave one, else the host without `www.`.
pub fn site_words(site: Option<&str>, address: &str) -> String {
    site.map(str::to_string)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| crate::clean::host_of(address))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECIPE: &str = r#"<!doctype html><html><head>
        <meta charset="utf-8"><title>Slow cooker beef ragu | taste.com.au</title>
        <meta property="og:title" content="Slow cooker beef ragu">
        <meta property="og:site_name" content="taste.com.au">
        <meta name="description" content="A rich ragu.">
        <meta property="og:image" content="https://img.taste.com.au/ragu.jpg">
        <link rel="canonical" href="/recipes/slow-cooker-beef-ragu/">
        <link rel="icon" type="image/png" href="/favicon-32.png">
        <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">
        </head><body><h1>Slow cooker beef ragu</h1></body></html>"#;

    const DOCS: &str = r#"<html><head><title>
        Setting up a   Zigbee coordinator
        </title><link rel="shortcut icon" href="//cdn.example.net/fav.ico"></head></html>"#;

    #[test]
    fn a_recipe_page() {
        let d = read("https://www.taste.com.au/recipes/x", RECIPE);
        assert_eq!(d.title.as_deref(), Some("Slow cooker beef ragu"));
        assert_eq!(d.site.as_deref(), Some("taste.com.au"));
        assert_eq!(d.description.as_deref(), Some("A rich ragu."));
        assert_eq!(
            d.image.as_deref(),
            Some("https://img.taste.com.au/ragu.jpg")
        );
        assert_eq!(
            d.canonical.as_deref(),
            Some("https://www.taste.com.au/recipes/slow-cooker-beef-ragu/")
        );
        assert_eq!(
            d.icons,
            vec![
                "https://www.taste.com.au/apple-touch-icon.png",
                "https://www.taste.com.au/favicon-32.png",
                "https://www.taste.com.au/favicon.ico"
            ]
        );
    }

    #[test]
    fn a_plain_page() {
        let d = read("https://home-assistant.io/z", DOCS);
        assert_eq!(d.title.as_deref(), Some("Setting up a Zigbee coordinator"));
        assert_eq!(
            d.icons.first().map(String::as_str),
            Some("https://cdn.example.net/fav.ico")
        );
        assert_eq!(d.image, None);
        assert_eq!(
            site_words(d.site.as_deref(), "https://www.home-assistant.io/z"),
            "home-assistant.io"
        );
    }

    #[test]
    fn broken_and_empty_pages() {
        for html in [
            "",
            "<<<>>>",
            "<title></title>",
            "\u{0}\u{1}",
            "<meta property=og:image content='javascript:alert(1)'>",
        ] {
            let d = read("https://e.com/", html);
            assert_eq!(d.title, None);
            assert_eq!(d.image, None);
        }
        let long = format!("<title>{}</title>", "a".repeat(900));
        assert_eq!(
            read("https://e.com/", &long)
                .title
                .map(|t| t.chars().count()),
            Some(TITLE_MAX)
        );
    }

    #[test]
    fn fetching_rules() {
        assert!(may_fetch("https://example.com/a", false));
        assert!(!may_fetch("http://192.168.1.2/", false));
        assert!(may_fetch("http://192.168.1.2/", true));
        assert!(!may_fetch("http://nas/", false));
        assert!(!may_fetch("http://[::1]/", false));
        assert!(!may_fetch("http://100.64.0.1/", false));
        assert!(!may_fetch("ftp://example.com/", true));
        assert!(!may_fetch("file:///etc/passwd", true));
        assert!(is_pdf(
            Some("application/pdf; charset=binary"),
            "https://e.com/x"
        ));
        assert!(is_pdf(None, "https://e.com/Manual.PDF?dl=1"));
        assert!(!is_pdf(Some("text/html"), "https://e.com/pdf-guide"));
    }
}
