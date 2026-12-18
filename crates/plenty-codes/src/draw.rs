//! Drawing a designed code (Plenty Code Scanner handover §5.9 and §8 "Drawing"): colours, a colour fade at an angle,
//! the three corners in their own colours, dot and corner shapes, a picture or icon in the middle with clear space
//! round it, a frame, a caption and the margin. One drawing: our own SVG writer makes exact shapes ([`svg`]); pixels
//! for PNG and JPEG come from the same SVG ([`pixels`], with the `pixels` feature, through resvg, which every app
//! already has through Slint), and the scan-back check reads those pixels again ([`scans_back`]).
//!
//! ```
//! use plenty_codes::draw::{svg, Design};
//! use plenty_codes::make::{squares, Ecc, Format};
//! let s = squares(Format::Qr, "hello", Ecc::Medium).unwrap();
//! let page = svg(&s, true, &Design::default(), None, 512);
//! assert!(page.starts_with("<svg"));
//! ```

use serde::{Deserialize, Serialize};

use crate::make::{Ecc, Squares};

/// The centre: nothing, an icon, or a picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Centre {
    /// `none`, `icon` or `picture`.
    pub kind: String,
    /// The icon's name (`wifi`, `link`, `phone`, `email`, `place`, `contact`, `shop`, `home`).
    pub icon: String,
    /// The picture's file hash (the app finds the file).
    pub picture: String,
    /// `square` or `round`.
    pub shape: String,
    /// Clear space round it, in dots (0 to 3).
    pub clear: u8,
    /// Fields from newer versions, kept.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

/// A design, as records keep it (`design` in handover §9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Design {
    /// The code's colour, `#RRGGBB`.
    pub fg: String,
    /// The fade's second colour.
    pub fg2: String,
    /// `one`, `fade` or `corners`.
    pub colour_mode: String,
    /// The three corners' colours (top left, top right, bottom left) for `corners`.
    pub corner_colours: Vec<String>,
    /// The fade's direction, degrees (0 left to right, 90 top to bottom).
    pub angle: f32,
    /// The background.
    pub bg: String,
    /// See-through background.
    pub transparent: bool,
    /// `square`, `rounded`, `round`, `diamond`, `bars`.
    pub dots: String,
    /// `square`, `rounded`, `round`, `leaf`.
    pub corners: String,
    /// The centre.
    pub centre: Centre,
    /// `none`, `rounded`, `label`.
    pub frame: String,
    /// The caption ("" for none).
    pub caption: String,
    /// `regular` or `bold`.
    pub caption_font: String,
    /// `low`, `medium`, `quartile`, `high`.
    pub ecc: String,
    /// The margin, in dots (0 to 10).
    pub margin: u8,
    /// Fields from newer versions, kept.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

impl Default for Design {
    fn default() -> Design {
        Design {
            fg: "#000000".into(),
            fg2: "#5E35B1".into(),
            colour_mode: "one".into(),
            corner_colours: vec!["#000000".into(), "#000000".into(), "#000000".into()],
            angle: 45.0,
            bg: "#FFFFFF".into(),
            transparent: false,
            dots: "square".into(),
            corners: "square".into(),
            centre: Centre {
                kind: "none".into(),
                shape: "square".into(),
                clear: 1,
                ..Centre::default()
            },
            frame: "none".into(),
            caption: String::new(),
            caption_font: "regular".into(),
            ecc: "medium".into(),
            margin: 4,
            other: serde_json::Map::new(),
        }
    }
}

/// The picture or icon drawn in the middle.
#[derive(Debug, Clone, PartialEq)]
pub enum Art {
    /// A PNG (already square or round-cropped, at most 512 px, details stripped).
    Png(Vec<u8>),
    /// An icon's SVG (24 × 24, `currentColor` lines).
    Icon(String),
}

/// The centre's side as a share of the code's side (about 5% of the area, never more than 20%).
pub const CENTRE_SIDE: f32 = 0.22;

/// The error correction a design needs: High when something in the middle covers more than 7% of the code.
pub fn ecc_for(design: &Design, width: usize) -> Ecc {
    let chosen = Ecc::from_key(&design.ecc);
    if design.centre.kind == "none" || design.centre.kind.is_empty() || width == 0 {
        return chosen;
    }
    let side = CENTRE_SIDE * width as f32 + 2.0 * f32::from(design.centre.clear.min(3));
    if (side * side) / (width * width) as f32 > 0.07 {
        Ecc::High
    } else {
        chosen
    }
}

