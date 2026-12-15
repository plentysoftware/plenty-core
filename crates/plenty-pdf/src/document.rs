//! A written document on A4 pages (Plenty Notes' Export as PDF and Print, branch `notes-core`; Recipes and Plants
//! later): a big title, then headings, paragraphs, list items with bullets, numbers or boxes, quotes, code, dividing
//! lines, table rows and photos in place, wrapped to the page, with "1 of 3" at the foot of each page. The app turns
//! its Markdown into [`Block`]s (Plenty UI's `markdown::blocks`, the marks taken out) and its photos into JPEGs.
//!
//! ```
//! use plenty_pdf::document::{write, Block, Doc};
//! let doc = Doc { title: "Shopping".into(), blocks: vec![Block::Item { depth: 0, marker: "[ ]".into(), text: "milk".into(), done: false }] };
//! let pdf = write(&doc).unwrap();
//! assert!(pdf.starts_with(b"%PDF-"));
//! assert_eq!(plenty_pdf::page_count(&pdf), Some(1));
//! ```

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};

use crate::{encode, text_width, Problem, A4, MAX_PAGES};

/// One block of a document. Text is plain words (no Markdown marks).
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// A heading, level 1 to 6.
    Heading {
        /// Its level.
        level: u8,
        /// Its words.
        text: String,
    },
    /// A paragraph.
    Paragraph {
        /// Its words.
        text: String,
    },
    /// A list item: its marker ("•", "3.", "[ ]", "[x]": Helvetica has no box letters), and whether it's ticked (its words then grey).
    Item {
        /// How deep (0 outermost).
        depth: u8,
        /// Its bullet, number or box.
        marker: String,
        /// Its words.
        text: String,
        /// Ticked.
        done: bool,
    },
    /// A quote.
    Quote {
        /// Its words.
        text: String,
    },
    /// Code, as typed (a line each).
    Code {
        /// The code.
        text: String,
    },
    /// A dividing line.
    Rule,
    /// A table row.
    Row {
        /// The heading row (bold).
        head: bool,
        /// Its cells.
        cells: Vec<String>,
    },
    /// A photo: a JPEG and its size in pixels.
    Picture {
        /// The JPEG's bytes.
        jpeg: Vec<u8>,
        /// Wide, in pixels.
        width: u32,
        /// High, in pixels.
        height: u32,
    },
}

/// A document: its title and blocks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doc {
    /// The title, big, on the first page.
    pub title: String,
    /// What's in it.
    pub blocks: Vec<Block>,
}

const M: f32 = 48.0;
const FOOT: f32 = 30.0;

/// Words broken into lines that fit `width` points (a word too long for a line is cut where it must be).
pub fn wrap(text: &str, size: f32, bold: bool, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&candidate, size, bold) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            // a word longer than the line: cut it into pieces that fit
            let mut piece = String::new();
            for c in word.chars() {
                let next = format!("{piece}{c}");
                if !piece.is_empty() && text_width(&next, size, bold) > width {
                    out.push(std::mem::take(&mut piece));
                    piece.push(c);
                } else {
                    piece = next;
                }
            }
            line = piece;
        }
        out.push(line);
    }
    out
}

