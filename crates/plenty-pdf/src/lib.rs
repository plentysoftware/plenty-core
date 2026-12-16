//! Writing PDFs (Plenty Core branch `warranty-core`, Plenty Warranty handover §6.1 and §9.4; the Standard's "one PDF
//! writer in Plenty Core"): scanned pages as one PDF (each page a JPEG, never decoded again), and a simple list on A4
//! paper (a title, a line under it, columns, rows with a small line under each). Written with `pdf-writer` (MIT or
//! Apache-2.0, pure Rust); text is in Helvetica, which every PDF reader has, so no font file is carried. Letters
//! Helvetica's Western European set lacks print as `?`.
//!
//! ```
//! use plenty_pdf::{images, Page};
//! // a 1×1 JPEG (the smallest real one)
//! let jpeg = vec![0xFF, 0xD8, 0xFF, 0xD9];
//! let pdf = images(&[Page { jpeg, width: 1, height: 1, grey: false }]).unwrap();
//! assert!(pdf.starts_with(b"%PDF-"));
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

pub mod document;
#[cfg(feature = "pages")]
pub mod pages;
pub mod sheet;

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};

/// A4, in points.
pub const A4: (f32, f32) = (595.0, 842.0);
/// The most pages one PDF may have.
pub const MAX_PAGES: usize = 500;

/// What went wrong, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// No pages.
    Empty,
    /// More pages than [`MAX_PAGES`].
    TooMany,
    /// A page has no size.
    NoSize,
}

impl Problem {
    /// The words.
    pub fn words(self) -> &'static str {
        match self {
            Problem::Empty => "There's nothing to put in the PDF.",
            Problem::TooMany => "That's too many pages for one PDF.",
            Problem::NoSize => "A page couldn't be read.",
        }
    }
}

/// One scanned page: its JPEG and size in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The JPEG's bytes.
    pub jpeg: Vec<u8>,
    /// Wide, in pixels.
    pub width: u32,
    /// High, in pixels.
    pub height: u32,
    /// A grey JPEG (one channel) rather than colour.
    pub grey: bool,
}

/// The page size for a picture: A4's width (or height, for a wide one), its own shape.
pub fn page_size(width: u32, height: u32) -> (f32, f32) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    if w <= h {
        (A4.0, A4.0 * h / w)
    } else {
        (A4.1 * w / h, A4.1).min_side(A4.0)
    }
}

trait MinSide {
    fn min_side(self, side: f32) -> (f32, f32);
}

impl MinSide for (f32, f32) {
    // a wide page is A4 high, but never narrower than A4 is wide
    fn min_side(self, side: f32) -> (f32, f32) {
        if self.0 < side {
            (side, self.1 * side / self.0)
        } else {
            self
        }
    }
}

/// Scanned pages as one PDF, a page each, each filling its page.
pub fn images(pages: &[Page]) -> Result<Vec<u8>, Problem> {
    if pages.is_empty() {
        return Err(Problem::Empty);
    }
    if pages.len() > MAX_PAGES {
        return Err(Problem::TooMany);
    }
    if pages.iter().any(|p| p.width == 0 || p.height == 0) {
        return Err(Problem::NoSize);
    }
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let mut next = 3;
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let mut kids = Vec::new();
    for p in pages {
        let page = alloc();
        let image = alloc();
        let content = alloc();
        kids.push(page);
        let (w, h) = page_size(p.width, p.height);
        let name = Name(b"Im1");
        let mut x = pdf.image_xobject(image, &p.jpeg);
        x.filter(Filter::DctDecode);
        x.width(i32::try_from(p.width).unwrap_or(i32::MAX));
        x.height(i32::try_from(p.height).unwrap_or(i32::MAX));
        if p.grey {
            x.color_space().device_gray();
        } else {
            x.color_space().device_rgb();
        }
        x.bits_per_component(8);
        x.finish();
        let mut c = Content::new();
        c.save_state();
        c.transform([w, 0.0, 0.0, h, 0.0, 0.0]);
        c.x_object(name);
        c.restore_state();
        pdf.stream(content, &c.finish());
        let mut pg = pdf.page(page);
        pg.media_box(Rect::new(0.0, 0.0, w, h));
        pg.parent(tree);
        pg.contents(content);
        pg.resources().x_objects().pair(name, image);
        pg.finish();
    }
    pdf.pages(tree)
        .count(i32::try_from(kids.len()).unwrap_or(0))
        .kids(kids);
    pdf.catalog(catalog).pages(tree);
    Ok(pdf.finish())
}

/// A list on A4 paper.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    /// The title, big and bold, on the first page.
    pub title: String,
    /// The small grey line under it.
    pub subtitle: String,
    /// Where each column starts, in points from the left edge.
    pub columns: Vec<f32>,
    /// Each column's heading.
    pub heads: Vec<String>,
    /// The rows.
    pub rows: Vec<Row>,
}

