//! A link's preview card (Plenty Core 0.35.3, Talk's T3): the site, the title, one line and the picture a page
//! gives itself, fetched on the phone that received the link, and only when the person taps to load it (Talk's
//! `LoadPreviewCard`; Settings › Link previews, PRIV-05). Nothing here runs by itself.
//!
//! What it keeps to:
//! - **https only**, every redirect too, at most [`MOST_REDIRECTS`], each next address checked again;
//! - **names only, never a local address:** an IP address written as the host (`https://93.184.216.34/`, and the
//!   odd forms such as `https://0x7f.1/`) is refused, as is a home or private name, and a name that looks up to
//!   anything not out on the internet (private, loopback, link-local, `0.0.0.0`, multicast…) is refused as it's
//!   looked up for the connection itself (`plenty_sync::http::fetch_outside_hop`), at every hop;
//! - **nothing kept:** no cookies, no cache, nothing stored; the plain User-Agent "Plenty", no language, no referrer;
//! - **small and quick:** the first [`PAGE_MOST`] bytes of the page, about [`PAGE_TIME`] for the page and its
//!   redirects, the picture on its own limits ([`PICTURE_MOST`], [`PICTURE_TIME`]) and only a PNG, JPEG, WebP or GIF
//!   that is what it says it is;
//! - offline mode, the proxy or Tor and What this app sent, as for every outside fetch (`plenty_sync::outside`);
//! - **never on the screen's thread:** [`preview`] waits for the network, so call it from the app's own thread, or
//!   use [`preview_in_background`].
//!
//! The page is read for `og:title`, `og:description`, `og:site_name` and `og:image` (Twitter's names next), falling
//! back to `<title>` and the `description`; scripts, styles and comments are skipped, and the words lose any
//! direction-changing characters, so a title can't hide or reorder what's around it. The card should show
//! [`Preview::host`] beside the site's own name, as the name is the page's say-so.
//!
//! ```
//! use plenty_shell::net::{check_address, PreviewError};
//! assert!(check_address("https://example.org/a").is_ok());
//! assert_eq!(check_address("https://93.184.216.34/"), Err(PreviewError::NotAName));
//! ```

use plenty_sync::http::{FetchError, FetchLimits, Hop};
use std::time::{Duration, Instant};

/// The most of a page read: its head is in the first part.
pub const PAGE_MOST: u64 = 256 * 1024;
/// About how long the page may take, its redirects included.
pub const PAGE_TIME: Duration = Duration::from_secs(5);
/// The biggest picture taken.
pub const PICTURE_MOST: u64 = 1024 * 1024;
/// About how long the picture may take, its redirects included.
pub const PICTURE_TIME: Duration = Duration::from_secs(5);
/// Redirects followed at most, for the page and for its picture.
pub const MOST_REDIRECTS: usize = 3;
/// The longest title kept, in characters.
pub const TITLE_MOST: usize = 200;
/// The longest line kept, in characters.
pub const LINE_MOST: usize = 300;
/// The longest site name kept, in characters.
pub const SITE_MOST: usize = 80;

/// A link's preview.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    /// The address the page was read from, after any redirects.
    pub address: String,
    /// That address's host ("news.example.org"), for the card beside the site's own name.
    pub host: String,
    /// The site's own name (`og:site_name`), or the host without "www.".
    pub site: String,
    /// The title ("" when the page gives none).
    pub title: String,
    /// One line about the page ("" when the page gives none).
    pub line: String,
    /// The page's picture, when it has one that loaded.
    pub picture: Option<Picture>,
}

/// A preview's picture, checked to be what it says it is (the app draws it; nothing here decodes it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The picture's bytes, as they came.
    pub bytes: Vec<u8>,
    /// What kind of picture it is.
    pub kind: PictureKind,
}

/// The kinds of picture a preview takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureKind {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// WebP.
    Webp,
    /// GIF.
    Gif,
}

/// Why there's no preview, each in plain words for the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewError {
    /// The host is an IP address, or isn't a web address at all.
    NotAName,
    /// The fetch itself didn't work (not https, a local address, offline, too slow, too big…).
    Fetch(FetchError),
    /// More than [`MOST_REDIRECTS`] redirects.
    TooManyRedirects,
    /// The answer isn't a web page.
    NotAPage,
    /// The page gives no title, line or picture.
    NothingToShow,
}

impl std::fmt::Display for PreviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PreviewError::NotAName => {
                f.write_str("Previews only load for web addresses with a name.")
            }
            PreviewError::Fetch(e) => write!(f, "{e}"),
            PreviewError::TooManyRedirects => f.write_str("The link sent it on too many times."),
            PreviewError::NotAPage => f.write_str("The link isn't a web page."),
            PreviewError::NothingToShow => f.write_str("The page has nothing to show."),
        }
    }
}

