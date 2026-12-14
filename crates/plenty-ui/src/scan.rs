//! The receipt scanner (Plenty Core branch `warranty-core`; Plenty Warranty handover §6.1, built once for Plenty
//! Budget too): the phone's camera app takes the photo (the shell's `Pick::Photo`), then Rust finds the receipt's
//! four edges ([`find_edges`]), the person drags any corner ([`Quad::moved`]), turns it ([`turn`]), keeps the whole
//! photo ([`Quad::whole`]), adds a page or takes it again; **Keep this receipt** straightens each page
//! ([`straighten`]) and cleans it ([`clean`]: flattened, a little brighter and sharper, colour kept unless grey is
//! asked for), then [`finish`] makes the file the app asked for.
//!
//! One scanner, four settings per app ([`Settings`]): the most pages, what it makes, colour or grey and the longest
//! side, and whether a reader runs afterwards ([`Reader`], the hook for Budget's text reading; Warranty never reads).
//! The Slint screen (`ScanScreen` in `ui/plenty.slint`) only draws the photo, the outline and its handles.
//!
//! Our own code on the `image` crate's pictures (no `imageproc`): a light page on a darker table is found as the
//! biggest light area, its corners as the points furthest out along the two diagonals.
//!
//! ```
//! use plenty_ui::picture::Picture;
//! use plenty_ui::scan::{find_edges, straighten, Quad};
//! // a white page on a dark table
//! let (w, h) = (200, 300);
//! let px = (0..w * h).map(|i| {
//!     let (x, y) = (i % w, i / w);
//!     if (40..160).contains(&x) && (50..250).contains(&y) { 0xFFF0F0F0 } else { 0xFF202020 }
//! }).collect();
//! let photo = Picture::from_argb(w, h, px).unwrap();
//! let q = find_edges(&photo).unwrap();
//! assert!((q.corners[0].0 - 40.0).abs() < 4.0 && (q.corners[0].1 - 50.0).abs() < 4.0);
//! let page = straighten(&photo, &q, 0);
//! assert!((page.width as i32 - 120).abs() <= 4 && (page.height as i32 - 200).abs() <= 4);
//! ```

use crate::picture::{Picture, Problem};
use crate::words::{fill, word};

/// The longest side edges are looked for at (the photo is made this small first; plenty for a receipt's edges).
pub const LOOK_SIDE: u32 = 400;
/// The biggest page a straightened scan makes (pixels on its longest side) when the app asks for full size.
pub const FULL_SIDE: u32 = 3200;

/// A point on the photo, in its pixels.
pub type Point = (f32, f32);

/// The receipt's four corners on the photo: top left, top right, bottom right, bottom left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// The corners, in that order.
    pub corners: [Point; 4],
}

