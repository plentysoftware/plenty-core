//! The readable copy of a page (Plenty Bookmarks handover §8.4): the article found by `libreadability` (a port of
//! readeck's Go port of Mozilla's Readability, picked over `readabilityrs` in the 16 December 2026 trial: it kept
//! less of the menus, comments and author boxes, and was 5 to 15 times faster), then cleaned by `ammonia` down to a
//! small set of tags. Pictures are listed (at most [`MAX_PICTURES`]) for the app to fetch and keep by hash.
//!
//! A page with no article in it (a front page, a list of links, an error page) gives `None`, rather than a copy
//! that's all menu.

use std::collections::HashSet;

use scraper::{Html, Selector};

/// Pictures kept with one copy at most.
pub const MAX_PICTURES: usize = 40;
/// Bytes of pictures kept with one copy at most.
pub const MAX_PICTURE_BYTES: usize = 20 * 1024 * 1024;
/// The biggest PDF kept as a page copy.
pub const MAX_PDF_BYTES: usize = 50 * 1024 * 1024;
/// Words read a minute, for the reading time.
pub const WORDS_A_MINUTE: usize = 230;
/// Fewer words than this and it isn't an article.
const MIN_WORDS: usize = 80;
/// More of the words in links than this and it's a menu, not an article.
const MAX_LINK_SHARE: f64 = 0.5;

/// The tags a copy may keep.
pub const TAGS: [&str; 30] = [
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "p",
    "br",
    "hr",
    "ul",
    "ol",
    "li",
    "a",
    "img",
    "figure",
    "figcaption",
    "blockquote",
    "pre",
    "code",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "em",
    "strong",
    "b",
    "i",
    "sub",
];

/// A readable copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// The article's title.
    pub title: String,
    /// The cleaned HTML (only [`TAGS`]; links and pictures made whole).
    pub html: String,
    /// The plain text, for search.
    pub text: String,
    /// How many words.
    pub words: usize,
    /// The pictures' addresses, in order, at most [`MAX_PICTURES`].
    pub pictures: Vec<String>,
    /// The byline, if the page gave one.
    pub byline: Option<String>,
}

impl Copy {
    /// Minutes to read it.
    pub fn minutes(&self) -> usize {
        reading_minutes(self.words)
    }
}

/// Minutes to read so many words: words ÷ 230, rounded up, at least 1.
///
/// ```
/// assert_eq!(plenty_links::readable::reading_minutes(0), 1);
/// assert_eq!(plenty_links::readable::reading_minutes(230), 1);
/// assert_eq!(plenty_links::readable::reading_minutes(231), 2);
/// ```
pub fn reading_minutes(words: usize) -> usize {
    words.div_ceil(WORDS_A_MINUTE).max(1)
}

fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

fn link_share(html: &str) -> f64 {
    let doc = Html::parse_fragment(html);
    let all: usize = doc.root_element().text().map(count_words).sum();
    let Ok(a) = Selector::parse("a") else {
        return 0.0;
    };
    let linked: usize = doc
        .select(&a)
        .map(|e| e.text().map(count_words).sum::<usize>())
        .sum();
    if all == 0 {
        1.0
    } else {
        linked as f64 / all as f64
    }
}

/// Cleans article HTML down to [`TAGS`], making links and pictures whole against `base`.
pub fn clean_html(html: &str, base: &str) -> String {
    let tags: HashSet<&str> = TAGS.iter().copied().collect();
    let mut b = ammonia::Builder::default();
    b.tags(tags)
        .generic_attributes(HashSet::new())
        .tag_attributes(
            [
                ("a", ["href"].into_iter().collect()),
                ("img", ["src", "alt"].into_iter().collect()),
            ]
            .into_iter()
            .collect(),
        )
        .url_schemes(["http", "https", "mailto"].into_iter().collect())
        .link_rel(Some("noopener noreferrer"))
        .strip_comments(true);
    if let Ok(u) = url::Url::parse(base) {
        b.url_relative(ammonia::UrlRelative::RewriteWithBase(u));
    } else {
        b.url_relative(ammonia::UrlRelative::Deny);
    }
    b.clean(html).to_string()
}

