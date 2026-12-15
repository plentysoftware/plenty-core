//! Reading web pages the person gives an app (Plenty Core, branch `recipes-core`): Plenty Recipes' recipe links,
//! and Plenty Warranty's product pages when it next updates (Standard §4.4, "HTML reading: `scraper`"; §4.5, the
//! second app to need a piece builds it once in Core).
//!
//! - **What's in a page** ([`Page`]): its JSON-LD blocks (one, a list, or a `@graph`), the things of one schema.org
//!   type in them ([`things_of_type`]), its meta tags (`og:image`), its microdata (`itemprop`), its title, and its
//!   words.
//! - **Words** ([`plain`]): an HTML fragment as plain text, line breaks kept, entities undone; [`page_text`] reads a
//!   page's bytes in the character set it names.
//! - **Addresses** ([`resolve`], [`find_url`]) and **the safe-hop rule** ([`next_hop`]): https only, and never on to
//!   the phone itself or the person's own network, unless that is the one address they typed and confirmed. The
//!   fetch itself is `plenty_sync::http::fetch_hop`, which hands every redirect back so each hop is checked here.
//!
//! Nothing read is logged. Outside input never panics: a broken page reads as an empty one.
//!
//! ```
//! let page = plenty_web::Page::parse(r#"<script type="application/ld+json">{"@type":"Recipe","name":"Pavlova"}</script>"#);
//! let blocks = page.json_ld();
//! let found = plenty_web::things_of_type(&blocks, "Recipe");
//! assert_eq!(found[0]["name"], "Pavlova");
//! ```

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

use std::net::IpAddr;

use plenty_sync::net::{is_local_ip, parse_url};
use scraper::{ElementRef, Html, Node, Selector};
use serde_json::{Map, Value};

/// How deep JSON-LD is searched for things (`@graph` in `mainEntity` in a list…).
const MAX_DEPTH: usize = 6;

/// A web page, read once.
pub struct Page {
    doc: Html,
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Page")
    }
}

fn sel(s: &str) -> Option<Selector> {
    Selector::parse(s).ok()
}

impl Page {
    /// Reads a page's HTML (never fails: broken HTML reads as well as browsers manage).
    pub fn parse(html: &str) -> Page {
        Page {
            doc: Html::parse_document(html),
        }
    }

    /// Every JSON-LD block (`<script type="application/ld+json">`), in page order. A block that isn't JSON is left
    /// out; raw line breaks and tabs inside strings (common on recipe sites) are forgiven.
    pub fn json_ld(&self) -> Vec<Value> {
        let Some(s) = sel("script") else {
            return Vec::new();
        };
        self.doc
            .select(&s)
            .filter(|e| {
                e.value()
                    .attr("type")
                    .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/ld+json"))
            })
            .filter_map(|e| read_json(&e.text().collect::<String>()))
            .collect()
    }

    /// A meta tag's content by its `property` or `name` ("og:image", "description"), the first one found.
    pub fn meta(&self, key: &str) -> Option<String> {
        let s = sel("meta")?;
        self.doc.select(&s).find_map(|e| {
            let v = e.value();
            let named = v.attr("property").or_else(|| v.attr("name"))?;
            if named.trim().eq_ignore_ascii_case(key) {
                v.attr("content")
                    .map(|c| c.trim().to_string())
                    .filter(|c| !c.is_empty())
            } else {
                None
            }
        })
    }

    /// Every value of a microdata property (`itemprop="recipeIngredient"`), in page order: a `content` attribute
    /// when the element has one (meta tags, times), else its words with their line breaks (`<br>`, blocks). Empty ones
    /// are left out.
    pub fn microdata(&self, prop: &str) -> Vec<String> {
        let Some(s) = sel("[itemprop]") else {
            return Vec::new();
        };
        self.doc
            .select(&s)
            .filter(|e| {
                e.value()
                    .attr("itemprop")
                    .is_some_and(|p| p.split_whitespace().any(|w| w == prop))
            })
            .map(|e| match e.value().attr("content") {
                Some(c) => collapse(c),
                None => lines_of(e),
            })
            .filter(|t| !t.is_empty())
            .collect()
    }

    /// The page's `<title>`, tidied ("" when it has none).
    pub fn title(&self) -> String {
        sel("title")
            .and_then(|s| self.doc.select(&s).next().map(words_of))
            .unwrap_or_default()
    }

    /// The page's words without scripts and styles, one block a line.
    pub fn text(&self) -> String {
        let Some(s) = sel("body") else {
            return String::new();
        };
        self.doc
            .select(&s)
            .next()
            .map(|b| {
                let mut out = String::new();
                walk(*b, &mut out);
                tidy_lines(&out)
            })
            .unwrap_or_default()
    }
}