/// `#RRGGBB` to its parts (black for anything else).
pub fn rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim().trim_start_matches('#');
    let p = |r: std::ops::Range<usize>| {
        h.get(r)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .unwrap_or(0)
    };
    if h.len() == 6 {
        (p(0..2), p(2..4), p(4..6))
    } else {
        (0, 0, 0)
    }
}

fn clean_hex(hex: &str) -> String {
    let (r, g, b) = rgb(hex);
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn luminance(hex: &str) -> f32 {
    let (r, g, b) = rgb(hex);
    let lin = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// The contrast ratio between two colours (1 to 21).
pub fn contrast(a: &str, b: &str) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Whether the code's colours stand out enough from the background (3:1 at least, every colour used).
pub fn enough_contrast(d: &Design) -> bool {
    let bg = if d.transparent {
        "#FFFFFF"
    } else {
        d.bg.as_str()
    };
    let mut used = vec![d.fg.as_str()];
    match d.colour_mode.as_str() {
        "fade" => used.push(d.fg2.as_str()),
        "corners" => used.extend(d.corner_colours.iter().map(String::as_str)),
        _ => {}
    }
    used.iter().all(|c| contrast(c, bg) >= 3.0)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn finder(x: usize, y: usize, w: usize, h: usize) -> Option<usize> {
    if x < 7 && y < 7 {
        Some(0)
    } else if x + 7 >= w && x < w && y < 7 {
        Some(1)
    } else if x < 7 && y + 7 >= h && y < h {
        Some(2)
    } else {
        None
    }
}

fn shape(kind: &str, x: f32, y: f32, s: f32, r_round: f32) -> String {
    match kind {
        "rounded" => format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{s}\" height=\"{s}\" rx=\"{r}\"/>",
            r = s * r_round
        ),
        "round" => format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>",
            x + s / 2.0,
            y + s / 2.0,
            s * 0.45
        ),
        "diamond" => format!(
            "<path d=\"M{} {}L{} {}L{} {}L{} {}Z\"/>",
            x + s / 2.0,
            y,
            x + s,
            y + s / 2.0,
            x + s / 2.0,
            y + s,
            x,
            y + s / 2.0
        ),
        _ => format!("<rect x=\"{x}\" y=\"{y}\" width=\"{s}\" height=\"{s}\"/>"),
    }
}

fn leaf(x: f32, y: f32, s: f32, r: f32) -> String {
    format!(
        "M{x0} {y}H{x1}V{y1}Q{x1} {y2} {x2} {y2}H{x}V{y3}Q{x} {y} {x3} {y}Z",
        x0 = x + r,
        x1 = x + s,
        y1 = y + s - r,
        y2 = y + s,
        x2 = x + s - r,
        y3 = y + r,
        x3 = x + r,
    )
}

fn corner_svg(style: &str, x: f32, y: f32, fill: &str) -> String {
    match style {
        "round" => format!(
            "<g fill=\"{fill}\"><path fill-rule=\"evenodd\" d=\"M{cx} {t}a3.5 3.5 0 1 0 0.001 0ZM{cx} {t2}a2.5 2.5 0 1 1 -0.001 0Z\"/><circle cx=\"{cx}\" cy=\"{cy}\" r=\"1.5\"/></g>",
            cx = x + 3.5,
            cy = y + 3.5,
            t = y,
            t2 = y + 1.0,
        ),
        "rounded" => format!(
            "<g fill=\"{fill}\"><path fill-rule=\"evenodd\" d=\"M{x} {y2}a2 2 0 0 1 2 -2h3a2 2 0 0 1 2 2v3a2 2 0 0 1 -2 2h-3a2 2 0 0 1 -2 -2ZM{xi} {yi2}a1.2 1.2 0 0 1 1.2 -1.2h2.6a1.2 1.2 0 0 1 1.2 1.2v2.6a1.2 1.2 0 0 1 -1.2 1.2h-2.6a1.2 1.2 0 0 1 -1.2 -1.2Z\"/><rect x=\"{c}\" y=\"{cy}\" width=\"3\" height=\"3\" rx=\"0.8\"/></g>",
            y2 = y + 2.0,
            xi = x + 1.0,
            yi2 = y + 2.2,
            c = x + 2.0,
            cy = y + 2.0,
        ),
        "leaf" => format!(
            "<g fill=\"{fill}\"><path fill-rule=\"evenodd\" d=\"{outer}{inner}\"/><path d=\"{centre}\"/></g>",
            outer = leaf(x, y, 7.0, 2.5),
            inner = leaf(x + 1.0, y + 1.0, 5.0, 1.6),
            centre = leaf(x + 2.0, y + 2.0, 3.0, 1.0),
        ),
        _ => format!(
            "<g fill=\"{fill}\"><path fill-rule=\"evenodd\" d=\"M{x} {y}h7v7h-7ZM{xi} {yi}v5h5v-5Z\"/><rect x=\"{c}\" y=\"{cy}\" width=\"3\" height=\"3\"/></g>",
            xi = x + 1.0,
            yi = y + 1.0,
            c = x + 2.0,
            cy = y + 2.0,
        ),
    }
}

/// Draws a code as SVG, `px` wide (its height follows). `two_d` is false for barcodes, which get the colours,
/// margin, caption and frame only. `art` is what sits in the middle when the design has one.
pub fn svg(sq: &Squares, two_d: bool, d: &Design, art: Option<&Art>, px: u32) -> String {
    let m = f32::from(d.margin.min(10));
    let (w, h) = (
        sq.width as f32,
        if two_d {
            sq.height as f32
        } else {
            (sq.width as f32 * 0.35).max(24.0)
        },
    );
    let caption = d.caption.trim();
    let cap_size = if two_d {
        (w / 9.0).max(2.4)
    } else {
        (w / 14.0).max(5.0)
    };
    let label = d.frame == "label" && !caption.is_empty();
    let cap_room = if caption.is_empty() {
        0.0
    } else {
        cap_size * 1.8
    };
    let frame_pad = if d.frame == "rounded" || label {
        1.5
    } else {
        0.0
    };
    let total_w = w + 2.0 * m + 2.0 * frame_pad;
    let total_h = h + 2.0 * m + 2.0 * frame_pad + cap_room;
    let px_h = ((px as f32) * total_h / total_w).round().max(1.0);
    let fg = clean_hex(&d.fg);
    let bg = clean_hex(&d.bg);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{px}\" height=\"{px_h}\" viewBox=\"0 0 {total_w} {total_h}\" shape-rendering=\"{}\">",
        if two_d && d.dots == "square" && d.corners == "square" { "crispEdges" } else { "geometricPrecision" }
    );
    let fade = two_d_or_bar_fade(d);
    if fade {
        let a = d.angle.to_radians();
        let (dx, dy) = (a.cos() / 2.0, a.sin() / 2.0);
        out.push_str(&format!(
            "<defs><linearGradient id=\"fade\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"><stop offset=\"0\" stop-color=\"{fg}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs>",
            0.5 - dx,
            0.5 - dy,
            0.5 + dx,
            0.5 + dy,
            clean_hex(&d.fg2)
        ));
    }
    let paint = if fade {
        "url(#fade)".to_string()
    } else {
        fg.clone()
    };
    if !d.transparent {
        out.push_str(&format!(
            "<rect width=\"{total_w}\" height=\"{total_h}\" fill=\"{bg}\"/>"
        ));
    }
    let (ox, oy) = (m + frame_pad, m + frame_pad);
    if d.frame == "rounded" || label {
        out.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"2\" fill=\"none\" stroke=\"{paint}\" stroke-width=\"0.8\"/>",
            m - 0.5 + 0.4,
            m - 0.5 + 0.4,
            w + 2.0 * frame_pad + 1.0 - 0.8,
            h + 2.0 * frame_pad + cap_room + 1.0 - 0.8
        ));
    }
    // the middle, and the dots it hides
    let has_art = two_d && art.is_some() && d.centre.kind != "none" && !d.centre.kind.is_empty();
    let side = (CENTRE_SIDE * w).round();
    let clear = f32::from(d.centre.clear.min(3));
    let (c0, c1) = ((w - side) / 2.0 - clear, (w + side) / 2.0 + clear);
    let hidden = |x: usize, y: usize| {
        has_art
            && (x as f32 + 0.5) > c0
            && (x as f32 + 0.5) < c1
            && (y as f32 + 0.5) > c0
            && (y as f32 + 0.5) < c1
    };
    let corners_apart = d.colour_mode == "corners";
    let is_qr =
        two_d && sq.width == sq.height && sq.width >= 21 && (sq.width - 17).is_multiple_of(4);
    out.push_str(&format!("<g fill=\"{paint}\">"));
    if two_d {
        if d.dots == "bars" {
            for x in 0..sq.width {
                let mut y = 0;
                while y < sq.height {
                    let skip = |y: usize| {
                        !sq.get(x, y)
                            || hidden(x, y)
                            || (is_qr && finder(x, y, sq.width, sq.height).is_some())
                    };
                    if skip(y) {
                        y += 1;
                        continue;
                    }
                    let start = y;
                    while y < sq.height && !skip(y) {
                        y += 1;
                    }
                    out.push_str(&format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"0.8\" height=\"{}\" rx=\"0.4\"/>",
                        ox + x as f32 + 0.1,
                        oy + start as f32 + 0.05,
                        (y - start) as f32 - 0.1
                    ));
                }
            }
        } else {
            for y in 0..sq.height {
                for x in 0..sq.width {
                    if sq.get(x, y)
                        && !hidden(x, y)
                        && !(is_qr && finder(x, y, sq.width, sq.height).is_some())
                    {
                        out.push_str(&shape(&d.dots, ox + x as f32, oy + y as f32, 1.0, 0.3));
                    }
                }
            }
        }
    } else {
        let mut x = 0;
        while x < sq.width {
            if !sq.get(x, 0) {
                x += 1;
                continue;
            }
            let start = x;
            while x < sq.width && sq.get(x, 0) {
                x += 1;
            }
            out.push_str(&format!(
                "<rect x=\"{}\" y=\"{oy}\" width=\"{}\" height=\"{h}\"/>",
                ox + start as f32,
                (x - start) as f32
            ));
        }
    }
    out.push_str("</g>");
    if is_qr {
        let spots = [(0.0, 0.0), (w - 7.0, 0.0), (0.0, h - 7.0)];
        for (i, (fx, fy)) in spots.iter().enumerate() {
            let colour = if corners_apart {
                clean_hex(d.corner_colours.get(i).map(String::as_str).unwrap_or(&d.fg))
            } else {
                paint.clone()
            };
            out.push_str(&corner_svg(&d.corners, ox + fx, oy + fy, &colour));
        }
    }
    if has_art {
        let (ax, ay) = (ox + (w - side) / 2.0, oy + (w - side) / 2.0);
        let round = d.centre.shape == "round";
        match art {
            Some(Art::Png(png)) => {
                if round {
                    out.push_str(&format!(
                        "<clipPath id=\"mid\"><circle cx=\"{}\" cy=\"{}\" r=\"{}\"/></clipPath>",
                        ax + side / 2.0,
                        ay + side / 2.0,
                        side / 2.0
                    ));
                }
                out.push_str(&format!(
                    "<image x=\"{ax}\" y=\"{ay}\" width=\"{side}\" height=\"{side}\"{} xlink:href=\"data:image/png;base64,{}\"/>",
                    if round { " clip-path=\"url(#mid)\"" } else { "" },
                    base64(png)
                ));
            }
            Some(Art::Icon(icon)) => {
                let inner = icon
                    .split_once('>')
                    .map(|(_, rest)| rest.trim_end().trim_end_matches("</svg>").to_string())
                    .unwrap_or_default();
                out.push_str(&format!(
                    "<svg x=\"{ax}\" y=\"{ay}\" width=\"{side}\" height=\"{side}\" viewBox=\"0 0 24 24\" color=\"{fg}\" fill=\"none\" stroke=\"{fg}\">{inner}</svg>"
                ));
            }
            None => {}
        }
    }
    if !caption.is_empty() {
        let cy = oy + h + frame_pad + cap_size * 1.25;
        let weight = if d.caption_font == "bold" {
            "700"
        } else {
            "400"
        };
        if label {
            out.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"1.2\" fill=\"{paint}\"/>",
                m + 0.4,
                oy + h + frame_pad * 0.5,
                w + 2.0 * frame_pad - 0.8,
                cap_room + frame_pad
            ));
        }
        out.push_str(&format!(
            "<text x=\"{}\" y=\"{cy}\" font-family=\"sans-serif\" font-size=\"{cap_size}\" font-weight=\"{weight}\" text-anchor=\"middle\" fill=\"{}\">{}</text>",
            total_w / 2.0,
            if label { &bg } else { &fg },
            esc(caption)
        ));
    }
    out.push_str("</svg>");
    out
}