impl Quad {
    /// The whole photo (no cropping).
    pub fn whole(width: u32, height: u32) -> Quad {
        let (w, h) = (
            width.saturating_sub(1) as f32,
            height.saturating_sub(1) as f32,
        );
        Quad {
            corners: [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
        }
    }

    /// One corner dragged to `to`, kept on the photo.
    pub fn moved(&self, corner: usize, to: Point, width: u32, height: u32) -> Quad {
        let mut q = *self;
        let (w, h) = (
            width.saturating_sub(1) as f32,
            height.saturating_sub(1) as f32,
        );
        if let Some(c) = q.corners.get_mut(corner) {
            *c = (to.0.clamp(0.0, w), to.1.clamp(0.0, h));
        }
        q
    }

    /// The same corners after the photo is turned a quarter clockwise (the photo was `height` high).
    pub fn turned(&self, height: u32) -> Quad {
        let h = height.saturating_sub(1) as f32;
        let t = |(x, y): Point| (h - y, x);
        let [tl, tr, br, bl] = self.corners;
        Quad {
            corners: [t(bl), t(tl), t(tr), t(br)],
        }
    }

    /// Scaled from one picture size to another (from the small look to the photo).
    pub fn scaled(&self, by: f32) -> Quad {
        let s = |(x, y): Point| (x * by, y * by);
        Quad {
            corners: self.corners.map(s),
        }
    }

    /// Its area, in square pixels (the shoelace sum).
    pub fn area(&self) -> f32 {
        let c = self.corners;
        let mut a = 0.0;
        for (i, (x1, y1)) in c.iter().enumerate() {
            let (x2, y2) = c.get((i + 1) % 4).copied().unwrap_or_default();
            a += x1 * y2 - x2 * y1;
        }
        a.abs() / 2.0
    }

    /// Whether the four corners make a shape that bulges outwards everywhere (no crossed sides).
    pub fn is_convex(&self) -> bool {
        let c = self.corners;
        let mut sign = 0.0f32;
        for (i, (ax, ay)) in c.iter().copied().enumerate() {
            let (bx, by) = c.get((i + 1) % 4).copied().unwrap_or_default();
            let (cx, cy) = c.get((i + 2) % 4).copied().unwrap_or_default();
            let cross = (bx - ax) * (cy - by) - (by - ay) * (cx - bx);
            if cross.abs() < f32::EPSILON {
                continue;
            }
            if sign == 0.0 {
                sign = cross.signum();
            } else if cross.signum() != sign {
                return false;
            }
        }
        sign != 0.0
    }
}

fn luma(p: u32) -> u8 {
    let [_, r, g, b] = p.to_be_bytes();
    let l = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
    u8::try_from(l).unwrap_or(255)
}

/// A square blur `r` pixels each way (a running sum along rows, then columns).
fn box_blur(g: &[u8], w: usize, h: usize, r: usize) -> Vec<u8> {
    if w == 0 || h == 0 || g.len() != w * h {
        return g.to_vec();
    }
    let at = |v: &[u8], i: usize| u32::from(v.get(i).copied().unwrap_or(0));
    let mean = |sum: u32, n: usize| {
        u8::try_from(sum / u32::try_from(n).unwrap_or(1).max(1)).unwrap_or(255)
    };
    let mut tmp = Vec::with_capacity(g.len());
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (x.saturating_sub(r), (x + r).min(w - 1));
            let sum: u32 = (a..=b).map(|i| at(g, y * w + i)).sum();
            tmp.push(mean(sum, b - a + 1));
        }
    }
    let mut out = Vec::with_capacity(g.len());
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (y.saturating_sub(r), (y + r).min(h - 1));
            let sum: u32 = (a..=b).map(|j| at(&tmp, j * w + x)).sum();
            out.push(mean(sum, b - a + 1));
        }
    }
    out
}

/// Otsu's threshold: the grey level that best splits the picture into light and dark.
fn otsu(g: &[u8]) -> u8 {
    let mut hist = [0u64; 256];
    for v in g {
        if let Some(n) = hist.get_mut(usize::from(*v)) {
            *n += 1;
        }
    }
    let total = g.len() as f64;
    let sum: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, n)| i as f64 * *n as f64)
        .sum();
    let (mut sum_b, mut w_b, mut best, mut best_t) = (0.0, 0.0, 0.0, 128u8);
    for (t, n) in hist.iter().enumerate() {
        w_b += *n as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += t as f64 * *n as f64;
        let (m_b, m_f) = (sum_b / w_b, (sum - sum_b) / w_f);
        let between = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if between > best {
            best = between;
            best_t = u8::try_from(t).unwrap_or(128);
        }
    }
    best_t
}

/// The biggest 4-connected area of `true`, as its pixel indexes.
fn biggest_area(mask: &[bool], w: usize, h: usize) -> Vec<usize> {
    let mut seen = vec![false; mask.len()];
    let mut best: Vec<usize> = Vec::new();
    let mut stack = Vec::new();
    let on = |j: usize| mask.get(j).copied().unwrap_or(false);
    for start in 0..mask.len() {
        if !on(start) || seen.get(start).copied().unwrap_or(true) {
            continue;
        }
        let mut area = Vec::new();
        if let Some(s) = seen.get_mut(start) {
            *s = true;
        }
        stack.push(start);
        while let Some(i) = stack.pop() {
            area.push(i);
            let (x, y) = (i % w, i / w);
            let mut near = |j: usize| {
                if let Some(s) = seen.get_mut(j) {
                    if on(j) && !*s {
                        *s = true;
                        stack.push(j);
                    }
                }
            };
            if x > 0 {
                near(i - 1);
            }
            if x + 1 < w {
                near(i + 1);
            }
            if y > 0 {
                near(i - w);
            }
            if y + 1 < h {
                near(i + w);
            }
        }
        if area.len() > best.len() {
            best = area;
        }
    }
    best
}