/// JSON from a script's text: `<!-- -->` around it taken off, control characters inside strings forgiven.
fn read_json(raw: &str) -> Option<Value> {
    let t = raw.trim();
    let t = t.strip_prefix("<!--").unwrap_or(t);
    let t = t.strip_suffix("-->").unwrap_or(t).trim();
    if t.is_empty() {
        return None;
    }
    serde_json::from_str(t).ok().or_else(|| {
        let mended: String = t
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        serde_json::from_str(&mended).ok()
    })
}

fn has_type(o: &Map<String, Value>, kind: &str) -> bool {
    let is = |t: &str| {
        let t = t.trim();
        let t = t.rsplit('/').next().unwrap_or(t);
        t.eq_ignore_ascii_case(kind)
    };
    match o.get("@type") {
        Some(Value::String(t)) => is(t),
        Some(Value::Array(a)) => a.iter().any(|v| v.as_str().is_some_and(is)),
        _ => false,
    }
}

fn collect<'a>(v: &'a Value, kind: &str, out: &mut Vec<&'a Map<String, Value>>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    match v {
        Value::Array(a) => a.iter().for_each(|x| collect(x, kind, out, depth + 1)),
        Value::Object(o) => {
            if has_type(o, kind) {
                out.push(o);
                return;
            }
            for key in ["@graph", "mainEntity", "mainEntityOfPage"] {
                if let Some(x) = o.get(key) {
                    collect(x, kind, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// Every thing of a schema.org type in JSON-LD blocks ("Recipe", "Product"): directly, in a list, in a `@graph`, or
/// under `mainEntity`; `@type` may be a list, and "http://schema.org/Recipe" counts as "Recipe". In page order.
///
/// ```
/// use serde_json::json;
/// let blocks = vec![json!({"@graph": [{"@type": "WebPage"}, {"@type": ["Recipe", "NewsArticle"], "name": "Soup"}]})];
/// assert_eq!(plenty_web::things_of_type(&blocks, "recipe").len(), 1);
/// ```
pub fn things_of_type<'a>(blocks: &'a [Value], kind: &str) -> Vec<&'a Map<String, Value>> {
    let mut out = Vec::new();
    for b in blocks {
        collect(b, kind, &mut out, 0);
    }
    out
}

// ------------------------------------------------------------------------------------------------ words

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "li"
            | "ul"
            | "ol"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "tr"
            | "section"
            | "article"
            | "header"
            | "footer"
            | "blockquote"
            | "dt"
            | "dd"
    )
}