fn two_d_or_bar_fade(d: &Design) -> bool {
    d.colour_mode == "fade"
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk.first().copied().unwrap_or(0),
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let ch = |s: u32| char::from(T.get(((n >> s) & 63) as usize).copied().unwrap_or(b'A'));
        out.push(ch(18));
        out.push(ch(12));
        out.push(if chunk.len() > 1 { ch(6) } else { '=' });
        out.push(if chunk.len() > 2 { ch(0) } else { '=' });
    }
    out
}

/// Pixels from an SVG made by [`svg`]: RGBA, row by row (straight alpha), its width and height.
#[cfg(feature = "pixels")]
pub fn pixels(svg_text: &str) -> Option<(Vec<u8>, u32, u32)> {
    let mut opt = resvg::usvg::Options::default();
    let mut fonts = resvg::usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    fonts.load_fonts_dir("/system/fonts");
    opt.fontdb = std::sync::Arc::new(fonts);
    let tree = resvg::usvg::Tree::from_str(svg_text, &opt).ok()?;
    let size = tree.size().to_int_size();
    let mut pix = resvg::tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pix.as_mut(),
    );
    let mut rgba = Vec::with_capacity(pix.data().len());
    for p in pix.pixels() {
        let c = p.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Some((rgba, size.width(), size.height()))
}