impl std::error::Error for PreviewError {}

impl From<FetchError> for PreviewError {
    fn from(e: FetchError) -> Self {
        PreviewError::Fetch(e)
    }
}

/// The address, tidied, when a preview may be fetched from it: https, a name (never an IP address written as the
/// host, never a `user@` part) and not a home or private name. The name's own addresses are checked again as it's
/// looked up.
pub fn check_address(url: &str) -> Result<String, PreviewError> {
    let url = url.trim();
    let https = url
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    if !https {
        return Err(PreviewError::Fetch(FetchError::NotHttps));
    }
    let parts = plenty_sync::net::parse_url(url).ok_or(PreviewError::NotAName)?;
    if plenty_sync::net::is_ip_literal(&parts.host) {
        return Err(PreviewError::NotAName);
    }
    if plenty_sync::net::is_local(&parts.host) {
        return Err(PreviewError::Fetch(FetchError::Local));
    }
    Ok(url.to_string())
}

/// Where a redirect from `from` to `location` goes, checked as [`check_address`] checks the first address (a
/// redirect to plain http is refused).
pub fn next_address(from: &str, location: &str) -> Result<String, PreviewError> {
    let next = plenty_sync::http::resolve(from, location)
        .ok_or(PreviewError::Fetch(FetchError::NotHttps))?;
    check_address(&next)
}

/// The preview of `url`: the page, then its picture (a picture that doesn't load leaves the preview without one).
/// Waits for the network: never call it on the screen's thread ([`preview_in_background`]).
pub fn preview(url: &str) -> Result<Preview, PreviewError> {
    let first = check_address(url)?;
    let (address, body, content_type) = fetch(&first, PAGE_MOST, PAGE_TIME, true)?;
    if !is_page(&content_type) {
        return Err(PreviewError::NotAPage);
    }
    let html = String::from_utf8_lossy(&body);
    let (mut found, picture_address) = read_page(&address, &html);
    found.picture = picture_address.and_then(|p| picture(&p));
    if found.title.is_empty() && found.line.is_empty() && found.picture.is_none() {
        return Err(PreviewError::NothingToShow);
    }
    Ok(found)
}

/// [`preview`] on a thread of its own; `done` is called there with the answer (hand it to the screen with Slint's
/// `invoke_from_event_loop`).
pub fn preview_in_background<F>(url: String, done: F)
where
    F: FnOnce(Result<Preview, PreviewError>) + Send + 'static,
{
    let spawned = std::thread::Builder::new()
        .name("plenty-preview".into())
        .spawn(move || done(preview(&url)));
    // a thread that couldn't start leaves the card as it was, with its Load button
    drop(spawned);
}

/// The page's picture, when it's a PNG, JPEG, WebP or GIF that is what it says it is.
fn picture(url: &str) -> Option<Picture> {
    let (_, bytes, content_type) = fetch(url, PICTURE_MOST, PICTURE_TIME, false).ok()?;
    let kind = picture_kind(&bytes)?;
    let named = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let named_right = match kind {
        PictureKind::Png => named == "image/png",
        PictureKind::Jpeg => named == "image/jpeg" || named == "image/jpg",
        PictureKind::Webp => named == "image/webp",
        PictureKind::Gif => named == "image/gif",
    };
    named_right.then_some(Picture { bytes, kind })
}

/// A picture's kind from its first bytes (PNG, JPEG, WebP or GIF), or None.
///
/// ```
/// use plenty_shell::net::{picture_kind, PictureKind};
/// assert_eq!(picture_kind(b"\x89PNG\r\n\x1a\n...."), Some(PictureKind::Png));
/// assert_eq!(picture_kind(b"<html>"), None);
/// ```
pub fn picture_kind(bytes: &[u8]) -> Option<PictureKind> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(PictureKind::Png)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(PictureKind::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(PictureKind::Gif)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        Some(PictureKind::Webp)
    } else {
        None
    }
}

/// A web page's content type (HTML or XHTML).
fn is_page(content_type: &str) -> bool {
    let named = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    named == "text/html" || named == "application/xhtml+xml"
}

