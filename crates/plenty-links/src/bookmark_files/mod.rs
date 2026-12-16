//! Browser bookmark files, both ways (Plenty Bookmarks handover §9.4): the Netscape HTML file every browser reads
//! and writes ([`netscape`]), and XBEL, floccus's file ([`xbel`]). Both read into the same tree of [`Item`]s.
//!
//! Reading never fails and never panics: whatever can't be read is left out, and the reader says how much it found.
//! Folders deeper than [`MAX_DEPTH`] are kept at that depth; at most [`MAX_ITEMS`] items are read.

pub mod netscape;
pub mod xbel;

/// Folders nest at most this deep (handover §8.11).
pub const MAX_DEPTH: usize = 20;
/// Items read from one file at most (handover §8.11, links per person).
pub const MAX_ITEMS: usize = 200_000;
/// The longest tag kept.
pub const TAG_MAX: usize = 60;
/// The longest note kept.
pub const NOTE_MAX: usize = 20_000;

/// A folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folder {
    /// Its name.
    pub title: String,
    /// When it was made, in ms since 1970.
    pub added: Option<i64>,
    /// When it last changed, in ms since 1970.
    pub modified: Option<i64>,
    /// The browser's bookmarks bar (`PERSONAL_TOOLBAR_FOLDER`).
    pub toolbar: bool,
    /// What's in it, in order.
    pub children: Vec<Item>,
}

/// A link.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Link {
    /// The address.
    pub url: String,
    /// The title.
    pub title: String,
    /// When it was added, in ms since 1970.
    pub added: Option<i64>,
    /// When it last changed, in ms since 1970.
    pub modified: Option<i64>,
    /// Its tags.
    pub tags: Vec<String>,
    /// Its note (`<DD>`, XBEL's `desc`).
    pub note: Option<String>,
    /// Its site icon (a `data:` address, or an address).
    pub icon: Option<String>,
    /// Firefox's keyword (`SHORTCUTURL`).
    pub shortcut: Option<String>,
    /// On the reading list (linkding's `TOREAD`, Pocket's unread).
    pub to_read: bool,
}

/// One thing in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A folder.
    Folder(Folder),
    /// A link.
    Link(Link),
    /// A separator line.
    Separator,
}

impl Folder {
    /// Every link in this folder and the folders inside it, with the folder names on the way (`["Recipes",
    /// "Dinners"]`).
    pub fn links(&self) -> Vec<(Vec<String>, &Link)> {
        let mut out = Vec::new();
        walk(self, &mut Vec::new(), &mut out);
        out
    }

    /// How many links and folders are inside, all the way down.
    pub fn counts(&self) -> (usize, usize) {
        let mut links = 0;
        let mut folders = 0;
        for c in &self.children {
            match c {
                Item::Link(_) => links += 1,
                Item::Folder(f) => {
                    let (l, d) = f.counts();
                    links += l;
                    folders += d + 1;
                }
                Item::Separator => {}
            }
        }
        (links, folders)
    }
}

fn walk<'a>(f: &'a Folder, path: &mut Vec<String>, out: &mut Vec<(Vec<String>, &'a Link)>) {
    for c in &f.children {
        match c {
            Item::Link(l) => out.push((path.clone(), l)),
            Item::Folder(sub) => {
                path.push(sub.title.clone());
                walk(sub, path, out);
                path.pop();
            }
            Item::Separator => {}
        }
    }
}

/// Tags from a comma-separated list: trimmed, empty ones dropped, at most [`TAG_MAX`] characters, each once.
pub fn split_tags(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in s.split(',') {
        let t: String = t.trim().chars().take(TAG_MAX).collect();
        if !t.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&t)) {
            out.push(t);
        }
    }
    out
}

/// A browser's time as ms since 1970: seconds (most browsers), ms, or µs (Chrome's own file), told apart by size.
pub fn time_of(s: &str) -> Option<i64> {
    let n: i64 = s
        .trim()
        .parse()
        .ok()
        .or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64))?;
    if n <= 0 {
        return None;
    }
    Some(if n > 100_000_000_000_000 {
        n / 1000
    } else if n > 100_000_000_000 {
        n
    } else {
        n.saturating_mul(1000)
    })
}

/// Escapes text for HTML or XML (`&`, `<`, `>`, `"`, `'`).
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if (c as u32) < 0x20 && !matches!(c, '\n' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}

/// Undoes HTML entities: the common named ones and every numeric one.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let after = rest.get(i + 1..).unwrap_or("");
        let end = after.find(';').filter(|e| *e <= 10);
        let decoded = end.and_then(|e| {
            let name = after.get(..e)?;
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                n if n.starts_with("#x") || n.starts_with("#X") => {
                    u32::from_str_radix(n.get(2..)?, 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                n if n.starts_with('#') => n.get(1..)?.parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            }?;
            Some((c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = after.get(e + 1..).unwrap_or("");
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

/// Whether an address may go into an exported file: `http`, `https` and `ftp` only.
pub fn exportable(url: &str) -> bool {
    let l = url.trim_start().to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("ftp://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(time_of("1702339200"), Some(1_702_339_200_000));
        assert_eq!(time_of("1702339200000"), Some(1_702_339_200_000));
        assert_eq!(time_of("1702339200000000"), Some(1_702_339_200_000));
        assert_eq!(time_of("0"), None);
        assert_eq!(time_of("soon"), None);
    }

    #[test]
    fn entities_both_ways() {
        let s = r#"Fish & "chips" <b> 'today'"#;
        assert_eq!(unescape(&escape(s)), s);
        assert_eq!(
            unescape("&#233;t&#xE9; &nbsp;&amp;amp; &bogus; & x"),
            "été \u{a0}&amp; &bogus; & x"
        );
    }

    #[test]
    fn tags() {
        assert_eq!(
            split_tags(" cooking, Cooking ,,pans "),
            vec!["cooking", "pans"]
        );
        assert_eq!(
            split_tags(&"x".repeat(70)).first().map(String::len),
            Some(TAG_MAX)
        );
    }
}