/// Every picture's address in cleaned HTML, in order, each once, at most [`MAX_PICTURES`].
pub fn pictures_in(html: &str) -> Vec<String> {
    let doc = Html::parse_fragment(html);
    let Ok(img) = Selector::parse("img[src]") else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for e in doc.select(&img) {
        if let Some(src) = e.value().attr("src") {
            if src.starts_with("http") && !out.iter().any(|o| o == src) {
                out.push(src.to_string());
            }
        }
        if out.len() >= MAX_PICTURES {
            break;
        }
    }
    out
}

/// The readable copy of a page fetched from `address`, or `None` when it has no article in it.
pub fn copy(address: &str, html: &str) -> Option<Copy> {
    let base = url::Url::parse(address).ok().map(|_| address);
    let article = libreadability::extract(html, base).ok()?;
    let cleaned = clean_html(&article.content, address);
    let text = article
        .text_content
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let words = count_words(&text);
    if words < MIN_WORDS || link_share(&cleaned) > MAX_LINK_SHARE {
        return None;
    }
    let title = crate::details::tidy(&article.title, crate::details::TITLE_MAX);
    Some(Copy {
        title,
        pictures: pictures_in(&cleaned),
        html: cleaned,
        text,
        words,
        byline: Some(article.byline.trim().to_string()).filter(|b| !b.is_empty()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn para(n: usize, word: &str) -> String {
        format!("<p>{}</p>", vec![word; n].join(" "))
    }

    fn article_page() -> String {
        format!(
            r#"<html><head><title>Setting up a Zigbee coordinator</title></head><body>
            <nav><a href="/">Home</a> <a href="/docs">Docs</a> <a href="/blog">Blog</a></nav>
            <article><h1>Setting up a Zigbee coordinator</h1>
            {}<figure><img src="/img/stick.jpg" alt="The stick"><figcaption>The stick</figcaption></figure>
            {}<script>track()</script><p onclick="x()">Use a <a href="/usb">short USB lead</a>.</p>
            <iframe src="https://ads.example/"></iframe></article>
            <footer>Subscribe to our newsletter. Privacy policy.</footer></body></html>"#,
            para(150, "coordinator"),
            para(150, "network")
        )
    }

    #[test]
    fn an_article() {
        let c = copy("https://www.home-assistant.io/z/", &article_page()).unwrap();
        assert!(c.words >= 300, "{}", c.words);
        assert_eq!(c.minutes(), 2);
        assert!(c.html.contains("<figure>"));
        assert!(!c.html.contains("<script"));
        assert!(!c.html.contains("onclick"));
        assert!(!c.html.contains("iframe"));
        assert!(!c.text.contains("Subscribe"));
        assert_eq!(
            c.pictures,
            vec!["https://www.home-assistant.io/img/stick.jpg"]
        );
        assert!(c
            .html
            .contains(r#"href="https://www.home-assistant.io/usb""#));
    }

    #[test]
    fn a_list_of_links_is_not_an_article() {
        let links: String = (0..200)
            .map(|i| format!("<li><a href='/p{i}'>Story number {i} today</a></li>"))
            .collect();
        let page = format!("<html><body><ul>{links}</ul></body></html>");
        assert_eq!(copy("https://news.example/", &page), None);
        assert_eq!(
            copy(
                "https://e.com/",
                "<html><body><p>Page not found.</p></body></html>"
            ),
            None
        );
        assert_eq!(copy("https://e.com/", ""), None);
    }

    #[test]
    fn pictures_are_capped() {
        let imgs: String = (0..60)
            .map(|i| format!("<img src='https://e.com/{i}.jpg'>"))
            .collect();
        let html = clean_html(&imgs, "https://e.com/");
        assert_eq!(pictures_in(&html).len(), MAX_PICTURES);
        assert!(
            clean_html("<img src='data:image/png;base64,AAAA'>", "https://e.com/")
                .find("data:")
                .is_none()
        );
    }

    #[test]
    fn only_the_small_set_of_tags() {
        let out = clean_html(
            "<div><h2>Hi</h2><style>p{}</style><table><tr><td>1</td></tr></table><pre><code>x</code></pre><span>s</span></div>",
            "https://e.com/",
        );
        assert_eq!(out, "<h2>Hi</h2><table><tbody><tr><td>1</td></tr></tbody></table><pre><code>x</code></pre>s");
    }
}
