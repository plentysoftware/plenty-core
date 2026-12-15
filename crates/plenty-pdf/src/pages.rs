//! Page work on a PDF someone already has (Plenty Core branch `files-core`, for Plenty Files; the `pages` feature):
//! pages picked, put in a new order and turned ([`arrange`]), cut down to a run of pages ([`extract`]), other PDFs
//! put after it ([`merge`]), each page's words ([`page_texts`]) and finding words in it ([`find`]), as Plenty Files
//! 0.20.4 did with PDFBox. Read and written with `lopdf` (MIT, pure Rust), on the bytes, never on a file, so the
//! app chooses where things are kept.
//!
//! A PDF locked with a password it needs to open isn't changed ([`PageProblem::Locked`]); one with only an owner's
//! password (no password to open) comes out unlocked, as PDFBox wrote it.
//!
//! ```
//! use plenty_pdf::pages::{arrange, count, Pick};
//! # use plenty_pdf::{images, Page};
//! # let page = || Page { jpeg: vec![0xFF, 0xD8, 0xFF, 0xD9], width: 10, height: 20, grey: false };
//! let pdf = images(&[page(), page(), page()]).unwrap();
//! // the third page first, turned a quarter to the right, then the first; the second is left out
//! let out = arrange(&pdf, &[Pick { from: 2, turn: 90 }, Pick { from: 0, turn: 0 }]).unwrap();
//! assert_eq!(count(&out).unwrap(), 2);
//! ```

use std::collections::BTreeMap;

use lopdf::{Dictionary, Document, Object, ObjectId};

/// What went wrong, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageProblem {
    /// It isn't a PDF this can read.
    Unreadable,
    /// It needs a password to open.
    Locked,
    /// No pages would be left.
    NoPages,
    /// The new PDF couldn't be written.
    Unwritable,
}

impl PageProblem {
    /// The words.
    pub fn words(self) -> &'static str {
        match self {
            PageProblem::Unreadable => "This PDF couldn't be read.",
            PageProblem::Locked => "This PDF is locked with a password. Unlock it first.",
            PageProblem::NoPages => "A PDF needs at least one page.",
            PageProblem::Unwritable => "The PDF couldn't be written.",
        }
    }
}

/// One page in the new order: which page it was (from 0) and how far to turn it, in degrees (90 to the right,
/// -90 to the left).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    /// The page it was, from 0.
    pub from: usize,
    /// Degrees to turn it by (a multiple of 90).
    pub turn: i64,
}

/// A place words were found: the page (from 0) and a little of the text around them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The page, from 0.
    pub page: usize,
    /// The words around it ("…" where it was cut).
    pub snippet: String,
}

/// The most places [`find`] gives.
pub const MOST_HITS: usize = 200;

/// Attributes a page takes from the page tree above it when it hasn't its own (PDF 1.7, 7.7.3.4).
const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

fn open(pdf: &[u8]) -> Result<Document, PageProblem> {
    let mut doc = Document::load_mem(pdf).map_err(|_| PageProblem::Unreadable)?;
    if doc.encryption_state.is_some() {
        // opened without a password (only an owner's password was set): written out unlocked
        doc.encryption_state = None;
        doc.trailer.remove(b"Encrypt");
    } else if doc.is_encrypted() {
        return Err(PageProblem::Locked);
    }
    Ok(doc)
}

fn save(mut doc: Document) -> Result<Vec<u8>, PageProblem> {
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|_| PageProblem::Unwritable)?;
    Ok(out)
}

/// How many pages a PDF has.
pub fn count(pdf: &[u8]) -> Result<usize, PageProblem> {
    Ok(open(pdf)?.get_pages().len())
}

/// The value a page has for an inherited attribute: its own, or the nearest page tree node's above it.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut at = Some(page);
    let mut steps = 0;
    while let Some(id) = at {
        let d = doc.get_dictionary(id).ok()?;
        if let Ok(v) = d.get(key) {
            return Some(v.clone());
        }
        at = d.get(b"Parent").and_then(Object::as_reference).ok();
        steps += 1;
        if steps > 64 {
            break;
        }
    }
    None
}