struct Writer {
    pages: Vec<(Content, Vec<(Name<'static>, usize)>)>,
    c: Content,
    images: Vec<(Name<'static>, usize)>,
    y: f32,
}

const IMAGE_NAMES: [&[u8]; 16] = [
    b"I0", b"I1", b"I2", b"I3", b"I4", b"I5", b"I6", b"I7", b"I8", b"I9", b"Ia", b"Ib", b"Ic",
    b"Id", b"Ie", b"If",
];

impl Writer {
    fn room(&mut self, needed: f32) {
        if self.y + needed > A4.1 - M - FOOT {
            self.new_page();
        }
    }

    fn new_page(&mut self) {
        let c = std::mem::replace(&mut self.c, Content::new());
        let images = std::mem::take(&mut self.images);
        self.pages.push((c, images));
        self.y = M;
    }

    fn line(&mut self, font: &'static [u8], size: f32, x: f32, s: &str, grey: f32) {
        self.room(size * 1.35);
        self.y += size;
        self.c.set_fill_gray(grey);
        self.c.begin_text();
        self.c.set_font(Name(font), size);
        self.c.next_line(x, A4.1 - self.y);
        self.c.show(Str(&encode(s)));
        self.c.end_text();
        self.y += size * 0.35;
    }

    fn lines(&mut self, font: &'static [u8], size: f32, x: f32, text: &str, grey: f32) {
        let bold = font == b"F2";
        for l in wrap(text, size, bold, A4.0 - M - x) {
            self.line(font, size, x, &l, grey);
        }
    }
}

/// The document as a PDF.
pub fn write(doc: &Doc) -> Result<Vec<u8>, Problem> {
    let mut w = Writer {
        pages: Vec::new(),
        c: Content::new(),
        images: Vec::new(),
        y: M,
    };
    let mut jpegs: Vec<(Vec<u8>, u32, u32)> = Vec::new();
    w.lines(b"F2", 20.0, M, &doc.title, 0.0);
    w.y += 10.0;
    for b in &doc.blocks {
        if w.pages.len() >= MAX_PAGES {
            return Err(Problem::TooMany);
        }
        match b {
            Block::Heading { level, text } => {
                let size = match level {
                    1 => 17.0,
                    2 => 15.0,
                    _ => 13.0,
                };
                w.y += 6.0;
                w.room(size * 3.0);
                w.lines(b"F2", size, M, text, 0.0);
                w.y += 2.0;
            }
            Block::Paragraph { text } => {
                w.lines(b"F1", 11.0, M, text, 0.0);
                w.y += 6.0;
            }
            Block::Item {
                depth,
                marker,
                text,
                done,
            } => {
                let x = M + 16.0 * f32::from(*depth);
                let lines = wrap(text, 11.0, false, A4.0 - M - x - 18.0);
                for (i, l) in lines.iter().enumerate() {
                    if i == 0 {
                        w.room(15.0);
                        let y = w.y;
                        w.line(b"F1", 11.0, x, marker, if *done { 0.5 } else { 0.0 });
                        w.y = y;
                    }
                    w.line(b"F1", 11.0, x + 18.0, l, if *done { 0.5 } else { 0.0 });
                }
                w.y += 2.0;
            }
            Block::Quote { text } => {
                let top = w.y;
                w.lines(b"F1", 11.0, M + 14.0, text, 0.35);
                w.c.set_stroke_gray(0.6);
                w.c.set_line_width(2.0);
                w.c.move_to(M + 4.0, A4.1 - top - 2.0);
                w.c.line_to(M + 4.0, A4.1 - w.y + 2.0);
                w.c.stroke();
                w.y += 6.0;
            }
            Block::Code { text } => {
                for l in text.split('\n') {
                    w.lines(b"F3", 9.5, M + 8.0, l, 0.15);
                }
                w.y += 6.0;
            }
            Block::Rule => {
                w.room(14.0);
                w.y += 7.0;
                w.c.set_stroke_gray(0.7);
                w.c.set_line_width(0.6);
                w.c.move_to(M, A4.1 - w.y);
                w.c.line_to(A4.0 - M, A4.1 - w.y);
                w.c.stroke();
                w.y += 7.0;
            }
            Block::Row { head, cells } => {
                let n = cells.len().max(1) as f32;
                let col = (A4.0 - 2.0 * M) / n;
                w.room(16.0);
                let y = w.y;
                for (i, cell) in cells.iter().enumerate() {
                    w.y = y;
                    let x = M + col * i as f32;
                    let s = crate::fit(cell, 10.0, *head, col - 6.0);
                    w.line(if *head { b"F2" } else { b"F1" }, 10.0, x, &s, 0.0);
                }
                w.c.set_stroke_gray(0.8);
                w.c.set_line_width(0.4);
                w.c.move_to(M, A4.1 - w.y - 1.0);
                w.c.line_to(A4.0 - M, A4.1 - w.y - 1.0);
                w.c.stroke();
                w.y += 4.0;
            }
            Block::Picture {
                jpeg,
                width,
                height,
            } => {
                if *width == 0 || *height == 0 {
                    continue;
                }
                let max_w = A4.0 - 2.0 * M;
                let max_h = 380.0_f32;
                let scale = (max_w / *width as f32).min(max_h / *height as f32).min(1.0);
                let (pw, ph) = (*width as f32 * scale, *height as f32 * scale);
                w.room(ph + 8.0);
                if w.images.len() >= IMAGE_NAMES.len() {
                    w.new_page();
                }
                let name = Name(IMAGE_NAMES.get(w.images.len()).copied().unwrap_or(b"I0"));
                w.images.push((name, jpegs.len()));
                jpegs.push((jpeg.clone(), *width, *height));
                w.y += ph;
                w.c.save_state();
                w.c.transform([pw, 0.0, 0.0, ph, M, A4.1 - w.y]);
                w.c.x_object(name);
                w.c.restore_state();
                w.y += 8.0;
            }
        }
    }
    w.new_page();
    if w.pages.len() > MAX_PAGES {
        return Err(Problem::TooMany);
    }

    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let fonts = [
        (Ref::new(3), &b"F1"[..], &b"Helvetica"[..]),
        (Ref::new(4), &b"F2"[..], &b"Helvetica-Bold"[..]),
        (Ref::new(5), &b"F3"[..], &b"Courier"[..]),
    ];
    for (r, _, base) in fonts {
        pdf.type1_font(r)
            .base_font(Name(base))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    let mut next = 6;
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let image_refs: Vec<Ref> = jpegs.iter().map(|_| alloc()).collect();
    for ((jpeg, iw, ih), r) in jpegs.iter().zip(&image_refs) {
        let mut x = pdf.image_xobject(*r, jpeg);
        x.filter(Filter::DctDecode);
        x.width(i32::try_from(*iw).unwrap_or(i32::MAX));
        x.height(i32::try_from(*ih).unwrap_or(i32::MAX));
        x.color_space().device_rgb();
        x.bits_per_component(8);
        x.finish();
    }
    let total = w.pages.len();
    let mut kids = Vec::new();
    for (i, (mut c, images)) in w.pages.into_iter().enumerate() {
        // the page's number at its foot
        let foot = format!("{} of {total}", i + 1);
        c.set_fill_gray(0.45);
        c.begin_text();
        c.set_font(Name(b"F1"), 8.0);
        c.next_line(A4.0 - M - text_width(&foot, 8.0, false), M / 2.0);
        c.show(Str(&encode(&foot)));
        c.end_text();
        let page = alloc();
        let stream = alloc();
        kids.push(page);
        pdf.stream(stream, &c.finish());
        let mut pg = pdf.page(page);
        pg.media_box(Rect::new(0.0, 0.0, A4.0, A4.1));
        pg.parent(tree);
        pg.contents(stream);
        let mut res = pg.resources();
        let mut f = res.fonts();
        for (r, name, _) in fonts {
            f.pair(Name(name), r);
        }
        f.finish();
        if !images.is_empty() {
            let mut xo = res.x_objects();
            for (name, idx) in images {
                if let Some(r) = image_refs.get(idx) {
                    xo.pair(name, *r);
                }
            }
            xo.finish();
        }
        res.finish();
        pg.finish();
    }
    pdf.pages(tree)
        .count(i32::try_from(kids.len()).unwrap_or(0))
        .kids(kids);
    pdf.catalog(catalog).pages(tree);
    Ok(pdf.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_notes_flow_onto_more_pages() {
        let mut blocks = vec![
            Block::Heading {
                level: 1,
                text: "Plan".into(),
            },
            Block::Quote {
                text: "a quote".into(),
            },
            Block::Code {
                text: "let x = 1;\nlet y = 2;".into(),
            },
            Block::Rule,
            Block::Row {
                head: true,
                cells: vec!["a".into(), "b".into()],
            },
            Block::Row {
                head: false,
                cells: vec!["1".into(), "2".into()],
            },
            Block::Item {
                depth: 1,
                marker: "[x]".into(),
                text: "done".into(),
                done: true,
            },
            Block::Picture {
                jpeg: vec![0xFF, 0xD8, 0xFF, 0xD9],
                width: 4000,
                height: 3000,
            },
            Block::Picture {
                jpeg: vec![],
                width: 0,
                height: 0,
            },
        ];
        for i in 0..120 {
            blocks.push(Block::Paragraph { text: format!("Paragraph {i} with enough words to wrap across the page more than once, to see the lines break where they should.") });
        }
        let pdf = write(&Doc {
            title: "A long note".into(),
            blocks,
        })
        .unwrap();
        let n = crate::page_count(&pdf).unwrap();
        assert!(n >= 4, "{n}");
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains(&format!("1 of {n}")));
        assert!(text.contains("/Courier"));
    }

    #[test]
    fn wrapping() {
        let l = wrap("one two three", 11.0, false, 40.0);
        assert!(l.len() >= 2);
        assert!(l
            .iter()
            .all(|x| text_width(x, 11.0, false) <= 40.0 || !x.contains(' ')));
        let long = wrap(&"x".repeat(200), 11.0, false, 100.0);
        assert!(long.len() > 3);
        assert_eq!(wrap("a\nb", 11.0, false, 400.0), ["a", "b"]);
    }
}
