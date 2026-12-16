//! The Netscape bookmark file (`<!DOCTYPE NETSCAPE-Bookmark-file-1>`): `<DT><H3>` folders, `<DT><A HREF ADD_DATE
//! LAST_MODIFIED TAGS>` links, `<DD>` notes, `<HR>` separators. Read the way every browser writes it: Firefox (with
//! `<p>` after every `<DL>`, `ICON_URI`, `SHORTCUTURL`), Chrome, Edge, Brave and Vivaldi (with `ICON` data),
//! Safari (no `<p>`, its Reading List folder), Pocket (`<ul><li>` with `time_added` and `tags`), and linkding
//! (`TAGS`, `TOREAD`). Written as Firefox and Chrome both read it, every address and tag escaped, and only `http`,
//! `https` and `ftp` addresses.

use super::{
    escape, exportable, split_tags, time_of, unescape, Folder, Item, Link, MAX_DEPTH, MAX_ITEMS,
    NOTE_MAX,
};

/// What a file held.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// Everything, under one top folder (named by the file's `<H1>`, if any).
    pub root: Folder,
    /// Items left out because the file had more than [`MAX_ITEMS`].
    pub left_out: usize,
}

struct Tag {
    name: String,
    closing: bool,
    attrs: Vec<(String, String)>,
}

impl Tag {
    fn attr(&self, names: &[&str]) -> Option<&str> {
        names.iter().find_map(|n| {
            self.attrs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(n))
                .map(|(_, v)| v.as_str())
        })
    }
}

/// Reads one tag starting just after `<`; the tag and where it ends.
fn read_tag(s: &str) -> Option<(Tag, usize)> {
    let b = s.as_bytes();
    let mut i = 0;
    let closing = b.first() == Some(&b'/');
    if closing {
        i += 1;
    }
    let start = i;
    while b.get(i).is_some_and(|c| c.is_ascii_alphanumeric()) {
        i += 1;
    }
    if i == start {
        return None;
    }
    let name = s.get(start..i)?.to_ascii_uppercase();
    let mut attrs = Vec::new();
    loop {
        while b
            .get(i)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b'/')
        {
            i += 1;
        }
        match b.get(i) {
            None => {
                return Some((
                    Tag {
                        name,
                        closing,
                        attrs,
                    },
                    i,
                ))
            }
            Some(b'>') => {
                return Some((
                    Tag {
                        name,
                        closing,
                        attrs,
                    },
                    i + 1,
                ))
            }
            _ => {}
        }
        let ks = i;
        while b
            .get(i)
            .is_some_and(|c| !c.is_ascii_whitespace() && !matches!(c, b'=' | b'>' | b'/'))
        {
            i += 1;
        }
        let key = s.get(ks..i)?.to_string();
        while b.get(i).is_some_and(|c| c.is_ascii_whitespace()) {
            i += 1;
        }
        let mut value = String::new();
        if b.get(i) == Some(&b'=') {
            i += 1;
            while b.get(i).is_some_and(|c| c.is_ascii_whitespace()) {
                i += 1;
            }
            match b.get(i) {
                Some(q @ (b'"' | b'\'')) => {
                    let q = *q;
                    let vs = i + 1;
                    let mut j = vs;
                    while b.get(j).is_some_and(|c| *c != q) {
                        j += 1;
                    }
                    value = unescape(s.get(vs..j).unwrap_or(""));
                    i = (j + 1).min(b.len());
                }
                _ => {
                    let vs = i;
                    while b
                        .get(i)
                        .is_some_and(|c| !c.is_ascii_whitespace() && *c != b'>')
                    {
                        i += 1;
                    }
                    value = unescape(s.get(vs..i).unwrap_or(""));
                }
            }
        }
        if key.is_empty() {
            i += 1;
        } else {
            attrs.push((key, value));
        }
    }
}

enum Capture {
    Folder(Folder),
    Link(Link),
    Note,
}

struct Builder {
    /// Open folders; `None` for a list opened without a folder heading (the top list, Pocket's lists).
    stack: Vec<Option<Folder>>,
    root: Folder,
    /// A folder heading read, waiting for its list.
    pending: Option<Folder>,
    count: usize,
    left_out: usize,
}