/// Finds the receipt's four corners on a photo; `None` when it can't ("couldn't find the edges: drag the corners").
pub fn find_edges(photo: &Picture) -> Option<Quad> {
    if photo.width < 8 || photo.height < 8 {
        return None;
    }
    let small = photo.fitted(LOOK_SIDE);
    let (w, h) = (small.width as usize, small.height as usize);
    let grey: Vec<u8> = small.pixels.iter().map(|p| luma(*p)).collect();
    let soft = box_blur(&grey, w, h, 1);
    let t = otsu(&soft);
    let mask: Vec<u8> = soft.iter().map(|v| if *v > t { 255 } else { 0 }).collect();
    // closed: the printed lines on a receipt mustn't cut the paper into strips
    let grown: Vec<u8> = box_blur(&mask, w, h, 3)
        .iter()
        .map(|v| if *v > 0 { 255 } else { 0 })
        .collect();
    let mask: Vec<bool> = box_blur(&grown, w, h, 3)
        .iter()
        .map(|v| *v == 255)
        .collect();
    let area = biggest_area(&mask, w, h);
    let n = area.len() as f32;
    let all = (w * h) as f32;
    if n < all * 0.08 || n > all * 0.97 {
        return None;
    }
    let mut tl = (f32::MAX, (0.0, 0.0));
    let mut br = (f32::MIN, (0.0, 0.0));
    let mut tr = (f32::MIN, (0.0, 0.0));
    let mut bl = (f32::MAX, (0.0, 0.0));
    for i in area {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let (s, d) = (x + y, x - y);
        if s < tl.0 {
            tl = (s, (x, y));
        }
        if s > br.0 {
            br = (s, (x, y));
        }
        if d > tr.0 {
            tr = (d, (x, y));
        }
        if d < bl.0 {
            bl = (d, (x, y));
        }
    }
    let q = Quad {
        corners: [tl.1, tr.1, br.1, bl.1],
    };
    if !q.is_convex() || q.area() < all * 0.06 {
        return None;
    }
    let by = photo.width.max(photo.height) as f32 / small.width.max(small.height) as f32;
    Some(q.scaled(by))
}

fn dist(a: Point, b: Point) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// The projective map from the unit square to the four corners (Heckbert's square-to-quad), as nine numbers.
fn square_to_quad(q: &Quad) -> [f32; 9] {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = q.corners;
    let (sx, sy) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
    if sx.abs() < 1e-6 && sy.abs() < 1e-6 {
        return [x1 - x0, x2 - x1, x0, y1 - y0, y2 - y1, y0, 0.0, 0.0, 1.0];
    }
    let (dx1, dx2, dy1, dy2) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
    let den = dx1 * dy2 - dx2 * dy1;
    let den = if den.abs() < 1e-9 { 1e-9 } else { den };
    let g = (sx * dy2 - dx2 * sy) / den;
    let hh = (dx1 * sy - sx * dy1) / den;
    [
        x1 - x0 + g * x1,
        x3 - x0 + hh * x3,
        x0,
        y1 - y0 + g * y1,
        y3 - y0 + hh * y3,
        y0,
        g,
        hh,
        1.0,
    ]
}