/// Fetches `url` hop by hop within `time`, each next address checked; the address it ended at, the body and its
/// content type.
fn fetch(
    url: &str,
    most: u64,
    time: Duration,
    first_part: bool,
) -> Result<(String, Vec<u8>, String), PreviewError> {
    let until = Instant::now() + time;
    let mut address = check_address(url)?;
    let headers = [("Accept", "text/html,application/xhtml+xml,image/*;q=0.8")];
    for _ in 0..=MOST_REDIRECTS {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(PreviewError::Fetch(FetchError::TooLong));
        }
        let limits = FetchLimits {
            connect: left.min(Duration::from_secs(3)),
            total: left,
            max_bytes: most,
        };
        match plenty_sync::http::fetch_outside_hop(&address, limits, &headers, first_part)? {
            Hop::Page { body, content_type } => return Ok((address, body, content_type)),
            Hop::Redirect(location) => address = next_address(&address, &location)?,
        }
    }
    Err(PreviewError::TooManyRedirects)
}

/// What a page says about itself, read from its HTML (no fetching): the preview without its picture, and the
/// picture's address when the page names one that may be fetched.
pub fn read_page(address: &str, html: &str) -> (Preview, Option<String>) {
    let tags = scan(html);
    let meta = |keys: &[&str]| {
        keys.iter().find_map(|key| {
            tags.metas
                .iter()
                .find(|(name, value)| name.eq_ignore_ascii_case(key) && !value.trim().is_empty())
                .map(|(_, value)| value.clone())
        })
    };
    let host = plenty_sync::http::host_of(address);
    let title = meta(&["og:title", "twitter:title"]).or(tags.title.clone());
    let line = meta(&["og:description", "twitter:description", "description"]);
    let site = meta(&["og:site_name", "application-name"]);
    let picture = meta(&[
        "og:image:secure_url",
        "og:image",
        "og:image:url",
        "twitter:image",
    ])
    .map(|p| entities(&p).trim().to_string())
    .filter(|p| only_https_scheme(p))
    .and_then(|p| plenty_sync::http::resolve(address, &p))
    .and_then(|p| check_address(&p).ok());
    let plain_host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let found = Preview {
        address: address.to_string(),
        site: site
            .map(|s| words(&s, SITE_MOST))
            .filter(|s| !s.is_empty())
            .unwrap_or(plain_host),
        host,
        title: title.map(|t| words(&t, TITLE_MOST)).unwrap_or_default(),
        line: line.map(|l| words(&l, LINE_MOST)).unwrap_or_default(),
        picture: None,
    };
    (found, picture)
}

/// True when `href` names no scheme (a path, or `//host/…`) or names https (`data:`, `javascript:` and plain http
/// are never fetched).
fn only_https_scheme(href: &str) -> bool {
    let head = href.split(['/', '?', '#']).next().unwrap_or("");
    !head.contains(':') || head.eq_ignore_ascii_case("https:")
}

/// Words for the card: entities read, spaces squeezed, control and direction-changing characters dropped, cut to
/// `most` characters (with … when cut).
fn words(raw: &str, most: usize) -> String {
    let read = entities(raw);
    let kept: String = read
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !is_direction_mark(*c))
        .collect();
    let squeezed = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    if squeezed.chars().count() > most {
        let cut: String = squeezed.chars().take(most.saturating_sub(1)).collect();
        format!("{}…", cut.trim_end())
    } else {
        squeezed
    }
}

/// The characters that change the direction of the words around them, or hide in them (bidi embeddings, overrides
/// and isolates, the marks, the zero-width ones).
fn is_direction_mark(c: char) -> bool {
    matches!(
        c,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{061c}' | '\u{feff}'
    )
}