/// A barcode picture with its words printed under it (Plenty Core 0.33.0: Plenty Wallet's shared barcode picture
/// with the card's number under it, as 0.20.4's had). `argb` is the picture, row by row (`0xAARRGGBB`), `width`
/// wide; the words are black on white in a band under it, as wide as the picture, in the phone's own sans-serif
/// (Android's `/system/fonts`). Gives the new picture and its width and height; the picture alone when there are no
/// words; None when the pixels don't make a `width`-wide picture.
///
/// ```
/// use plenty_codes::draw::words_under;
/// let bar = vec![0xFF00_0000u32; 300 * 100];
/// let (px, w, h) = words_under(&bar, 300, "1234 5678", 32).unwrap();
/// assert_eq!(w, 300);
/// assert!(h > 100);
/// assert_eq!(px.len(), w * h);
/// assert_eq!(px[0], 0xFF00_0000, "the picture is kept at the top");
/// assert_eq!(words_under(&bar, 300, " ", 32).unwrap().2, 100, "no words: the picture alone");
/// ```
#[cfg(feature = "pixels")]
pub fn words_under(
    argb: &[u32],
    width: usize,
    words: &str,
    size: u32,
) -> Option<(Vec<u32>, usize, usize)> {
    if width == 0 || argb.len() % width != 0 {
        return None;
    }
    let height = argb.len() / width;
    let words = words.trim();
    if words.is_empty() {
        return Some((argb.to_vec(), width, height));
    }
    let size = size.clamp(8, 400) as usize;
    let band = size * 2;
    let svg_text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{band}\"><rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\"/><text x=\"{}\" y=\"{}\" font-family=\"sans-serif\" font-size=\"{size}\" text-anchor=\"middle\" fill=\"#000000\" textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\">{}</text></svg>",
        width / 2,
        size * 13 / 10,
        // never wider than the picture: a long number is squeezed to fit
        width.saturating_sub(size).max(1).min(words.chars().count() * size * 6 / 10),
        esc(words)
    );
    let (rgba, bw, bh) = pixels(&svg_text)?;
    let mut out = Vec::with_capacity(argb.len() + width * band);
    out.extend_from_slice(argb);
    if bw as usize != width || bh as usize != band {
        out.extend(std::iter::repeat_n(0xFFFF_FFFF, width * band));
    } else {
        out.extend(rgba.chunks_exact(4).map(|p| match p {
            [r, g, b, _] => {
                0xFF00_0000 | (u32::from(*r) << 16) | (u32::from(*g) << 8) | u32::from(*b)
            }
            _ => 0xFFFF_FFFF,
        }));
    }
    Some((out, width, height + band))
}