impl Builder {
    fn current(&mut self) -> &mut Folder {
        match self.stack.iter_mut().rev().find_map(Option::as_mut) {
            Some(f) => f,
            None => &mut self.root,
        }
    }

    fn depth(&self) -> usize {
        self.stack.iter().filter(|f| f.is_some()).count()
    }

    fn push(&mut self, item: Item) {
        if self.count >= MAX_ITEMS {
            self.left_out += 1;
            return;
        }
        self.count += 1;
        self.current().children.push(item);
    }

    /// A folder heading with no list after it is an empty folder.
    fn flush_pending(&mut self) {
        if let Some(f) = self.pending.take() {
            self.push(Item::Folder(f));
        }
    }

    fn open_list(&mut self) {
        match self.pending.take() {
            Some(f) if self.depth() < MAX_DEPTH => self.stack.push(Some(f)),
            Some(f) => {
                // too deep: its links go into the deepest folder allowed
                let _ = f;
                self.stack.push(None);
            }
            None => self.stack.push(None),
        }
    }

    fn close_list(&mut self) {
        self.flush_pending();
        if let Some(Some(f)) = self.stack.pop() {
            self.push(Item::Folder(f));
        }
    }

    fn last_link(&mut self) -> Option<&mut Link> {
        match self.current().children.last_mut() {
            Some(Item::Link(l)) => Some(l),
            _ => None,
        }
    }
}

fn link_from(tag: &Tag) -> Link {
    Link {
        url: tag.attr(&["HREF"]).unwrap_or("").trim().to_string(),
        title: String::new(),
        added: tag.attr(&["ADD_DATE", "TIME_ADDED"]).and_then(time_of),
        modified: tag.attr(&["LAST_MODIFIED"]).and_then(time_of),
        tags: tag.attr(&["TAGS"]).map(split_tags).unwrap_or_default(),
        note: None,
        icon: tag
            .attr(&["ICON", "ICON_URI"])
            .filter(|i| !i.is_empty())
            .map(str::to_string),
        shortcut: tag
            .attr(&["SHORTCUTURL"])
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        to_read: tag
            .attr(&["TOREAD"])
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true")),
    }
}