fn sample(p: &Picture, x: f32, y: f32) -> u32 {
    let (w, h) = (p.width as usize, p.height as usize);
    let x = x.clamp(0.0, (w - 1) as f32);
    let y = y.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let px = |xx: usize, yy: usize| {
        p.pixels
            .get(yy * w + xx)
            .copied()
            .unwrap_or(0xFFFFFFFF)
            .to_be_bytes()
    };
    let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    let mix = |k: usize| {
        let ch = |v: [u8; 4]| f32::from(v.get(k).copied().unwrap_or(0));
        let top = ch(a) * (1.0 - fx) + ch(b) * fx;
        let bot = ch(c) * (1.0 - fx) + ch(d) * fx;
        (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8
    };
    u32::from_be_bytes([mix(0), mix(1), mix(2), mix(3)])
}

/// The receipt cut out and made square-on: as wide as its longer top or bottom side, as high as its longer left or
/// right side (made smaller to `max_side` when that's not 0).
pub fn straighten(photo: &Picture, q: &Quad, max_side: u32) -> Picture {
    let [tl, tr, br, bl] = q.corners;
    let mut w = dist(tl, tr).max(dist(bl, br)).round().max(1.0);
    let mut h = dist(tl, bl).max(dist(tr, br)).round().max(1.0);
    let cap = if max_side == 0 {
        FULL_SIDE
    } else {
        max_side.min(FULL_SIDE)
    } as f32;
    let longest = w.max(h);
    if longest > cap {
        w = (w * cap / longest).round().max(1.0);
        h = (h * cap / longest).round().max(1.0);
    }
    let (ow, oh) = (w as u32, h as u32);
    if photo.width == 0 || photo.height == 0 {
        return Picture {
            width: ow,
            height: oh,
            pixels: vec![0xFFFFFFFF; (ow * oh) as usize],
        };
    }
    let m = square_to_quad(q);
    let mut pixels = Vec::with_capacity((ow * oh) as usize);
    for j in 0..oh {
        let v = (j as f32 + 0.5) / h;
        for i in 0..ow {
            let u = (i as f32 + 0.5) / w;
            let z = m[6] * u + m[7] * v + m[8];
            let z = if z.abs() < 1e-9 { 1e-9 } else { z };
            let x = (m[0] * u + m[1] * v + m[2]) / z;
            let y = (m[3] * u + m[4] * v + m[5]) / z;
            pixels.push(sample(photo, x, y));
        }
    }
    Picture {
        width: ow,
        height: oh,
        pixels,
    }
}

/// A quarter turn clockwise.
pub fn turn(p: &Picture) -> Picture {
    let (w, h) = (p.width as usize, p.height as usize);
    let mut pixels = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            // (x, y) goes to (h - 1 - y, x) in a picture h wide
            let nx = h - 1 - y;
            if let (Some(d), Some(s)) = (pixels.get_mut(x * h + nx), p.pixels.get(y * w + x)) {
                *d = *s;
            }
        }
    }
    Picture {
        width: p.height,
        height: p.width,
        pixels,
    }
}

/// Cleaned: shadows and uneven light flattened (each pixel against the light around it), a little brighter, a little
/// sharper; colour kept, or grey when asked.
pub fn clean(p: &Picture, grey: bool) -> Picture {
    let (w, h) = (p.width as usize, p.height as usize);
    if w < 3 || h < 3 {
        return p.clone();
    }
    let l: Vec<u8> = p.pixels.iter().map(|x| luma(*x)).collect();
    // the light around each pixel: a wide blur of the brightness
    let r = (w.max(h) / 24).clamp(4, 60);
    let around = box_blur(&box_blur(&l, w, h, r), w, h, r);
    let near = box_blur(&l, w, h, 1);
    let mut pixels = Vec::with_capacity(w * h);
    for (i, px) in p.pixels.iter().enumerate() {
        let [a, rr, gg, bb] = px.to_be_bytes();
        let byte = |v: &[u8]| f32::from(v.get(i).copied().unwrap_or(128));
        let bg = byte(&around).max(24.0);
        let gain = (245.0 / bg).clamp(0.8, 3.0);
        // sharpen: the brightness pulled away from its close neighbours
        let lift = (byte(&l) - byte(&near)) * 0.6;
        let f = |c: u8| (f32::from(c) * gain + lift).round().clamp(0.0, 255.0) as u8;
        let (r2, g2, b2) = (f(rr), f(gg), f(bb));
        let out = if grey {
            let y = luma(u32::from_be_bytes([a, r2, g2, b2]));
            [a, y, y, y]
        } else {
            [a, r2, g2, b2]
        };
        pixels.push(u32::from_be_bytes(out));
    }
    Picture {
        width: p.width,
        height: p.height,
        pixels,
    }
}