/// The scan-back check: the design drawn at 512 px (on white when see-through) and read again; true only when it
/// reads the same text, and the colours have 3:1 contrast or more.
#[cfg(feature = "pixels")]
pub fn scans_back(sq: &Squares, two_d: bool, d: &Design, art: Option<&Art>, text: &str) -> bool {
    if !enough_contrast(d) {
        return false;
    }
    let mut plain = d.clone();
    plain.caption.clear();
    let Some((rgba, w, h)) = pixels(&svg(sq, two_d, &plain, art, 512)) else {
        return false;
    };
    let argb: Vec<u32> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| {
            let a = u32::from(a);
            let mix = |c: u8| (u32::from(c) * a + 255 * (255 - a)) / 255;
            0xff00_0000 | (mix(r) << 16) | (mix(g) << 8) | mix(b)
        })
        .collect();
    crate::find_argb(&argb, w as usize, h as usize)
        .iter()
        .any(|c| c.text == text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::make::{squares, Format};

    #[test]
    fn designs_round_trip_as_json_keeping_unknown_fields() {
        let json = r##"{"fg":"#112233","colourMode":"fade","dots":"round","centre":{"kind":"icon","icon":"wifi","future":1},"newThing":true}"##;
        let d: Design = serde_json::from_str(json).unwrap();
        assert_eq!(d.dots, "round");
        assert_eq!(d.margin, 4);
        let back = serde_json::to_value(&d).unwrap();
        assert_eq!(back["newThing"], true);
        assert_eq!(back["centre"]["future"], 1);
        assert_eq!(back["colourMode"], "fade");
    }

    #[test]
    fn contrast_rules() {
        assert!((contrast("#000000", "#FFFFFF") - 21.0).abs() < 0.01);
        assert!(enough_contrast(&Design::default()));
        let pale = Design {
            fg: "#DDDDDD".into(),
            ..Design::default()
        };
        assert!(!enough_contrast(&pale));
    }

    #[test]
    fn something_in_the_middle_forces_high() {
        let mut d = Design::default();
        assert_eq!(ecc_for(&d, 25), Ecc::Medium);
        d.centre.kind = "picture".into();
        assert_eq!(ecc_for(&d, 25), Ecc::High);
    }

    #[test]
    fn every_shape_draws() {
        let s = squares(Format::Qr, "https://plentysoftware.org", Ecc::High).unwrap();
        for dots in ["square", "rounded", "round", "diamond", "bars"] {
            for corners in ["square", "rounded", "round", "leaf"] {
                let d = Design {
                    dots: dots.into(),
                    corners: corners.into(),
                    colour_mode: "corners".into(),
                    caption: "Scan me & <go>".into(),
                    frame: "label".into(),
                    ..Design::default()
                };
                let page = svg(
                    &s,
                    true,
                    &d,
                    Some(&Art::Icon(
                        "<svg viewBox=\"0 0 24 24\"><path d=\"M1 1\"/></svg>".into(),
                    )),
                    512,
                );
                assert!(page.ends_with("</svg>") && page.contains("&amp; &lt;go&gt;"));
            }
        }
        let bars = squares(Format::Ean13, "930000000000", Ecc::Medium).unwrap();
        assert!(svg(&bars, false, &Design::default(), None, 600).contains("<rect"));
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
    }

    #[cfg(feature = "pixels")]
    #[test]
    fn designs_scan_back() {
        let cases = [
            (Format::Qr, "https://plentysoftware.org"),
            (Format::DataMatrix, "Hello"),
            (Format::Aztec, "Hello"),
            (Format::Pdf417, "Hello"),
            (Format::Ean13, "9300000000002"),
            (Format::Code128, "TUB-0001"),
        ];
        for (f, t) in cases {
            let s = squares(f, t, Ecc::Medium).unwrap();
            assert!(
                scans_back(&s, f.two_d(), &Design::default(), None, t),
                "{f:?}"
            );
        }
        let s = squares(Format::Qr, "https://plentysoftware.org", Ecc::High).unwrap();
        for dots in ["rounded", "round"] {
            let d = Design {
                dots: dots.into(),
                corners: "rounded".into(),
                colour_mode: "fade".into(),
                fg: "#000000".into(),
                fg2: "#311B92".into(),
                ..Design::default()
            };
            assert!(
                scans_back(&s, true, &d, None, "https://plentysoftware.org"),
                "{dots}"
            );
        }
        let pale = Design {
            fg: "#EEEEEE".into(),
            ..Design::default()
        };
        assert!(!scans_back(
            &s,
            true,
            &pale,
            None,
            "https://plentysoftware.org"
        ));
    }
}
