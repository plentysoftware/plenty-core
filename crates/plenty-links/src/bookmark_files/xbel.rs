//! XBEL, the XML Bookmark Exchange Language (floccus's file): `<folder>` with `<title>`, `<bookmark href added
//! modified>` with `<title>` and `<desc>` (the note), and `<separator/>`. Dates are ISO 8601.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::{escape, exportable, Folder, Item, Link, MAX_DEPTH, MAX_ITEMS, NOTE_MAX};

/// What a file held.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// Everything, under one top folder (the file's own `<title>`, if any).
    pub root: Folder,
    /// Items left out because the file had more than [`MAX_ITEMS`].
    pub left_out: usize,
    /// The file stopped making sense part way (what came before is kept).
    pub broken: bool,
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// An ISO 8601 date and time (`2024-03-01T08:30:00Z`, `2024-03-01T08:30:00.123+10:00`, `2024-03-01`) as ms
/// since 1970.
///
/// ```
/// assert_eq!(plenty_links::bookmark_files::xbel::iso_ms("1970-01-02T00:00:00Z"), Some(86_400_000));
/// ```
pub fn iso_ms(s: &str) -> Option<i64> {
    let s = s.trim();
    let num = |a: usize, b: usize| -> Option<i64> { s.get(a..b)?.parse().ok() };
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    let mut ms = days_from_civil(y, mo, d) * 86_400_000;
    if s.len() > 10 {
        let (h, mi) = (num(11, 13)?, num(14, 16)?);
        let sec = num(17, 19).unwrap_or(0);
        ms += (h * 3600 + mi * 60 + sec) * 1000;
        let mut rest = s.get(19..).unwrap_or("");
        if let Some(frac) = rest.strip_prefix('.') {
            let digits: String = frac.chars().take_while(char::is_ascii_digit).collect();
            let three: String = digits.chars().chain("000".chars()).take(3).collect();
            ms += three.parse::<i64>().unwrap_or(0);
            rest = frac.get(digits.len()..).unwrap_or("");
        }
        if let Some(sign) = rest.chars().next().filter(|c| *c == '+' || *c == '-') {
            let z = rest.get(1..).unwrap_or("").replace(':', "");
            let zh: i64 = z.get(..2).and_then(|x| x.parse().ok()).unwrap_or(0);
            let zm: i64 = z.get(2..4).and_then(|x| x.parse().ok()).unwrap_or(0);
            let off = (zh * 60 + zm) * 60_000;
            ms += if sign == '+' { -off } else { off };
        }
    }
    Some(ms)
}

/// Ms since 1970 as ISO 8601 in UTC (`2024-03-01T08:30:00Z`).
pub fn ms_iso(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000) / 1000;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes().flatten().find_map(|a| {
        if a.key.as_ref().eq_ignore_ascii_case(name.as_bytes()) {
            a.normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.into_owned())
        } else {
            None
        }
    })
}

#[derive(PartialEq)]
enum Text {
    None,
    Title,
    Desc,
}

enum Open {
    Folder(Folder),
    /// A folder deeper than allowed: its things go into the folder above.
    TooDeep,
    Link(Link),
}