/// What the scanner makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Makes {
    /// One PDF for any number of pages (Warranty's "Save scans as: PDF").
    Pdf,
    /// One JPEG for one page; more pages are always a PDF (Warranty's "Photo (JPEG)").
    JpegOrPdf,
    /// One JPEG a page (Budget).
    JpegEach,
}

/// The four settings an app opens the scanner with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The most pages (0: no limit within the size cap).
    pub max_pages: usize,
    /// What it makes.
    pub makes: Makes,
    /// Grey rather than colour.
    pub grey: bool,
    /// The longest side of each page (0: full size).
    pub longest_side: u32,
    /// Whether the app's reader runs afterwards.
    pub read_after: bool,
    /// Whether edges are looked for (Warranty's "Find the edges"; off keeps the whole photo).
    pub find_edges: bool,
}

impl Settings {
    /// Plenty Warranty's: no page limit, a PDF (or one JPEG), colour, full size, never read.
    pub fn warranty(pdf: bool, find_edges: bool) -> Settings {
        Settings {
            max_pages: 0,
            makes: if pdf { Makes::Pdf } else { Makes::JpegOrPdf },
            grey: false,
            longest_side: 0,
            read_after: false,
            find_edges,
        }
    }

    /// Plenty Budget's (its design handover): up to 4 pages, one JPEG a page, grey, 2,000 px, then read.
    pub fn budget() -> Settings {
        Settings {
            max_pages: 4,
            makes: Makes::JpegEach,
            grey: true,
            longest_side: 2000,
            read_after: true,
            find_edges: true,
        }
    }

    /// Whether another page may be added after `pages`.
    pub fn may_add(&self, pages: usize) -> bool {
        self.max_pages == 0 || pages < self.max_pages
    }
}

/// The hook for an app's reader (Budget's text reading, its own design): given the finished pages, what it read.
pub trait Reader {
    /// Reads the pages; `None` when it read nothing.
    fn read(&self, pages: &[Picture]) -> Option<String>;
}

/// A file the scanner made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// Its bytes.
    pub bytes: Vec<u8>,
    /// Its kind ("application/pdf" or "image/jpeg").
    pub mime: &'static str,
    /// Its name ("Receipt 14 December 2026.pdf").
    pub name: String,
}

/// JPEG quality for scans.
pub const QUALITY: u8 = 85;

fn jpeg_page(p: &Picture) -> Result<plenty_pdf::Page, Problem> {
    // the JPEG is always written in colour (a grey page is grey in it), so the PDF says colour
    Ok(plenty_pdf::Page {
        jpeg: p.to_jpeg(QUALITY)?,
        width: p.width,
        height: p.height,
        grey: false,
    })
}

/// A file name from words (a warranty's name, or "Receipt 14 December 2026"): no folders, nothing odd.
pub fn file_name(base: &str, ending: &str) -> String {
    let safe: String = base
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " .-_()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = safe.trim().trim_start_matches('.');
    let safe: String = safe.chars().take(100).collect();
    let safe = if safe.is_empty() {
        "Receipt".to_string()
    } else {
        safe
    };
    format!("{safe}.{ending}")
}