/// One row: its cells, and a small grey line under it ("" for none).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    /// The cells.
    pub cells: Vec<String>,
    /// The small line.
    pub extra: String,
}

/// Helvetica's widths (thousandths of the size) for the printable ASCII letters, from its font metrics.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// A letter's place in the Windows (WinAnsi) set Helvetica is written in; `?` when it has none.
pub fn win_ansi(c: char) -> u8 {
    let n = u32::from(c);
    match n {
        0x20..=0x7E | 0xA0..=0xFF => u8::try_from(n).unwrap_or(b'?'),
        _ => match c {
            '€' => 0x80,
            '‚' => 0x82,
            'ƒ' => 0x83,
            '„' => 0x84,
            '…' => 0x85,
            '†' => 0x86,
            '‡' => 0x87,
            'ˆ' => 0x88,
            '‰' => 0x89,
            'Š' => 0x8A,
            '‹' => 0x8B,
            'Œ' => 0x8C,
            'Ž' => 0x8E,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '˜' => 0x98,
            '™' => 0x99,
            'š' => 0x9A,
            '›' => 0x9B,
            'œ' => 0x9C,
            'ž' => 0x9E,
            'Ÿ' => 0x9F,
            '\t' | '\n' | '\r' => b' ',
            _ => b'?',
        },
    }
}

/// How wide some words are in Helvetica at `size` points (bold a little wider).
pub fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    let units: u32 = s
        .chars()
        .map(|c| {
            let b = win_ansi(c);
            if (0x20..=0x7E).contains(&b) {
                u32::from(WIDTHS.get(usize::from(b - 0x20)).copied().unwrap_or(556))
            } else {
                556
            }
        })
        .sum();
    let w = units as f32 * size / 1000.0;
    if bold {
        w * 1.06
    } else {
        w
    }
}

/// Words cut with "…" to fit `width` points.
pub fn fit(s: &str, size: f32, bold: bool, width: f32) -> String {
    let one_line: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if text_width(&one_line, size, bold) <= width {
        return one_line;
    }
    let mut chars: Vec<char> = one_line.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if text_width(&t, size, bold) <= width {
            return t;
        }
    }
    "…".into()
}

pub(crate) fn encode(s: &str) -> Vec<u8> {
    s.chars().map(win_ansi).collect()
}

