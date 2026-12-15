//! Pages laid out by hand (branch `plants-core`; Plenty Plants' pot labels, 15 to an A4 sheet with their QR codes,
//! and its Progress report, with photos side by side and a chart beside a table): each page is a list of marks placed
//! in points from its top-left corner (text in Helvetica or Helvetica-Bold, JPEG photos, lines and joined lines,
//! filled boxes, and a QR code's squares). The app decides where everything goes; this writes it.
//!
//! ```
//! use plenty_pdf::sheet::{write, Mark, Sheet};
//! let page = Sheet { size: plenty_pdf::A4, marks: vec![
//!     Mark::Text { x: 40.0, y: 60.0, size: 18.0, bold: true, grey: 0.0, text: "Monstera".into() },
//!     Mark::Line { points: vec![(40.0, 70.0), (300.0, 70.0)], width: 0.5, grey: 0.6 },
//!     Mark::Squares { x: 40.0, y: 80.0, cell: 2.0, size: 2, dark: vec![true, false, false, true] },
//! ]};
//! let pdf = write(&[page]).unwrap();
//! assert_eq!(plenty_pdf::page_count(&pdf), Some(1));
//! ```

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};

use crate::{encode, Problem, MAX_PAGES};

/// One thing on a page. Places are in points from the page's top-left corner.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// Words on one line, `y` their baseline; `grey` 0 black to 1 white.
    Text {
        /// From the left.
        x: f32,
        /// The baseline, from the top.
        y: f32,
        /// Size in points.
        size: f32,
        /// Helvetica-Bold.
        bold: bool,
        /// 0 black to 1 white.
        grey: f32,
        /// The words (letters Helvetica lacks print as `?`).
        text: String,
    },
    /// A JPEG photo in a box (stretched to it: the app keeps its shape).
    Photo {
        /// From the left.
        x: f32,
        /// Its top, from the top.
        y: f32,
        /// Wide, in points.
        w: f32,
        /// High, in points.
        h: f32,
        /// The JPEG.
        jpeg: Vec<u8>,
        /// Its pixels across.
        px_w: u32,
        /// Its pixels down.
        px_h: u32,
    },
    /// A line through points (two for a plain line).
    Line {
        /// The points.
        points: Vec<(f32, f32)>,
        /// Its width in points.
        width: f32,
        /// 0 black to 1 white.
        grey: f32,
    },
    /// A filled box.
    Fill {
        /// From the left.
        x: f32,
        /// Its top.
        y: f32,
        /// Wide.
        w: f32,
        /// High.
        h: f32,
        /// 0 black to 1 white.
        grey: f32,
    },
    /// A QR code's squares (Plenty UI's `qr::squares`): `size` × `size`, dark ones filled black, each `cell` points.
    Squares {
        /// From the left.
        x: f32,
        /// Its top.
        y: f32,
        /// Each square's side, points.
        cell: f32,
        /// Squares across (and down).
        size: usize,
        /// Row by row, dark or not.
        dark: Vec<bool>,
    },
}

/// One page: its size in points (width, height) and its marks, drawn in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    /// Width and height in points (A4 for paper).
    pub size: (f32, f32),
    /// What's on it.
    pub marks: Vec<Mark>,
}