/// Makes the files from the finished pages (straightened and cleaned), named from `base`. Budget's one JPEG a page
/// gives several; Warranty's always one.
pub fn finish(pages: &[Picture], settings: &Settings, base: &str) -> Result<Vec<Made>, String> {
    if pages.is_empty() {
        return Err(plenty_pdf::Problem::Empty.words().into());
    }
    let sized: Vec<Picture> = pages
        .iter()
        .map(|p| {
            if settings.longest_side > 0 {
                p.fitted(settings.longest_side)
            } else {
                p.clone()
            }
        })
        .collect();
    let jpeg = |p: &Picture| p.to_jpeg(QUALITY).map_err(|e| e.words().to_string());
    match (settings.makes, sized.as_slice()) {
        (Makes::JpegEach, many) => many
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let name = if many.len() == 1 {
                    base.to_string()
                } else {
                    format!("{base} {}", i + 1)
                };
                Ok(Made {
                    bytes: jpeg(p)?,
                    mime: "image/jpeg",
                    name: file_name(&name, "jpg"),
                })
            })
            .collect(),
        (Makes::JpegOrPdf, [one]) => Ok(vec![Made {
            bytes: jpeg(one)?,
            mime: "image/jpeg",
            name: file_name(base, "jpg"),
        }]),
        _ => {
            let pdf_pages = sized
                .iter()
                .map(jpeg_page)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.words().to_string())?;
            let bytes = plenty_pdf::images(&pdf_pages).map_err(|e| e.words().to_string())?;
            Ok(vec![Made {
                bytes,
                mime: "application/pdf",
                name: file_name(base, "pdf"),
            }])
        }
    }
}

/// The line over the photo: "Page 2 of 2 · edges found", or "… · couldn't find the edges: drag the corners".
pub fn title_line(page: usize, of: usize, found: bool) -> String {
    let key = if found {
        "plenty_core_scan_found"
    } else {
        "plenty_core_scan_not_found"
    };
    fill(key, &[&page.to_string(), &of.max(page).to_string()])
}