fn rotation(doc: &Document, page: ObjectId) -> i64 {
    match inherited(doc, page, b"Rotate") {
        Some(Object::Integer(n)) => n,
        Some(Object::Real(r)) => r as i64,
        _ => 0,
    }
}

fn root_pages(doc: &Document) -> Result<ObjectId, PageProblem> {
    doc.catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|_| PageProblem::Unreadable)
}

/// A page, what it inherits, and how far it's turned once arranged.
type Carried = (ObjectId, Vec<(&'static [u8], Object)>, i64);

/// Every page as a direct child of the top of the page tree, in `order`, each carrying what it inherited.
fn relink(doc: &mut Document, order: &[(ObjectId, i64)]) -> Result<(), PageProblem> {
    let root = root_pages(doc)?;
    // what each page inherits, worked out before the tree changes
    let mut carried: Vec<Carried> = Vec::new();
    for (id, turn) in order {
        let mut keep = Vec::new();
        for key in INHERITED {
            if let Some(v) = inherited(doc, *id, key) {
                keep.push((key, v));
            }
        }
        let turned = (rotation(doc, *id) + turn).rem_euclid(360);
        carried.push((*id, keep, turned));
    }
    let mut kids = Vec::new();
    for (id, keep, turned) in carried {
        let page = doc
            .get_dictionary_mut(id)
            .map_err(|_| PageProblem::Unreadable)?;
        for (key, v) in keep {
            if !page.has(key) {
                page.set(key.to_vec(), v);
            }
        }
        if turned == 0 {
            page.remove(b"Rotate");
        } else {
            page.set("Rotate", turned);
        }
        page.set("Parent", root);
        kids.push(Object::Reference(id));
    }
    let n = kids.len() as i64;
    let top: &mut Dictionary = doc
        .get_dictionary_mut(root)
        .map_err(|_| PageProblem::Unreadable)?;
    top.set("Kids", kids);
    top.set("Count", n);
    for key in INHERITED {
        top.remove(key);
    }
    Ok(())
}

/// The PDF with its pages picked, ordered and turned as `picks` says (each page at most once; a page that isn't
/// there is left out).
pub fn arrange(pdf: &[u8], picks: &[Pick]) -> Result<Vec<u8>, PageProblem> {
    let mut doc = open(pdf)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut seen = std::collections::BTreeSet::new();
    let order: Vec<(ObjectId, i64)> = picks
        .iter()
        .filter(|p| seen.insert(p.from))
        .filter_map(|p| pages.get(p.from).map(|id| (*id, p.turn)))
        .collect();
    if order.is_empty() {
        return Err(PageProblem::NoPages);
    }
    relink(&mut doc, &order)?;
    save(doc)
}

/// Pages `first` to `last` (from 0, both kept) as a PDF of their own.
pub fn extract(pdf: &[u8], first: usize, last: usize) -> Result<Vec<u8>, PageProblem> {
    let picks: Vec<Pick> = (first..=last).map(|from| Pick { from, turn: 0 }).collect();
    arrange(pdf, &picks)
}

/// The PDF with `others` after it, in order.
pub fn merge(pdf: &[u8], others: &[&[u8]]) -> Result<Vec<u8>, PageProblem> {
    let mut doc = open(pdf)?;
    let mut order: Vec<(ObjectId, i64)> = doc.get_pages().into_values().map(|id| (id, 0)).collect();
    for other in others {
        let mut o = open(other)?;
        // each page carries what it inherits, so the other PDF's page tree can be left behind
        let theirs: Vec<(ObjectId, i64)> = o.get_pages().into_values().map(|id| (id, 0)).collect();
        if theirs.is_empty() {
            continue;
        }
        relink(&mut o, &theirs)?;
        o.renumber_objects_with(doc.max_id + 1);
        let their_root = root_pages(&o)?;
        let their_catalog = o
            .trailer
            .get(b"Root")
            .and_then(Object::as_reference)
            .map_err(|_| PageProblem::Unreadable)?;
        let pages: Vec<ObjectId> = o.get_pages().into_values().collect();
        let objects: BTreeMap<ObjectId, Object> = std::mem::take(&mut o.objects);
        for (id, obj) in objects {
            if id == their_root || id == their_catalog {
                continue;
            }
            doc.objects.insert(id, obj);
        }
        doc.max_id = doc.max_id.max(o.max_id);
        order.extend(pages.into_iter().map(|id| (id, 0)));
    }
    relink(&mut doc, &order)?;
    save(doc)
}

/// Each page's words (an empty line for a page whose words can't be read, such as a scan).
pub fn page_texts(pdf: &[u8]) -> Result<Vec<String>, PageProblem> {
    let doc = open(pdf)?;
    let n = doc.get_pages().len() as u32;
    Ok((1..=n)
        .map(|p| doc.extract_text(&[p]).unwrap_or_default())
        .collect())
}

/// Bits of `text` around each place `query` is found (any case; whitespace tidied), at most `max`, each with
/// `around` letters either side, as Plenty Files 0.20.4 showed them.
pub fn snippets(text: &str, query: &str, around: usize, max: usize) -> Vec<String> {
    let flat: Vec<char> = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect();
    let q: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    let lower: Vec<char> = flat
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut out = Vec::new();
    if q.is_empty() {
        return out;
    }
    let mut from = 0;
    while out.len() < max && from + q.len() <= lower.len() {
        let Some(at) =
            (from..=lower.len() - q.len()).find(|i| lower.get(*i..*i + q.len()) == Some(&q[..]))
        else {
            break;
        };
        let a = at.saturating_sub(around);
        let b = (at + q.len() + around).min(flat.len());
        let mid: String = flat.get(a..b).unwrap_or(&[]).iter().collect();
        let mut s = String::new();
        if a > 0 {
            s.push('…');
        }
        s.push_str(mid.trim());
        if b < flat.len() {
            s.push('…');
        }
        out.push(s);
        from = at + q.len();
    }
    out
}

/// Where `query` appears (any case), page by page, at most [`MOST_HITS`].
pub fn find(pdf: &[u8], query: &str) -> Result<Vec<Hit>, PageProblem> {
    let mut hits = Vec::new();
    for (page, text) in page_texts(pdf)?.into_iter().enumerate() {
        for snippet in snippets(&text, query, 40, 20) {
            hits.push(Hit { page, snippet });
        }
        if hits.len() >= MOST_HITS {
            hits.truncate(MOST_HITS);
            break;
        }
    }
    Ok(hits)
}

/// "1-3, 5, 8-10" as runs of pages from 0, for a PDF of `pages` pages; anything outside it is left out (0.20.4's
/// Split by pages).
pub fn ranges(text: &str, pages: usize) -> Vec<(usize, usize)> {
    text.split([',', ';', ' '])
        .filter_map(|part| {
            let p = part.trim();
            if p.is_empty() {
                return None;
            }
            let mut bits = p.split(['-', '–']);
            let a: usize = bits.next()?.trim().parse().ok()?;
            let b: usize = match bits.next() {
                Some(t) => t.trim().parse().unwrap_or(pages),
                None => a,
            };
            let lo = a.min(b).max(1);
            let hi = a.max(b).min(pages);
            (lo <= hi).then(|| (lo - 1, hi - 1))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

    fn words_pdf(lines: &[&str]) -> Vec<u8> {
        // one page per line, in Helvetica, so each page's words are known
        let mut pdf = Pdf::new();
        let (catalog, tree, font) = (Ref::new(1), Ref::new(2), Ref::new(3));
        let mut next = 4;
        let mut kids = Vec::new();
        let mut parts = Vec::new();
        for l in lines {
            let (page, content) = (Ref::new(next), Ref::new(next + 1));
            next += 2;
            kids.push(page);
            parts.push((page, content, l.to_string()));
        }
        pdf.catalog(catalog).pages(tree);
        pdf.pages(tree)
            .kids(kids.iter().copied())
            .count(kids.len() as i32);
        pdf.type1_font(font).base_font(Name(b"Helvetica"));
        for (page, content, text) in parts {
            let mut p = pdf.page(page);
            p.media_box(Rect::new(0.0, 0.0, 595.0, 842.0));
            p.parent(tree);
            p.contents(content);
            p.resources().fonts().pair(Name(b"F1"), font);
            p.finish();
            let mut c = Content::new();
            c.begin_text();
            c.set_font(Name(b"F1"), 14.0);
            c.next_line(72.0, 720.0);
            c.show(Str(text.as_bytes()));
            c.end_text();
            pdf.stream(content, &c.finish());
        }
        pdf.finish()
    }

    fn rotations(pdf: &[u8]) -> Vec<i64> {
        let doc = Document::load_mem(pdf).unwrap();
        doc.get_pages()
            .into_values()
            .map(|id| rotation(&doc, id))
            .collect()
    }

    #[test]
    fn arranges_turns_and_extracts() {
        let pdf = words_pdf(&["Apples", "Bananas", "Cherries"]);
        assert_eq!(count(&pdf).unwrap(), 3);
        let out = arrange(
            &pdf,
            &[
                Pick { from: 2, turn: 90 },
                Pick { from: 0, turn: -90 },
                Pick { from: 2, turn: 0 },
                Pick { from: 9, turn: 0 },
            ],
        )
        .unwrap();
        assert_eq!(count(&out).unwrap(), 2);
        assert_eq!(rotations(&out), vec![90, 270]);
        let texts = page_texts(&out).unwrap();
        assert!(texts[0].contains("Cherries"), "{texts:?}");
        assert!(texts[1].contains("Apples"), "{texts:?}");
        // turning back to straight drops the turn
        let back = arrange(&out, &[Pick { from: 0, turn: -90 }]).unwrap();
        assert_eq!(rotations(&back), vec![0]);
        assert_eq!(arrange(&pdf, &[]), Err(PageProblem::NoPages));
        let one = extract(&pdf, 1, 1).unwrap();
        assert!(page_texts(&one).unwrap()[0].contains("Bananas"));
        assert_eq!(count(&extract(&pdf, 0, 1).unwrap()).unwrap(), 2);
    }

    #[test]
    fn merges_in_order() {
        let a = words_pdf(&["Apples", "Bananas"]);
        let b = words_pdf(&["Cherries"]);
        let c = words_pdf(&["Dates", "Elderberries"]);
        let out = merge(&a, &[&b, &c]).unwrap();
        let texts = page_texts(&out).unwrap();
        assert_eq!(texts.len(), 5);
        for (t, want) in
            texts
                .iter()
                .zip(["Apples", "Bananas", "Cherries", "Dates", "Elderberries"])
        {
            assert!(t.contains(want), "{t} for {want}");
        }
        // and it reads back again as a whole PDF
        assert_eq!(
            count(&arrange(&out, &[Pick { from: 4, turn: 0 }]).unwrap()).unwrap(),
            1
        );
    }

    #[test]
    fn finds_words_on_their_pages() {
        let pdf = words_pdf(&["Plenty of apples", "No fruit here", "APPLES again"]);
        let hits = find(&pdf, "apples").unwrap();
        assert_eq!(hits.iter().map(|h| h.page).collect::<Vec<_>>(), vec![0, 2]);
        assert!(find(&pdf, "kiwi").unwrap().is_empty());
        assert_eq!(count(b"not a pdf"), Err(PageProblem::Unreadable));
    }

    #[test]
    fn snippets_and_ranges_as_0_20_4() {
        let text = "one  two\nthree four five";
        assert_eq!(snippets(text, "THREE", 4, 20), vec!["…two three fou…"]);
        assert_eq!(
            snippets("abc abc", "abc", 40, 20),
            vec!["abc abc", "abc abc"]
        );
        assert_eq!(snippets("abc abc", "abc", 40, 1).len(), 1);
        assert!(snippets("abc", " ", 4, 20).is_empty());
        assert_eq!(ranges("1-3, 5, 8-", 9), vec![(0, 2), (4, 4), (7, 8)]);
        assert_eq!(ranges("3-1;20", 9), vec![(0, 2)]);
        assert!(ranges("x", 9).is_empty());
    }
}