/// The pages as one PDF.
pub fn write(pages: &[Sheet]) -> Result<Vec<u8>, Problem> {
    if pages.is_empty() {
        return Err(Problem::Empty);
    }
    if pages.len() > MAX_PAGES {
        return Err(Problem::TooMany);
    }
    if pages.iter().any(|p| p.size.0 <= 0.0 || p.size.1 <= 0.0) {
        return Err(Problem::NoSize);
    }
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
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let mut kids = Vec::new();
    for page in pages {
        let (pw, ph) = page.size;
        let mut c = Content::new();
        let mut images: Vec<(String, Ref)> = Vec::new();
        for m in &page.marks {
            match m {
                Mark::Text {
                    x,
                    y,
                    size,
                    bold,
                    grey,
                    text,
                } => {
                    c.set_fill_gray(grey.clamp(0.0, 1.0));
                    c.begin_text();
                    c.set_font(Name(if *bold { b"F2" } else { b"F1" }), *size);
                    c.next_line(*x, ph - y);
                    c.show(Str(&encode(text)));
                    c.end_text();
                }
                Mark::Photo {
                    x,
                    y,
                    w,
                    h,
                    jpeg,
                    px_w,
                    px_h,
                } => {
                    if *px_w == 0 || *px_h == 0 || jpeg.is_empty() {
                        continue;
                    }
                    let r = alloc();
                    let name = format!("Im{}", images.len() + 1);
                    let mut xo = pdf.image_xobject(r, jpeg);
                    xo.filter(Filter::DctDecode);
                    xo.width(i32::try_from(*px_w).unwrap_or(i32::MAX));
                    xo.height(i32::try_from(*px_h).unwrap_or(i32::MAX));
                    xo.color_space().device_rgb();
                    xo.bits_per_component(8);
                    xo.finish();
                    c.save_state();
                    c.transform([*w, 0.0, 0.0, *h, *x, ph - y - h]);
                    c.x_object(Name(name.as_bytes()));
                    c.restore_state();
                    images.push((name, r));
                }
                Mark::Line {
                    points,
                    width,
                    grey,
                } => {
                    let mut it = points.iter();
                    if let Some((x0, y0)) = it.next() {
                        c.set_stroke_gray(grey.clamp(0.0, 1.0));
                        c.set_line_width(*width);
                        c.move_to(*x0, ph - y0);
                        for (x, y) in it {
                            c.line_to(*x, ph - y);
                        }
                        c.stroke();
                    }
                }
                Mark::Fill { x, y, w, h, grey } => {
                    c.set_fill_gray(grey.clamp(0.0, 1.0));
                    c.rect(*x, ph - y - h, *w, *h);
                    c.fill_nonzero();
                }
                Mark::Squares {
                    x,
                    y,
                    cell,
                    size,
                    dark,
                } => {
                    c.set_fill_gray(0.0);
                    for row in 0..*size {
                        for col in 0..*size {
                            if dark.get(row * size + col) == Some(&true) {
                                let (sx, sy) = (x + col as f32 * cell, y + row as f32 * cell);
                                c.rect(sx, ph - sy - cell, *cell, *cell);
                            }
                        }
                    }
                    c.fill_nonzero();
                }
            }
        }
        let page_ref = alloc();
        let stream = alloc();
        kids.push(page_ref);
        pdf.stream(stream, &c.finish());
        let mut pg = pdf.page(page_ref);
        pg.media_box(Rect::new(0.0, 0.0, pw, ph));
        pg.parent(tree);
        pg.contents(stream);
        let mut res = pg.resources();
        let mut fonts = res.fonts();
        fonts.pair(Name(b"F1"), regular);
        fonts.pair(Name(b"F2"), bold);
        fonts.finish();
        if !images.is_empty() {
            let mut xs = res.x_objects();
            for (name, r) in &images {
                xs.pair(Name(name.as_bytes()), *r);
            }
            xs.finish();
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

/// A grid of equal boxes on a page (labels: 3 across, 5 down on A4), each box's top-left corner and size, row by
/// row, inside `margin` points and with `gap` points between boxes.
///
/// ```
/// let boxes = plenty_pdf::sheet::grid(plenty_pdf::A4, 3, 5, 20.0, 8.0);
/// assert_eq!(boxes.len(), 15);
/// assert_eq!(boxes[0].0, 20.0);
/// ```
pub fn grid(
    size: (f32, f32),
    across: usize,
    down: usize,
    margin: f32,
    gap: f32,
) -> Vec<(f32, f32, f32, f32)> {
    if across == 0 || down == 0 {
        return Vec::new();
    }
    let w = (size.0 - 2.0 * margin - gap * (across as f32 - 1.0)) / across as f32;
    let h = (size.1 - 2.0 * margin - gap * (down as f32 - 1.0)) / down as f32;
    let mut out = Vec::with_capacity(across * down);
    for row in 0..down {
        for col in 0..across {
            out.push((
                margin + col as f32 * (w + gap),
                margin + row as f32 * (h + gap),
                w,
                h,
            ));
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::A4;

    #[test]
    fn pages_with_photos_text_and_squares() {
        let jpeg = vec![0xFF, 0xD8, 0xFF, 0xD9];
        let a = Sheet {
            size: A4,
            marks: vec![
                Mark::Photo {
                    x: 40.0,
                    y: 100.0,
                    w: 200.0,
                    h: 150.0,
                    jpeg: jpeg.clone(),
                    px_w: 1,
                    px_h: 1,
                },
                Mark::Photo {
                    x: 300.0,
                    y: 100.0,
                    w: 200.0,
                    h: 150.0,
                    jpeg,
                    px_w: 1,
                    px_h: 1,
                },
                Mark::Photo {
                    x: 0.0,
                    y: 0.0,
                    w: 1.0,
                    h: 1.0,
                    jpeg: Vec::new(),
                    px_w: 0,
                    px_h: 0,
                },
                Mark::Fill {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                    grey: 0.9,
                },
                Mark::Text {
                    x: 40.0,
                    y: 60.0,
                    size: 12.0,
                    bold: false,
                    grey: 0.2,
                    text: "Café ✓".into(),
                },
            ],
        };
        let b = Sheet {
            size: A4,
            marks: vec![Mark::Line {
                points: vec![],
                width: 1.0,
                grey: 0.0,
            }],
        };
        let pdf = write(&[a, b]).unwrap();
        assert_eq!(crate::page_count(&pdf), Some(2));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Im1") && text.contains("/Im2") && !text.contains("/Im3"));
        assert_eq!(write(&[]).err(), Some(Problem::Empty));
        assert_eq!(write(&[Sheet::default()]).err(), Some(Problem::NoSize));
    }

    #[test]
    fn a_label_grid() {
        let g = grid(A4, 3, 5, 20.0, 8.0);
        let (x, y, w, h) = g[14];
        assert!((x + w - (A4.0 - 20.0)).abs() < 0.01);
        assert!((y + h - (A4.1 - 20.0)).abs() < 0.01);
        assert!(grid(A4, 0, 5, 0.0, 0.0).is_empty());
    }
}