/// A list on A4 pages: the title and its line on the first page, the headings on every page, a thin line under
/// each row.
pub fn table(t: &Table) -> Vec<u8> {
    const M: f32 = 40.0;
    let (pw, ph) = A4;
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let regular = Ref::new(3);
    let bold = Ref::new(4);
    pdf.type1_font(regular)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(bold)
        .base_font(Name(b"Helvetica-Bold"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    let mut next = 5;
    let mut kids = Vec::new();
    let col_width = |i: usize| -> f32 {
        let start = t.columns.get(i).copied().unwrap_or(M);
        let end = t.columns.get(i + 1).copied().unwrap_or(pw - M);
        (end - start - 8.0).max(10.0)
    };
    let mut pages: Vec<Content> = Vec::new();
    let mut c = Content::new();
    let text = |c: &mut Content, font: &[u8], size: f32, x: f32, y: f32, s: &str, grey: f32| {
        c.set_fill_gray(grey);
        c.begin_text();
        c.set_font(Name(font), size);
        c.next_line(x, ph - y);
        c.show(Str(&encode(s)));
        c.end_text();
    };
    let rule = |c: &mut Content, y: f32| {
        c.set_stroke_gray(0.8);
        c.set_line_width(0.5);
        c.move_to(M, ph - y);
        c.line_to(pw - M, ph - y);
        c.stroke();
    };
    let start_page = |c: &mut Content, first: bool| -> f32 {
        let mut y = M + 10.0;
        if first {
            text(
                c,
                b"F2",
                18.0,
                M,
                y,
                &fit(&t.title, 18.0, true, pw - 2.0 * M),
                0.0,
            );
            y += 16.0;
            text(
                c,
                b"F1",
                7.5,
                M,
                y,
                &fit(&t.subtitle, 7.5, false, pw - 2.0 * M),
                0.33,
            );
            y += 22.0;
        }
        for (i, h) in t.heads.iter().enumerate() {
            let x = t.columns.get(i).copied().unwrap_or(M);
            text(c, b"F2", 9.0, x, y, &fit(h, 9.0, true, col_width(i)), 0.0);
        }
        y += 6.0;
        rule(c, y);
        y + 12.0
    };
    let mut y = start_page(&mut c, true);
    for r in &t.rows {
        if y > ph - M - 30.0 {
            pages.push(std::mem::replace(&mut c, Content::new()));
            y = start_page(&mut c, false);
        }
        for (i, cell) in r.cells.iter().enumerate() {
            let x = t.columns.get(i).copied().unwrap_or(M);
            text(
                &mut c,
                b"F1",
                9.0,
                x,
                y,
                &fit(cell, 9.0, false, col_width(i)),
                0.0,
            );
        }
        if !r.extra.is_empty() {
            y += 10.0;
            text(
                &mut c,
                b"F1",
                7.5,
                M,
                y,
                &fit(&r.extra, 7.5, false, pw - 2.0 * M),
                0.33,
            );
        }
        y += 6.0;
        rule(&mut c, y);
        y += 12.0;
    }
    pages.push(c);
    for content in pages {
        let page = Ref::new(next);
        let stream = Ref::new(next + 1);
        next += 2;
        kids.push(page);
        pdf.stream(stream, &content.finish());
        let mut pg = pdf.page(page);
        pg.media_box(Rect::new(0.0, 0.0, pw, ph));
        pg.parent(tree);
        pg.contents(stream);
        let mut res = pg.resources();
        let mut fonts = res.fonts();
        fonts.pair(Name(b"F1"), regular);
        fonts.pair(Name(b"F2"), bold);
        fonts.finish();
        res.finish();
        pg.finish();
    }
    pdf.pages(tree)
        .count(i32::try_from(kids.len()).unwrap_or(0))
        .kids(kids);
    pdf.catalog(catalog).pages(tree);
    pdf.finish()
}

/// How many pages a PDF says it has (a quick look for the viewer's "Page 1 of 2", without drawing it); `None` when
/// it doesn't say plainly.
pub fn page_count(pdf: &[u8]) -> Option<usize> {
    let text = String::from_utf8_lossy(pdf);
    let mut most = None;
    let mut rest = text.as_ref();
    while let Some(i) = rest.find("/Count") {
        let after = rest.get(i + 6..).unwrap_or("");
        let n: String = after
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if let Ok(v) = n.parse::<usize>() {
            most = Some(most.map_or(v, |m: usize| m.max(v)));
        }
        rest = after;
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg() -> Vec<u8> {
        vec![0xFF, 0xD8, 0xFF, 0xD9]
    }

    #[test]
    fn scanned_pages() {
        let pdf = images(&[
            Page {
                jpeg: jpeg(),
                width: 1000,
                height: 2000,
                grey: false,
            },
            Page {
                jpeg: jpeg(),
                width: 800,
                height: 600,
                grey: true,
            },
        ])
        .unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert_eq!(page_count(&pdf), Some(2));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/DCTDecode"));
        assert!(text.contains("/DeviceGray"));
        assert_eq!(images(&[]).unwrap_err(), Problem::Empty);
        assert_eq!(
            images(&[Page {
                jpeg: jpeg(),
                width: 0,
                height: 5,
                grey: false
            }])
            .unwrap_err()
            .words(),
            "A page couldn't be read."
        );
    }

    #[test]
    fn page_shapes() {
        assert_eq!(page_size(1000, 2000), (595.0, 1190.0));
        let wide = page_size(2000, 1000);
        assert_eq!(wide, (1684.0, 842.0));
        // a very wide strip is never narrower than A4
        assert!(page_size(100, 99).0 >= 595.0);
    }

    #[test]
    fn a_list_on_paper() {
        let rows = (0..80)
            .map(|i| Row {
                cells: vec![
                    format!("Washing machine {i}"),
                    "24 Dec 2025".into(),
                    "The Good Guys".into(),
                    "24 Dec 2026".into(),
                    "$1,149.00".into(),
                ],
                extra: if i % 2 == 0 {
                    "LG · Serial SN1".into()
                } else {
                    String::new()
                },
            })
            .collect();
        let pdf = table(&Table {
            title: "Warranties".into(),
            subtitle: "Made 14 December 2026 · 80 warranties".into(),
            columns: vec![40.0, 230.0, 305.0, 405.0, 485.0],
            heads: vec![
                "What".into(),
                "Bought".into(),
                "From".into(),
                "Ends".into(),
                "Price".into(),
            ],
            rows,
        });
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(page_count(&pdf).unwrap() >= 2);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("Helvetica-Bold"));
        assert!(text.contains("WinAnsiEncoding"));
    }

    #[test]
    fn letters_and_fitting() {
        assert_eq!(win_ansi('A'), b'A');
        assert_eq!(win_ansi('é'), 0xE9);
        assert_eq!(win_ansi('€'), 0x80);
        assert_eq!(win_ansi('·'), 0xB7);
        assert_eq!(win_ansi('漢'), b'?');
        assert_eq!(text_width("0", 10.0, false), 5.56);
        let f = fit("A very long product name that won't fit", 9.0, false, 60.0);
        assert!(f.ends_with('…'));
        assert!(text_width(&f, 9.0, false) <= 60.0);
        assert_eq!(fit("Short", 9.0, false, 100.0), "Short");
    }
}