/// The scanner's words: the hint, the four tools and the main button.
pub fn tool_words() -> [String; 6] {
    [
        word("plenty_core_scan_hint").to_string(),
        word("plenty_core_scan_turn").to_string(),
        word("plenty_core_scan_whole").to_string(),
        word("plenty_core_scan_add_page").to_string(),
        word("plenty_core_scan_again").to_string(),
        word("plenty_core_scan_keep").to_string(),
    ]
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

    /// A light page with its corners at `c` on a dark table, drawn by testing each pixel against the four sides.
    fn photo(w: u32, h: u32, c: [Point; 4]) -> Picture {
        let inside = |x: f32, y: f32| {
            (0..4).all(|i| {
                let (ax, ay) = c[i];
                let (bx, by) = c[(i + 1) % 4];
                (bx - ax) * (y - ay) - (by - ay) * (x - ax) >= 0.0
            })
        };
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                if inside(x, y) {
                    // a printed line every 20 rows
                    if (i / w).is_multiple_of(20) {
                        0xFF404040
                    } else {
                        0xFFEDEAE0
                    }
                } else {
                    0xFF2A2622
                }
            })
            .collect();
        Picture::from_argb(w, h, px).unwrap()
    }

    #[test]
    fn edges_found_on_a_tilted_receipt() {
        let corners = [(120.0, 80.0), (560.0, 140.0), (500.0, 900.0), (70.0, 860.0)];
        let p = photo(640, 960, corners);
        let q = find_edges(&p).expect("edges");
        for (a, b) in q.corners.iter().zip(corners.iter()) {
            assert!(dist(*a, *b) < 14.0, "{a:?} vs {b:?}");
        }
        let page = straighten(&p, &q, 0);
        assert!((page.width as i32 - 443).abs() < 20, "{}", page.width);
        assert!((page.height as i32 - 790).abs() < 25, "{}", page.height);
        // the straightened page is the paper (light, with its printed lines), not the table
        let light = page.pixels.iter().filter(|p| luma(**p) > 150).count();
        assert!(
            light * 10 > page.pixels.len() * 8,
            "{light} of {}",
            page.pixels.len()
        );
    }

    #[test]
    fn no_edges_on_a_plain_photo() {
        let flat = Picture::from_argb(100, 100, vec![0xFF808080; 10_000]).unwrap();
        assert!(find_edges(&flat).is_none());
        let all_paper = photo(
            100,
            100,
            [(-5.0, -5.0), (110.0, -5.0), (110.0, 110.0), (-5.0, 110.0)],
        );
        assert!(find_edges(&all_paper).is_none());
        assert!(find_edges(&Picture::from_argb(4, 4, vec![0; 16]).unwrap()).is_none());
    }

    #[test]
    fn corners_drag_turn_and_whole() {
        let q = Quad::whole(100, 200);
        assert_eq!(q.corners[2], (99.0, 199.0));
        let m = q.moved(0, (-20.0, 50.0), 100, 200);
        assert_eq!(m.corners[0], (0.0, 50.0));
        assert_eq!(q.moved(9, (1.0, 1.0), 100, 200), q);
        let t = q.turned(200);
        assert_eq!(t, Quad::whole(200, 100));
        assert!(q.is_convex());
        let crossed = Quad {
            corners: [(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)],
        };
        assert!(!crossed.is_convex());
        assert_eq!(Quad::whole(11, 11).area(), 100.0);
    }

    #[test]
    fn turning_a_picture() {
        let p = Picture::from_argb(2, 1, vec![1, 2]).unwrap();
        let t = turn(&p);
        assert_eq!((t.width, t.height), (1, 2));
        assert_eq!(t.pixels, vec![1, 2]);
        let p = Picture::from_argb(2, 2, vec![1, 2, 3, 4]).unwrap();
        assert_eq!(turn(&p).pixels, vec![3, 1, 4, 2]);
    }

    #[test]
    fn cleaning_flattens_a_shadow() {
        // paper with a shadow over its left half
        let (w, h) = (120u32, 80u32);
        let px = (0..w * h)
            .map(|i| if i % w < 60 { 0xFF8A8780 } else { 0xFFE8E5DE })
            .collect();
        let p = Picture::from_argb(w, h, px).unwrap();
        let c = clean(&p, false);
        let left = luma(c.pixels[(40 * w + 10) as usize]);
        let right = luma(c.pixels[(40 * w + 110) as usize]);
        assert!(left > 200 && right > 200, "{left} {right}");
        let g = clean(&p, true);
        let [_, r, gg, b] = g.pixels[0].to_be_bytes();
        assert!(r == gg && gg == b);
    }

    #[test]
    fn the_files_it_makes() {
        let page = Picture::from_argb(40, 60, vec![0xFFFFFFFF; 2400]).unwrap();
        let one = finish(
            std::slice::from_ref(&page),
            &Settings::warranty(false, true),
            "Receipt 14 December 2026",
        )
        .unwrap();
        assert_eq!(
            (one.len(), one[0].mime, one[0].name.as_str()),
            (1, "image/jpeg", "Receipt 14 December 2026.jpg")
        );
        let two = finish(
            &[page.clone(), page.clone()],
            &Settings::warranty(false, true),
            "Washing machine",
        )
        .unwrap();
        assert_eq!(
            (two.len(), two[0].mime, two[0].name.as_str()),
            (1, "application/pdf", "Washing machine.pdf")
        );
        assert_eq!(plenty_pdf::page_count(&two[0].bytes), Some(2));
        let pdf = finish(
            std::slice::from_ref(&page),
            &Settings::warranty(true, true),
            "R",
        )
        .unwrap();
        assert_eq!(pdf[0].mime, "application/pdf");
        let budget = finish(&[page.clone(), page], &Settings::budget(), "Shop").unwrap();
        assert_eq!(budget.len(), 2);
        assert_eq!(budget[1].name, "Shop 2.jpg");
        assert!(finish(&[], &Settings::budget(), "x").is_err());
        assert!(Settings::budget().may_add(3) && !Settings::budget().may_add(4));
        assert!(Settings::warranty(true, true).may_add(400));
        assert_eq!(file_name("a/b: c", "pdf"), "a_b_ c.pdf");
    }

    #[test]
    fn words() {
        assert_eq!(title_line(2, 2, true), "Page 2 of 2 · edges found");
        assert_eq!(
            title_line(1, 1, false),
            "Page 1 of 1 · couldn't find the edges: drag the corners"
        );
        assert_eq!(tool_words()[0], "Drag a corner to fit the receipt's edge.");
        assert_eq!(tool_words()[5], "Keep this receipt");
    }
}