fn walk(node: ego_tree::NodeRef<'_, Node>, out: &mut String) {
    for child in node.children() {
        match child.value() {
            Node::Text(t) => out.push_str(&t.text),
            Node::Element(e) => {
                let name = e.name();
                if matches!(name, "script" | "style" | "noscript" | "template") {
                    continue;
                }
                if name == "br" {
                    out.push('\n');
                    continue;
                }
                let block = is_block(name);
                if block {
                    out.push('\n');
                }
                walk(child, out);
                if block {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
}

fn lines_of(e: ElementRef<'_>) -> String {
    let mut out = String::new();
    walk(*e, &mut out);
    tidy_lines(&out)
}

fn words_of(e: ElementRef<'_>) -> String {
    let mut out = String::new();
    walk(*e, &mut out);
    collapse(&out)
}

/// Runs of spaces, tabs and line breaks as one space; no-break spaces as spaces; trimmed.
fn collapse(s: &str) -> String {
    s.split(|c: char| c.is_whitespace() || c == '\u{a0}')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Each line's spaces collapsed, blank lines dropped.
fn tidy_lines(s: &str) -> String {
    s.lines()
        .map(collapse)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// An HTML fragment as plain words (a recipe's step, a description that came with tags and entities in it): `<br>`
/// and block tags become line breaks, entities are undone, runs of spaces become one, blank lines go. Text without
/// any tags comes back with only its entities undone and spaces tidied.
///
/// ```
/// assert_eq!(plenty_web::plain("Mix&nbsp;<b>well</b>.<br>Bake &amp; serve."), "Mix well.\nBake & serve.");
/// assert_eq!(plenty_web::plain("  Just   words "), "Just words");
/// ```
pub fn plain(fragment: &str) -> String {
    if fragment.trim().is_empty() {
        return String::new();
    }
    let doc = Html::parse_fragment(fragment);
    let mut out = String::new();
    walk(doc.tree.root(), &mut out);
    tidy_lines(&out)
}

/// A page's bytes as text, in the character set its `Content-Type` names, else its `<meta charset>`, else UTF-8.
/// Windows-1252 and ISO-8859-1 are read exactly; anything else unknown is read as UTF-8, with broken bytes as �.
///
/// ```
/// assert_eq!(plenty_web::page_text(b"caf\xe9", "text/html; charset=ISO-8859-1"), "café");
/// assert_eq!(plenty_web::page_text("café".as_bytes(), "text/html"), "café");
/// ```
pub fn page_text(bytes: &[u8], content_type: &str) -> String {
    let named = charset(content_type).or_else(|| {
        let head = String::from_utf8_lossy(bytes.get(..bytes.len().min(2048)).unwrap_or(bytes))
            .to_ascii_lowercase();
        let at = head.find("charset=")?;
        let rest = head.get(at + 8..)?;
        charset(&format!("charset={rest}"))
    });
    match named.as_deref() {
        Some("windows-1252" | "cp1252" | "iso-8859-1" | "latin1" | "latin-1" | "us-ascii") => {
            bytes.iter().map(|&b| win1252(b)).collect()
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn charset(content_type: &str) -> Option<String> {
    let lower = content_type.to_ascii_lowercase();
    let at = lower.find("charset=")?;
    let v: String = lower
        .get(at + 8..)?
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    (!v.is_empty()).then_some(v)
}

/// One Windows-1252 byte (a superset of ISO-8859-1 as browsers read both).
fn win1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&b) {
        HIGH.get(usize::from(b - 0x80)).copied().unwrap_or('?')
    } else {
        char::from(b)
    }
}

// ------------------------------------------------------------------------------------------------ addresses

/// The first web address in some text ("Look at this https://example.com/pav."), its trailing full stop, comma or
/// bracket left off.
///
/// ```
/// assert_eq!(plenty_web::find_url("Try this: https://example.com/pav.").as_deref(), Some("https://example.com/pav"));
/// assert_eq!(plenty_web::find_url("no link here"), None);
/// ```
pub fn find_url(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let at = [lower.find("https://"), lower.find("http://")]
        .into_iter()
        .flatten()
        .min()?;
    let rest = text.get(at..)?;
    let end = rest
        .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''))
        .unwrap_or(rest.len());
    let url = rest
        .get(..end)?
        .trim_end_matches(['.', ',', ')', ';', '!', '?']);
    (url.len() > 8).then(|| url.to_string())
}

/// `href` made whole against the page `base` it was found on (as a browser does): a whole address as it is, `//host`
/// with the page's scheme, `/path` on the page's host, and a relative path beside the page. "" for a `href` that
/// isn't a web address (`javascript:`, `mailto:`).
///
/// ```
/// use plenty_web::resolve;
/// let base = "https://example.com/recipes/pav?x=1";
/// assert_eq!(resolve(base, "/img/a.jpg"), "https://example.com/img/a.jpg");
/// assert_eq!(resolve(base, "a.jpg"), "https://example.com/recipes/a.jpg");
/// assert_eq!(resolve(base, "//cdn.example.com/a.jpg"), "https://cdn.example.com/a.jpg");
/// assert_eq!(resolve(base, "http://other.com/a.jpg"), "http://other.com/a.jpg");
/// assert_eq!(resolve(base, "mailto:x@y.z"), "");
/// ```
pub fn resolve(base: &str, href: &str) -> String {
    let h = href.trim();
    let lower = h.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return h.to_string();
    }
    if h.split(['/', '?', '#'])
        .next()
        .is_some_and(|first| first.contains(':'))
    {
        return String::new();
    }
    let Some(u) = parse_url(base) else {
        return String::new();
    };
    if u.scheme != "http" && u.scheme != "https" {
        return String::new();
    }
    let host = if u.host.contains(':') {
        format!("[{}]", u.host)
    } else {
        u.host.clone()
    };
    let origin = match u.port {
        Some(p) => format!("{}://{host}:{p}", u.scheme),
        None => format!("{}://{host}", u.scheme),
    };
    if let Some(rest) = h.strip_prefix("//") {
        return format!("{}://{rest}", u.scheme);
    }
    if h.starts_with('/') {
        return format!("{origin}{h}");
    }
    let path = u.rest.split(['?', '#']).next().unwrap_or("");
    if h.is_empty() {
        return base.trim().to_string();
    }
    if h.starts_with('?') || h.starts_with('#') {
        return format!("{origin}{path}{h}");
    }
    let dir = match path.rfind('/') {
        Some(i) => path.get(..=i).unwrap_or("/"),
        None => "/",
    };
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    let (h_path, tail) = match h.find(['?', '#']) {
        Some(i) => (h.get(..i).unwrap_or(h), h.get(i..).unwrap_or("")),
        None => (h, ""),
    };
    let segs: Vec<&str> = h_path.split('/').collect();
    let last = segs.len().saturating_sub(1);
    let mut trailing = false;
    for (i, seg) in segs.iter().enumerate() {
        match *seg {
            "." => trailing = i == last,
            ".." => {
                parts.pop();
                trailing = i == last;
            }
            "" => trailing = i == last,
            s => {
                parts.push(s);
                trailing = false;
            }
        }
    }
    let joined = parts.join("/");
    let slash = if trailing && !joined.is_empty() {
        "/"
    } else {
        ""
    };
    format!("{origin}/{joined}{slash}{tail}")
}

/// Looks a host up: every address it has (`plenty_sync::net::system_resolve` on the phone; a fixed answer in tests).
pub type Resolver<'a> = dyn Fn(&str) -> Option<Vec<IpAddr>> + 'a;

/// Out on the internet: an IP address that isn't the phone itself, the person's own network (private, link-local,
/// Tailscale's 100.64/10, fc00::/7), unspecified or multicast.
pub fn is_public_ip(ip: IpAddr) -> bool {
    !is_local_ip(ip) && !ip.is_unspecified() && !ip.is_multicast() && !ip.is_loopback()
}

/// Whether an address is out on the internet: a web address whose host isn't "localhost" or a local name, and every
/// address it has is public ([`is_public_ip`]). Unknown or unreadable is not public. Does a lookup: never on the
/// screen's thread.
///
/// ```
/// let to = |ip: &'static str| move |_: &str| Some(vec![ip.parse().unwrap()]);
/// assert!(plenty_web::is_public("https://example.com/a", &to("93.184.216.34")));
/// assert!(!plenty_web::is_public("https://router.example.com/", &to("192.168.1.1")));
/// assert!(!plenty_web::is_public("http://[::1]/", &to("8.8.8.8")));
/// ```
pub fn is_public(url: &str, resolve: &Resolver<'_>) -> bool {
    let Some(u) = parse_url(url) else {
        return false;
    };
    if u.scheme != "http" && u.scheme != "https" {
        return false;
    }
    let host = u.host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host == "localhost" || plenty_sync::net::is_local(&host) {
        // a literal address is judged by itself below; a local name never is public
        if host.parse::<IpAddr>().is_err() {
            return false;
        }
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return is_public_ip(ip);
    }
    match resolve(&host) {
        Some(found) => !found.is_empty() && found.into_iter().all(is_public_ip),
        None => false,
    }
}

/// Why a hop wasn't taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HopProblem {
    /// Not an http or https web address.
    NotWeb,
    /// It leads to this phone or the person's own network, which a page from the internet may never reach.
    OwnNetwork,
}

/// The host of `url`, lower case and without brackets ("" when it has none).
pub fn host_of(url: &str) -> String {
    parse_url(url)
        .map(|u| u.host.trim_end_matches('.').to_ascii_lowercase())
        .unwrap_or_default()
}

/// The address to fetch next, or why not (every hop is checked: the link given, each redirect, a picture the page
/// names). `confirmed_local` is the host of the link the person typed or pasted themselves and confirmed when it
/// was on their own network ("That link is on your own network. Check it, then tap Get recipe."): only that host
/// may be reached in their network, and only it over plain http. Everything else must be out on the internet, and
/// plain http to it becomes https.
///
/// ```
/// use plenty_web::{next_hop, HopProblem};
/// let public = |_: &str| Some(vec!["93.184.216.34".parse().unwrap()]);
/// let home = |_: &str| Some(vec!["192.168.1.20".parse().unwrap()]);
/// assert_eq!(next_hop("http://example.com/pav", None, &public).as_deref(), Ok("https://example.com/pav"));
/// assert_eq!(next_hop("https://example.com/", None, &home), Err(HopProblem::OwnNetwork));
/// assert_eq!(next_hop("http://mealie.lan:9000/r/1", Some("mealie.lan"), &home).as_deref(), Ok("http://mealie.lan:9000/r/1"));
/// assert_eq!(next_hop("ftp://example.com/", None, &public), Err(HopProblem::NotWeb));
/// ```
pub fn next_hop(
    address: &str,
    confirmed_local: Option<&str>,
    resolve: &Resolver<'_>,
) -> Result<String, HopProblem> {
    let a = address.trim();
    let Some(u) = parse_url(a) else {
        return Err(HopProblem::NotWeb);
    };
    if u.scheme != "http" && u.scheme != "https" {
        return Err(HopProblem::NotWeb);
    }
    let host = u.host.trim_end_matches('.').to_ascii_lowercase();
    let confirmed = confirmed_local
        .map(|h| {
            h.trim()
                .trim_matches(['[', ']'])
                .trim_end_matches('.')
                .to_ascii_lowercase()
        })
        .filter(|h| !h.is_empty());
    if confirmed.as_deref() == Some(host.as_str()) {
        return Ok(a.to_string());
    }
    if !is_public(a, resolve) {
        return Err(HopProblem::OwnNetwork);
    }
    if u.scheme == "http" {
        return Ok(format!("https://{}", a.get(7..).unwrap_or("")));
    }
    Ok(a.to_string())
}

#[cfg(test)]
mod tests;