fn tidy_text(s: &str) -> String {
    unescape(&s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Reads a Netscape bookmark file.
///
/// ```
/// let r = plenty_links::bookmark_files::netscape::read(
///     r#"<DL><p><DT><H3>Recipes</H3><DL><p><DT><A HREF="https://e.com/" TAGS="dinner">Ragu</A></DL><p></DL><p>"#,
/// );
/// let links = r.root.links();
/// assert_eq!(links[0].0, vec!["Recipes"]);
/// assert_eq!(links[0].1.tags, vec!["dinner"]);
/// ```
pub fn read(text: &str) -> Read {
    let mut b = Builder {
        stack: Vec::new(),
        root: Folder::default(),
        pending: None,
        count: 0,
        left_out: 0,
    };
    let mut capture: Option<Capture> = None;
    let mut buf = String::new();
    let mut h1 = false;
    let mut pos = 0;
    while pos < text.len() {
        let rest = text.get(pos..).unwrap_or("");
        let Some(lt) = rest.find('<') else {
            buf.push_str(rest);
            break;
        };
        buf.push_str(rest.get(..lt).unwrap_or(""));
        let after = rest.get(lt + 1..).unwrap_or("");
        if after.starts_with("!--") {
            let end = after.find("-->").map(|e| e + 3).unwrap_or(after.len());
            pos += lt + 1 + end;
            continue;
        }
        if after.starts_with('!') || after.starts_with('?') {
            let end = after.find('>').map(|e| e + 1).unwrap_or(after.len());
            pos += lt + 1 + end;
            continue;
        }
        let Some((tag, used)) = read_tag(after) else {
            buf.push('<');
            pos += lt + 1;
            continue;
        };
        pos += lt + 1 + used;
        let name = tag.name.as_str();
        // inline tags inside a title or note are only their words
        if matches!(name, "B" | "I" | "EM" | "STRONG" | "SPAN" | "FONT" | "U") {
            continue;
        }
        if name == "BR" {
            buf.push('\n');
            continue;
        }
        // whatever was being read ends here
        match capture.take() {
            Some(Capture::Folder(mut f)) => {
                if tag.closing && name == "H3" {
                    f.title = tidy_text(&buf);
                    b.flush_pending();
                    b.pending = Some(f);
                    buf.clear();
                    continue;
                }
                f.title = tidy_text(&buf);
                b.flush_pending();
                b.pending = Some(f);
            }
            Some(Capture::Link(mut l)) => {
                l.title = tidy_text(&buf);
                if l.title.is_empty() {
                    l.title = l.url.clone();
                }
                if !l.url.is_empty() {
                    b.flush_pending();
                    b.push(Item::Link(l));
                }
                if tag.closing && name == "A" {
                    buf.clear();
                    continue;
                }
            }
            Some(Capture::Note) => {
                let note: String = unescape(buf.trim()).chars().take(NOTE_MAX).collect();
                if !note.is_empty() {
                    if let Some(l) = b.last_link() {
                        l.note = Some(note);
                    }
                }
            }
            None => {
                if h1 && tag.closing && name == "H1" {
                    b.root.title = tidy_text(&buf);
                    h1 = false;
                }
            }
        }
        buf.clear();
        if tag.closing {
            if matches!(name, "DL" | "UL" | "OL") {
                b.close_list();
            }
            continue;
        }
        match name {
            "H3" => {
                b.flush_pending();
                capture = Some(Capture::Folder(Folder {
                    title: String::new(),
                    added: tag.attr(&["ADD_DATE"]).and_then(time_of),
                    modified: tag.attr(&["LAST_MODIFIED"]).and_then(time_of),
                    toolbar: tag
                        .attr(&["PERSONAL_TOOLBAR_FOLDER"])
                        .is_some_and(|v| v.eq_ignore_ascii_case("true")),
                    children: Vec::new(),
                }));
            }
            "A" => capture = Some(Capture::Link(link_from(&tag))),
            "DD" => capture = Some(Capture::Note),
            "DL" | "UL" | "OL" => b.open_list(),
            "HR" => {
                b.flush_pending();
                b.push(Item::Separator);
            }
            "H1" => h1 = true,
            _ => {}
        }
    }
    // the file ended: whatever was open is closed
    match capture {
        Some(Capture::Link(mut l)) if !l.url.is_empty() => {
            l.title = tidy_text(&buf);
            if l.title.is_empty() {
                l.title = l.url.clone();
            }
            b.push(Item::Link(l));
        }
        Some(Capture::Folder(mut f)) => {
            f.title = tidy_text(&buf);
            b.pending = Some(f);
        }
        Some(Capture::Note) => {
            let note: String = unescape(buf.trim()).chars().take(NOTE_MAX).collect();
            if let (false, Some(l)) = (note.is_empty(), b.last_link()) {
                l.note = Some(note);
            }
        }
        _ => {}
    }
    b.flush_pending();
    while !b.stack.is_empty() {
        b.close_list();
    }
    Read {
        root: b.root,
        left_out: b.left_out,
    }
}

fn write_folder(out: &mut String, f: &Folder, depth: usize) {
    let pad = "    ".repeat(depth);
    out.push_str(&pad);
    out.push_str("<DL><p>\n");
    for c in &f.children {
        match c {
            Item::Folder(sub) => {
                out.push_str(&pad);
                out.push_str("    <DT><H3");
                if let Some(a) = sub.added {
                    out.push_str(&format!(" ADD_DATE=\"{}\"", a / 1000));
                }
                if let Some(m) = sub.modified {
                    out.push_str(&format!(" LAST_MODIFIED=\"{}\"", m / 1000));
                }
                if sub.toolbar {
                    out.push_str(" PERSONAL_TOOLBAR_FOLDER=\"true\"");
                }
                out.push('>');
                out.push_str(&escape(&sub.title));
                out.push_str("</H3>\n");
                write_folder(out, sub, depth + 1);
            }
            Item::Link(l) if exportable(&l.url) => {
                out.push_str(&pad);
                out.push_str("    <DT><A HREF=\"");
                out.push_str(&escape(l.url.trim()));
                out.push('"');
                if let Some(a) = l.added {
                    out.push_str(&format!(" ADD_DATE=\"{}\"", a / 1000));
                }
                if let Some(m) = l.modified {
                    out.push_str(&format!(" LAST_MODIFIED=\"{}\"", m / 1000));
                }
                if let Some(i) = l.icon.as_deref().filter(|i| i.starts_with("data:image/")) {
                    out.push_str(" ICON=\"");
                    out.push_str(&escape(i));
                    out.push('"');
                }
                if let Some(s) = &l.shortcut {
                    out.push_str(" SHORTCUTURL=\"");
                    out.push_str(&escape(s));
                    out.push('"');
                }
                if !l.tags.is_empty() {
                    let tags: Vec<String> = l.tags.iter().map(|t| t.replace(',', " ")).collect();
                    out.push_str(" TAGS=\"");
                    out.push_str(&escape(&tags.join(",")));
                    out.push('"');
                }
                if l.to_read {
                    out.push_str(" TOREAD=\"1\"");
                }
                out.push('>');
                out.push_str(&escape(&l.title));
                out.push_str("</A>\n");
                if let Some(n) = l.note.as_deref().filter(|n| !n.is_empty()) {
                    out.push_str(&pad);
                    out.push_str("    <DD>");
                    out.push_str(&escape(n).replace('\n', "<BR>"));
                    out.push('\n');
                }
            }
            Item::Link(_) => {}
            Item::Separator => {
                out.push_str(&pad);
                out.push_str("    <HR>\n");
            }
        }
    }
    out.push_str(&pad);
    out.push_str("</DL><p>\n");
}

/// Writes a Netscape bookmark file of everything in `root` (its own title is the file's heading).
pub fn write(root: &Folder) -> String {
    let title = if root.title.is_empty() {
        "Bookmarks"
    } else {
        root.title.as_str()
    };
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<!-- This is an automatically generated file.\n     It will be read and overwritten.\n     DO NOT EDIT! -->\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n",
    );
    out.push_str(&format!(
        "<TITLE>{0}</TITLE>\n<H1>{0}</H1>\n",
        escape(title)
    ));
    write_folder(&mut out, root, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<!-- This is an automatically generated file.
     It will be read and overwritten.
     DO NOT EDIT! -->
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<meta http-equiv="Content-Security-Policy"
      content="default-src 'self'; script-src 'none'; img-src data: *; object-src 'none'"></meta>
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks Menu</H1>

<DL><p>
    <DT><H3 ADD_DATE="1702339200" LAST_MODIFIED="1702339300">Mozilla Firefox</H3>
    <DL><p>
        <DT><A HREF="https://support.mozilla.org/products/firefox" ADD_DATE="1702339200" LAST_MODIFIED="1702339200" ICON_URI="https://support.mozilla.org/favicon.ico" ICON="data:image/png;base64,iVBORw0KGgo=">Get Help</A>
    </DL><p>
    <HR>    <DT><A HREF="https://taste.com.au/ragu?utm_source=x&amp;id=2" ADD_DATE="1702339201" LAST_MODIFIED="1702339201" SHORTCUTURL="ragu" TAGS="dinner,slow cooker">Slow cooker beef ragu &amp; pasta</A>
<DD>Mum&#39;s favourite.
Double it.
    <DT><H3 ADD_DATE="1702339200" LAST_MODIFIED="1702339300" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks Toolbar</H3>
    <DL><p>
        <DT><A HREF="https://www.bom.gov.au/products/IDR733.loop.shtml" ADD_DATE="1702339202">BOM radar</A>
        <DT><H3>Empty</H3>
        <DL><p>
        </DL><p>
    </DL><p>
    <DT><H3 ADD_DATE="1702339200" LAST_MODIFIED="1702339300" UNFILED_BOOKMARKS_FOLDER="true">Other Bookmarks</H3>
    <DL><p>
        <DT><A HREF="place:sort=8&amp;maxResults=10">Recent Tags</A>
    </DL><p>
</DL>
"#;

    const CHROME: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<!-- This is an automatically generated file.
     It will be read and overwritten.
     DO NOT EDIT! -->
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 ADD_DATE="1702339200" LAST_MODIFIED="1702339300" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
    <DL><p>
        <DT><A HREF="https://www.bunnings.com.au/" ADD_DATE="1702339200" ICON="data:image/png;base64,AAAA">Bunnings</A>
        <DT><H3 ADD_DATE="1702339200" LAST_MODIFIED="0">House</H3>
        <DL><p>
            <DT><A HREF="https://cityservices.canberra.example/bins" ADD_DATE="1702339200">Bin collection days</A>
        </DL><p>
    </DL><p>
    <DT><A HREF="https://jellyfin.local:8096/" ADD_DATE="1702339200">Jellyfin</A>
</DL><p>
"#;

    /// Safari: no `<p>`, ids on folders, its Reading List.
    const SAFARI: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
	<HTML>
	<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
	<Title>Bookmarks</Title>
	<H1>Bookmarks</H1>
	<DT><H3 FOLDED>Favourites</H3>
	<DL>
		<DT><A HREF="https://www.apple.com/au/">Apple</A>
	</DL>
	<DT><H3 id="com.apple.ReadingList">Reading List</H3>
	<DL>
		<DT><A HREF="https://kidsafe.com.au/car-seats">Child car seat fitting guide</A>
	</DL>
</HTML>"#;

    /// Edge, Brave and Vivaldi write Chrome's file; Edge names its bar "Favorites bar".
    const EDGE: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 ADD_DATE="1702339200" LAST_MODIFIED="1702339200" PERSONAL_TOOLBAR_FOLDER="true">Favorites bar</H3>
    <DL><p>
        <DT><A HREF="https://www.microsoft.com/" ADD_DATE="1702339200">Microsoft</A>
    </DL><p>
</DL><p>"#;

    const VIVALDI: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<TITLE>Bookmarks</TITLE><H1>Bookmarks</H1><DL><p><DT><H3 ADD_DATE="1702339200" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks</H3><DL><p><DT><H3>Speed Dial</H3><DL><p><DT><A HREF="https://vivaldi.com/" ADD_DATE="1702339200000000">Vivaldi</A></DL><p></DL><p></DL><p>"#;

    const POCKET: &str = r#"<!DOCTYPE html>
<html><head><title>Pocket Export</title></head><body>
<h1>Unread</h1>
<ul>
<li><a href="https://rust-lang.github.io/async-book/" time_added="1702339200" tags="rust,reading">Asynchronous Programming in Rust</a></li>
</ul>
<h1>Read Archive</h1>
<ul>
<li><a href="https://example.com/old" time_added="1600000000" tags="">An old one</a></li>
</ul>
</body></html>"#;

    const LINKDING: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
<DT><A HREF="https://www.home-assistant.io/integrations/zha/" ADD_DATE="1702339200" LAST_MODIFIED="1702339200" PRIVATE="1" TOREAD="1" TAGS="zigbee,home-assistant">Zigbee Home Automation</A>
<DD>Use the SkyConnect stick.
<DT><A HREF="https://danluu.com/" ADD_DATE="1702339200" PRIVATE="0" TOREAD="0" TAGS="">Dan Luu</A>
</DL><p>"#;

    #[test]
    fn firefox() {
        let r = read(FIREFOX);
        assert_eq!(r.root.title, "Bookmarks Menu");
        let top = &r.root.children;
        assert!(matches!(top.first(), Some(Item::Folder(f)) if f.title == "Mozilla Firefox"));
        assert!(matches!(top.get(1), Some(Item::Separator)));
        let Some(Item::Link(ragu)) = top.get(2) else {
            panic!("{top:?}")
        };
        assert_eq!(ragu.url, "https://taste.com.au/ragu?utm_source=x&id=2");
        assert_eq!(ragu.title, "Slow cooker beef ragu & pasta");
        assert_eq!(ragu.tags, vec!["dinner", "slow cooker"]);
        assert_eq!(ragu.shortcut.as_deref(), Some("ragu"));
        assert_eq!(ragu.note.as_deref(), Some("Mum's favourite.\nDouble it."));
        assert_eq!(ragu.added, Some(1_702_339_201_000));
        let Some(Item::Folder(bar)) = top.get(3) else {
            panic!()
        };
        assert!(bar.toolbar);
        assert_eq!(bar.children.len(), 2);
        assert!(
            matches!(bar.children.get(1), Some(Item::Folder(f)) if f.title == "Empty" && f.children.is_empty())
        );
        let (links, folders) = r.root.counts();
        assert_eq!((links, folders), (4, 4));
        let Some(Item::Folder(help)) = top.first() else {
            panic!()
        };
        let Some(Item::Link(get_help)) = help.children.first() else {
            panic!()
        };
        assert_eq!(
            get_help.icon.as_deref(),
            Some("data:image/png;base64,iVBORw0KGgo=")
        );
    }

    #[test]
    fn chrome_edge_brave_vivaldi() {
        let r = read(CHROME);
        let links = r.root.links();
        assert_eq!(links.len(), 3);
        assert_eq!(links[1].0, vec!["Bookmarks bar", "House"]);
        assert_eq!(links[2].0, Vec::<String>::new());
        let e = read(EDGE);
        assert_eq!(e.root.links()[0].0, vec!["Favorites bar"]);
        let v = read(VIVALDI);
        let vl = v.root.links();
        assert_eq!(vl[0].0, vec!["Bookmarks", "Speed Dial"]);
        assert_eq!(vl[0].1.added, Some(1_702_339_200_000));
    }

    #[test]
    fn safari() {
        let r = read(SAFARI);
        let links = r.root.links();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].0, vec!["Favourites"]);
        assert_eq!(links[1].0, vec!["Reading List"]);
    }

    #[test]
    fn pocket_and_linkding() {
        let p = read(POCKET);
        let links = p.root.links();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].1.tags, vec!["rust", "reading"]);
        assert_eq!(links[0].1.added, Some(1_702_339_200_000));
        let l = read(LINKDING);
        let ll = l.root.links();
        assert!(ll[0].1.to_read);
        assert!(!ll[1].1.to_read);
        assert_eq!(ll[0].1.note.as_deref(), Some("Use the SkyConnect stick."));
        assert!(ll[1].1.tags.is_empty());
    }

    #[test]
    fn both_ways() {
        let r = read(FIREFOX);
        let again = read(&write(&r.root));
        // place: addresses are never written
        assert_eq!(again.root.counts(), (3, 4));
        let a = again.root.links();
        let b = r.root.links();
        let b: Vec<_> = b.into_iter().filter(|(_, l)| exportable(&l.url)).collect();
        for ((pa, la), (pb, lb)) in a.iter().zip(b.iter()) {
            assert_eq!(pa, pb);
            assert_eq!(la, lb);
        }
    }

    #[test]
    fn written_safely() {
        let mut root = Folder {
            title: "Mine".into(),
            ..Default::default()
        };
        root.children.push(Item::Link(Link {
            url: r#"https://e.com/?a="><script>"#.into(),
            title: "<b>bold</b>".into(),
            tags: vec!["a\"b".into(), "c,d".into()],
            note: Some("one\ntwo".into()),
            ..Default::default()
        }));
        root.children.push(Item::Link(Link {
            url: "javascript:alert(1)".into(),
            title: "bad".into(),
            ..Default::default()
        }));
        let out = write(&root);
        assert!(!out.contains("<script>"));
        assert!(!out.contains("javascript:"));
        assert!(out.contains("TAGS=\"a&quot;b,c d\""));
        let back = read(&out);
        let l = back.root.links();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].1.title, "<b>bold</b>");
        assert_eq!(l[0].1.note.as_deref(), Some("one\ntwo"));
    }

    #[test]
    fn never_crashes() {
        for s in [
            "",
            "<",
            "<<<<",
            "<DL>",
            "</DL></DL></DL>",
            "<DT><A HREF=",
            "<DT><A HREF=\"x",
            "<DT><H3>Unclosed",
            "<A HREF='https://e.com'>t",
            "<DD>note before any link",
            "\u{0}<\u{feff}>",
            "<DL><DL><DL><DL>",
        ] {
            let _ = read(s);
        }
        let deep: String = (0..50)
            .map(|i| format!("<DT><H3>F{i}</H3><DL>"))
            .collect::<String>()
            + "<DT><A HREF=\"https://deep.example/\">Deep</A>";
        let r = read(&deep);
        let links = r.root.links();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].0.len(), MAX_DEPTH);
    }
}