/// Reads an XBEL file.
///
/// ```
/// let r = plenty_links::bookmark_files::xbel::read(
///     r#"<xbel version="1.0"><folder><title>Home</title><bookmark href="https://e.com/"><title>E</title></bookmark></folder></xbel>"#,
/// );
/// assert_eq!(r.root.links()[0].0, vec!["Home"]);
/// ```
pub fn read(text: &str) -> Read {
    let mut reader = Reader::from_str(text);
    let mut root = Folder::default();
    let mut stack: Vec<Open> = Vec::new();
    let mut what = Text::None;
    let mut buf = String::new();
    let mut count = 0usize;
    let mut left_out = 0usize;
    let mut broken = false;
    let depth = |s: &Vec<Open>| s.iter().filter(|o| matches!(o, Open::Folder(_))).count();
    fn current<'a>(root: &'a mut Folder, stack: &'a mut [Open]) -> &'a mut Folder {
        match stack.iter_mut().rev().find_map(|o| match o {
            Open::Folder(f) => Some(f),
            _ => None,
        }) {
            Some(f) => f,
            None => root,
        }
    }
    loop {
        let ev = match reader.read_event() {
            Ok(e) => e,
            Err(_) => {
                broken = true;
                break;
            }
        };
        match ev {
            Event::Eof => break,
            Event::Start(_) | Event::Empty(_) => {
                let empty = matches!(ev, Event::Empty(_));
                let (Event::Start(e) | Event::Empty(e)) = ev else {
                    continue;
                };
                let name = e.local_name();
                let name = String::from_utf8_lossy(name.as_ref()).to_ascii_lowercase();
                match name.as_str() {
                    "folder" => {
                        let f = Folder {
                            added: attr(&e, "added").and_then(|a| iso_ms(&a)),
                            modified: attr(&e, "modified").and_then(|a| iso_ms(&a)),
                            ..Default::default()
                        };
                        let open = if depth(&stack) >= MAX_DEPTH {
                            Open::TooDeep
                        } else {
                            Open::Folder(f)
                        };
                        if empty {
                            if let Open::Folder(f) = open {
                                current(&mut root, &mut stack)
                                    .children
                                    .push(Item::Folder(f));
                            }
                        } else {
                            stack.push(open);
                        }
                    }
                    "bookmark" => {
                        let l = Link {
                            url: attr(&e, "href").unwrap_or_default().trim().to_string(),
                            added: attr(&e, "added").and_then(|a| iso_ms(&a)),
                            modified: attr(&e, "modified").and_then(|a| iso_ms(&a)),
                            ..Default::default()
                        };
                        if empty {
                            stack.push(Open::Link(l));
                            close_link(&mut root, &mut stack, &mut count, &mut left_out, current);
                        } else {
                            stack.push(Open::Link(l));
                        }
                    }
                    "separator" => {
                        if count < MAX_ITEMS {
                            count += 1;
                            current(&mut root, &mut stack)
                                .children
                                .push(Item::Separator);
                        } else {
                            left_out += 1;
                        }
                    }
                    "title" if !empty => {
                        what = Text::Title;
                        buf.clear();
                    }
                    "desc" if !empty => {
                        what = Text::Desc;
                        buf.clear();
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                if what != Text::None {
                    if let Ok(s) = t.decode() {
                        buf.push_str(&s);
                    }
                }
            }
            Event::CData(t) => {
                if what != Text::None {
                    buf.push_str(&String::from_utf8_lossy(&t));
                }
            }
            Event::GeneralRef(r) => {
                if what != Text::None {
                    match r.resolve_char_ref() {
                        Ok(Some(c)) => buf.push(c),
                        _ => {
                            let n = r.decode().map(|n| n.into_owned()).unwrap_or_default();
                            buf.push_str(match n.as_str() {
                                "amp" => "&",
                                "lt" => "<",
                                "gt" => ">",
                                "quot" => "\"",
                                "apos" => "'",
                                _ => "",
                            });
                        }
                    }
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                match name.as_str() {
                    "title" | "desc" => {
                        let words = buf.split_whitespace().collect::<Vec<_>>().join(" ");
                        let note: String = buf.trim().chars().take(NOTE_MAX).collect();
                        match (what == Text::Title, stack.last_mut()) {
                            (true, Some(Open::Folder(f))) => f.title = words,
                            (true, Some(Open::Link(l))) => l.title = words,
                            (true, None) => root.title = words,
                            (false, Some(Open::Link(l))) if !note.is_empty() => l.note = Some(note),
                            _ => {}
                        }
                        what = Text::None;
                    }
                    "bookmark" => {
                        close_link(&mut root, &mut stack, &mut count, &mut left_out, current)
                    }
                    "folder" => match stack.pop() {
                        Some(Open::Folder(f)) => {
                            if count < MAX_ITEMS {
                                count += 1;
                                current(&mut root, &mut stack)
                                    .children
                                    .push(Item::Folder(f));
                            } else {
                                left_out += 1;
                            }
                        }
                        Some(Open::TooDeep) | None => {}
                        Some(other) => stack.push(other),
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }
    // a file cut short: close what's open
    while let Some(o) = stack.pop() {
        match o {
            Open::Folder(f) => current(&mut root, &mut stack)
                .children
                .push(Item::Folder(f)),
            Open::Link(l) if !l.url.is_empty() => {
                current(&mut root, &mut stack).children.push(Item::Link(l))
            }
            _ => {}
        }
    }
    Read {
        root,
        left_out,
        broken,
    }
}

type Current = for<'a> fn(&'a mut Folder, &'a mut [Open]) -> &'a mut Folder;

fn close_link(
    root: &mut Folder,
    stack: &mut Vec<Open>,
    count: &mut usize,
    left_out: &mut usize,
    current: Current,
) {
    if let Some(Open::Link(mut l)) = stack.pop() {
        if l.url.is_empty() {
            return;
        }
        if l.title.is_empty() {
            l.title = l.url.clone();
        }
        if *count < MAX_ITEMS {
            *count += 1;
            current(root, stack).children.push(Item::Link(l));
        } else {
            *left_out += 1;
        }
    } else if let Some(o) = stack.pop() {
        stack.push(o);
    }
}

fn write_items(out: &mut String, f: &Folder, depth: usize) {
    let pad = "  ".repeat(depth);
    for c in &f.children {
        match c {
            Item::Folder(sub) => {
                out.push_str(&pad);
                out.push_str("<folder");
                if let Some(a) = sub.added {
                    out.push_str(&format!(" added=\"{}\"", ms_iso(a)));
                }
                out.push_str(">\n");
                out.push_str(&format!("{pad}  <title>{}</title>\n", escape(&sub.title)));
                write_items(out, sub, depth + 1);
                out.push_str(&pad);
                out.push_str("</folder>\n");
            }
            Item::Link(l) if exportable(&l.url) => {
                out.push_str(&format!("{pad}<bookmark href=\"{}\"", escape(l.url.trim())));
                if let Some(a) = l.added {
                    out.push_str(&format!(" added=\"{}\"", ms_iso(a)));
                }
                if let Some(m) = l.modified {
                    out.push_str(&format!(" modified=\"{}\"", ms_iso(m)));
                }
                out.push_str(">\n");
                out.push_str(&format!("{pad}  <title>{}</title>\n", escape(&l.title)));
                if let Some(n) = l.note.as_deref().filter(|n| !n.is_empty()) {
                    out.push_str(&format!("{pad}  <desc>{}</desc>\n", escape(n)));
                }
                out.push_str(&pad);
                out.push_str("</bookmark>\n");
            }
            Item::Link(_) => {}
            Item::Separator => {
                out.push_str(&pad);
                out.push_str("<separator/>\n");
            }
        }
    }
}

/// Writes an XBEL file of everything in `root`.
pub fn write(root: &Folder) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xbel PUBLIC \"+//IDN python.org//DTD XML Bookmark Exchange Language 1.0//EN//XML\" \"http://pyxml.sourceforge.net/topics/dtds/xbel.dtd\">\n<xbel version=\"1.0\">\n",
    );
    if !root.title.is_empty() {
        out.push_str(&format!("  <title>{}</title>\n", escape(&root.title)));
    }
    write_items(&mut out, root, 1);
    out.push_str("</xbel>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As floccus writes it.
    const FLOCCUS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE xbel PUBLIC "+//IDN python.org//DTD XML Bookmark Exchange Language 1.0//EN//XML" "http://pyxml.sourceforge.net/topics/dtds/xbel.dtd">
<xbel version="1.0">
<!--- highestId :12: for Floccus bookmark sync browser extension -->
<folder id="1">
  <title>Bookmarks bar</title>
  <bookmark href="https://www.home-assistant.io/integrations/zha/" id="2">
    <title>Zigbee &amp; ZHA</title>
    <desc>Use the SkyConnect stick.</desc>
  </bookmark>
  <separator/>
  <folder id="3"><title>Empty</title></folder>
  <folder id="4"/>
  <bookmark href="https://danluu.com/" id="5" added="2023-12-12T00:00:00Z"><title><![CDATA[Dan <Luu>]]></title></bookmark>
</folder>
<bookmark href="javascript:void(0)" id="6"><title>bookmarklet</title></bookmark>
</xbel>"#;

    #[test]
    fn floccus() {
        let r = read(FLOCCUS);
        assert!(!r.broken);
        let Some(Item::Folder(bar)) = r.root.children.first() else {
            panic!("{:?}", r.root)
        };
        assert_eq!(bar.title, "Bookmarks bar");
        assert_eq!(bar.children.len(), 5);
        let Some(Item::Link(z)) = bar.children.first() else {
            panic!()
        };
        assert_eq!(z.title, "Zigbee & ZHA");
        assert_eq!(z.note.as_deref(), Some("Use the SkyConnect stick."));
        assert!(matches!(bar.children.get(1), Some(Item::Separator)));
        let Some(Item::Link(d)) = bar.children.get(4) else {
            panic!()
        };
        assert_eq!(d.title, "Dan <Luu>");
        assert_eq!(d.added, Some(1_702_339_200_000));
    }

    #[test]
    fn both_ways() {
        let r = read(FLOCCUS);
        let again = read(&write(&r.root));
        // the bookmarklet is never written
        assert_eq!(again.root.counts(), (2, 3));
        let a = again.root.links();
        let b = r.root.links();
        assert_eq!(a[0], b[0]);
        assert_eq!(a[1], b[1]);
        let Some(Item::Folder(bar)) = again.root.children.first() else {
            panic!()
        };
        assert!(matches!(bar.children.get(1), Some(Item::Separator)));
    }

    #[test]
    fn dates() {
        assert_eq!(iso_ms("2023-12-12T00:00:00Z"), Some(1_702_339_200_000));
        assert_eq!(iso_ms("2023-12-12T10:00:00+10:00"), Some(1_702_339_200_000));
        assert_eq!(iso_ms("2023-12-12T00:00:00.5Z"), Some(1_702_339_200_500));
        assert_eq!(iso_ms("2023-12-12"), Some(1_702_339_200_000));
        assert_eq!(iso_ms("soon"), None);
        assert_eq!(ms_iso(1_702_339_200_000), "2023-12-12T00:00:00Z");
        assert_eq!(ms_iso(0), "1970-01-01T00:00:00Z");
        for ms in [0, 951_782_400_000, 1_709_251_199_000, 4_102_444_800_000] {
            assert_eq!(iso_ms(&ms_iso(ms)), Some(ms));
        }
    }

    #[test]
    fn never_crashes() {
        for s in [
            "",
            "<",
            "<xbel>",
            "<xbel><folder><bookmark href='x'>",
            "</folder></folder>",
            "<xbel><title>&bogus;</title>",
            "<?xml?><!DOCTYPE x [<!ENTITY a 'b'>]><xbel>&a;</xbel>",
        ] {
            let _ = read(s);
        }
        let cut = read(
            "<xbel><folder><title>Cut</title><bookmark href=\"https://e.com/\"><title>E</title>",
        );
        assert_eq!(cut.root.links().len(), 1);
    }
}