/// HTML's character references read: the named ones a title uses, and numbers (`&#39;`, `&#x27;`).
fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(rest.get(..at).unwrap_or(""));
        let after = rest.get(at + 1..).unwrap_or("");
        let end = after.find(';').filter(|e| *e <= 10);
        let named = end.and_then(|e| after.get(..e)).and_then(|name| {
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                "ndash" => '–',
                "mdash" => '—',
                "hellip" => '…',
                "rsquo" => '’',
                "lsquo" => '‘',
                "rdquo" => '”',
                "ldquo" => '“',
                n => {
                    let num = n.strip_prefix('#')?;
                    let code = match num.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => num.parse::<u32>().ok()?,
                    };
                    char::from_u32(code).filter(|c| *c != '\0')?
                }
            };
            Some((c, name.len()))
        });
        match named {
            Some((c, len)) => {
                out.push(c);
                rest = after.get(len + 1..).unwrap_or("");
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The page's `<meta>` names with their content, and its `<title>`, in page order.
#[derive(Debug, Default)]
struct Tags {
    metas: Vec<(String, String)>,
    title: Option<String>,
}

/// Reads the tags a preview needs, skipping comments, scripts and styles (whose words aren't the page's own).
fn scan(html: &str) -> Tags {
    let lower = html.to_ascii_lowercase();
    let mut tags = Tags::default();
    let mut at = 0;
    while let Some(found) = lower.get(at..).and_then(|r| r.find('<')) {
        let start = at + found;
        let from = |n: usize| lower.get(start + n..).unwrap_or("");
        if from(0).starts_with("<!--") {
            at = from(4)
                .find("-->")
                .map_or(lower.len(), |e| start + 4 + e + 3);
            continue;
        }
        let name_end = from(1)
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .map_or(lower.len(), |e| start + 1 + e);
        let name = lower.get(start + 1..name_end).unwrap_or("");
        let close = lower
            .get(name_end..)
            .and_then(|r| r.find('>'))
            .map_or(lower.len(), |e| name_end + e);
        match name {
            "script" | "style" | "noscript" | "template" | "textarea" => {
                let end_tag = format!("</{name}");
                at = lower
                    .get(close..)
                    .and_then(|r| r.find(&end_tag))
                    .map_or(lower.len(), |e| close + e + end_tag.len());
                continue;
            }
            "meta" => {
                let attrs = attributes(html.get(name_end..close).unwrap_or(""));
                let key = ["property", "name", "itemprop"]
                    .iter()
                    .find_map(|k| attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()));
                let content = attrs
                    .iter()
                    .find(|(n, _)| n == "content")
                    .map(|(_, v)| v.clone());
                if let (Some(key), Some(content)) = (key, content) {
                    tags.metas.push((key.trim().to_string(), content));
                }
            }
            "title" if tags.title.is_none() => {
                let text_start = (close + 1).min(lower.len());
                let text_end = lower
                    .get(text_start..)
                    .and_then(|r| r.find("</title"))
                    .map_or(lower.len(), |e| text_start + e);
                tags.title = html
                    .get(text_start..text_end)
                    .map(str::to_string)
                    .filter(|t| !t.trim().is_empty());
                at = text_end;
                continue;
            }
            _ => {}
        }
        at = (close + 1).max(start + 1);
    }
    tags
}

/// A tag's attributes (`name="value"`, `name='value'`, `name=value`, `name`), names in lower case, values as
/// written.
fn attributes(inside: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = inside;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if rest.is_empty() {
            return out;
        }
        let name_end = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/')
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
                    .find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(after.len());
                value = after.get(..end).unwrap_or("").to_string();
                rest = after.get(end..).unwrap_or("");
            }
        }
        if !name.is_empty() {
            out.push((name, value));
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<!doctype html>
<html><head>
<meta charset="utf-8">
<title>Ignored &amp; plain title</title>
<!-- <meta property="og:title" content="A comment's title"> -->
<script>var x = '<meta property="og:title" content="A script\'s title">';</script>
<meta property="og:title" content="Rain on Sunday &amp; a cold &#x27;change&#39;">
<meta property='og:description' content='Showers clearing by noon,
  then fine.'>
<meta property=og:site_name content=Example&#32;News>
<meta property="og:image" content="/pictures/rain.png">
</head><body><p>Hello</p></body></html>"#;

    #[test]
    fn a_page_reads_its_open_graph_names() {
        let (found, picture) = read_page("https://www.example.org/news/rain", PAGE);
        assert_eq!(found.title, "Rain on Sunday & a cold 'change'");
        assert_eq!(found.line, "Showers clearing by noon, then fine.");
        assert_eq!(found.site, "Example News");
        assert_eq!(found.host, "www.example.org");
        assert_eq!(found.address, "https://www.example.org/news/rain");
        assert_eq!(
            picture.as_deref(),
            Some("https://www.example.org/pictures/rain.png")
        );
    }

    #[test]
    fn falls_back_to_the_title_and_the_host() {
        let html = "<html><head><TITLE>\n  Plain   page\n</TITLE><meta name=\"description\" content=\"About it\"></head></html>";
        let (found, picture) = read_page("https://www.example.org/", html);
        assert_eq!(found.title, "Plain page");
        assert_eq!(found.line, "About it");
        assert_eq!(found.site, "example.org");
        assert_eq!(picture, None);
    }

    #[test]
    fn scripts_comments_and_styles_say_nothing() {
        let html = r#"<style>meta{}</style><script><title>no</title><meta property="og:title" content="no"></script>
<!-- <title>no</title> --><textarea><meta name="description" content="no"></textarea>"#;
        let (found, _) = read_page("https://example.org/", html);
        assert_eq!(found.title, "");
        assert_eq!(found.line, "");
    }

    #[test]
    fn words_cant_hide_or_turn_round() {
        let html = "<meta property=\"og:title\" content=\"Pay\u{202e}gnp.exe\u{202c} now\u{200b}\u{0007}\">";
        let (found, _) = read_page("https://example.org/", html);
        assert_eq!(found.title, "Paygnp.exe now");
        let long = format!(
            "<meta property=\"og:title\" content=\"{}\">",
            "word ".repeat(100)
        );
        let (found, _) = read_page("https://example.org/", &long);
        assert_eq!(found.title.chars().count(), TITLE_MOST);
        assert!(found.title.ends_with('…'));
    }

    #[test]
    fn a_picture_must_be_a_name_and_https() {
        for (image, kept) in [
            ("https://cdn.example.org/a.jpg", true),
            ("//cdn.example.org/a.jpg", true),
            ("http://cdn.example.org/a.jpg", false),
            ("https://10.0.0.5/a.jpg", false),
            ("https://203.0.113.9/a.jpg", false),
            ("https://nas.local/a.jpg", false),
            ("data:image/png;base64,AAAA", false),
        ] {
            let html = format!("<meta property=\"og:image\" content=\"{image}\">");
            let (_, picture) = read_page("https://example.org/", &html);
            assert_eq!(picture.is_some(), kept, "{image}");
        }
    }

    #[test]
    fn only_names_out_on_the_internet() {
        assert_eq!(
            check_address(" https://example.org/a?b "),
            Ok("https://example.org/a?b".to_string())
        );
        for (url, why) in [
            (
                "http://example.org/",
                PreviewError::Fetch(FetchError::NotHttps),
            ),
            (
                "ftp://example.org/",
                PreviewError::Fetch(FetchError::NotHttps),
            ),
            ("https://93.184.216.34/", PreviewError::NotAName),
            ("https://[2606:4700::1111]/", PreviewError::NotAName),
            ("https://127.1/", PreviewError::NotAName),
            ("https://2130706433/", PreviewError::NotAName),
            ("https://0x7f.1/", PreviewError::NotAName),
            ("https://0177.0.0.1/", PreviewError::NotAName),
            ("https://user@example.org/", PreviewError::NotAName),
            ("https://", PreviewError::NotAName),
            ("https://localhost/", PreviewError::Fetch(FetchError::Local)),
            ("https://nas.local/", PreviewError::Fetch(FetchError::Local)),
            ("https://router/", PreviewError::Fetch(FetchError::Local)),
        ] {
            assert_eq!(check_address(url), Err(why), "{url}");
        }
    }

    #[test]
    fn every_redirect_is_checked_again() {
        let from = "https://short.example/abc";
        assert_eq!(
            next_address(from, "/full/page").as_deref(),
            Ok("https://short.example/full/page")
        );
        assert_eq!(
            next_address(from, "https://news.example.org/x").as_deref(),
            Ok("https://news.example.org/x")
        );
        assert_eq!(
            next_address(from, "http://news.example.org/x"),
            Err(PreviewError::Fetch(FetchError::NotHttps))
        );
        assert_eq!(
            next_address(from, "https://169.254.169.254/latest"),
            Err(PreviewError::NotAName)
        );
        assert_eq!(
            next_address(from, "//intranet.lan/"),
            Err(PreviewError::Fetch(FetchError::Local))
        );
    }

    #[test]
    fn refused_before_anything_goes() {
        // no network in the checks: each of these stops before a look-up
        assert_eq!(
            preview("http://example.org/"),
            Err(PreviewError::Fetch(FetchError::NotHttps))
        );
        assert_eq!(preview("https://10.0.0.1/"), Err(PreviewError::NotAName));
        assert_eq!(
            preview("https://printer.home.arpa/"),
            Err(PreviewError::Fetch(FetchError::Local))
        );
    }

    #[test]
    fn pictures_by_their_first_bytes() {
        assert_eq!(
            picture_kind(&[0xff, 0xd8, 0xff, 0xe0]),
            Some(PictureKind::Jpeg)
        );
        assert_eq!(picture_kind(b"GIF89a.."), Some(PictureKind::Gif));
        assert_eq!(
            picture_kind(b"RIFF\0\0\0\0WEBPVP8 "),
            Some(PictureKind::Webp)
        );
        assert_eq!(picture_kind(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(picture_kind(b"<svg"), None);
        assert!(is_page("text/html; charset=utf-8"));
        assert!(is_page("application/xhtml+xml"));
        assert!(!is_page("image/png"));
        assert!(!is_page(""));
    }

    #[test]
    fn entities_and_odd_ampersands() {
        assert_eq!(
            entities("Fish &amp; chips &copy; &#65;&#x42; & more &#0; &;"),
            "Fish & chips &copy; AB & more &#0; &;"
        );
    }
}
