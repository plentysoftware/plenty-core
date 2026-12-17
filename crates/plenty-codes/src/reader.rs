//! Reading with Plenty Code Scanner's choices (handover §7.2 and §8 "Reading"): which formats to look for,
//! light-on-dark codes, Look harder, a live frame cropped to the viewfinder, up to 20 codes in a picture with where
//! each one is (for the numbered boxes), and the two-frame rule for live scanning (a code counts only when two frames
//! in a row read it the same, which stops misreads of barcodes). [`crate::find_luma`] and [`crate::find_argb`] stay
//! as Camera and Wallet use them.
//!
//! ```
//! use plenty_codes::reader::{Agree, Options};
//! let o = Options::default();
//! assert_eq!(o.formats.len(), 15);
//! let mut a = Agree::default();
//! assert!(a.see(None).is_none());
//! ```

use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

use rxing::common::{GlobalHistogramBinarizer, HybridBinarizer};
use rxing::multi::{GenericMultipleBarcodeReader, MultipleBarcodeReader};
use rxing::{
    Binarizer, BinaryBitmap, DecodeHints, Luma8LuminanceSource, LuminanceSource, MultiFormatReader,
    Reader,
};

use crate::make::{Format, ALL};
use crate::Code;

/// The most codes kept from one picture.
pub const MAX_IN_PICTURE: usize = 20;

/// What to look for.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// The formats ticked (all 15 to start with).
    pub formats: Vec<Format>,
    /// Light-on-dark codes too.
    pub inverted: bool,
    /// Look harder (worn or tiny codes).
    pub harder: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            formats: ALL.to_vec(),
            inverted: true,
            harder: true,
        }
    }
}

/// A code found, and where: its corner or end points in the picture's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The code.
    pub code: Code,
    /// Points round it (2D: three or four corners; barcodes: the two ends).
    pub points: Vec<(f32, f32)>,
}

impl Found {
    /// The box round it: left, top, right, bottom (padded a little for barcodes, which give only a line).
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let first = self.points.first()?;
        let mut b = (first.0, first.1, first.0, first.1);
        for p in &self.points {
            b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
        }
        if b.3 - b.1 < (b.2 - b.0) * 0.2 {
            let pad = (b.2 - b.0) * 0.15;
            b.1 -= pad;
            b.3 += pad;
        }
        Some(b)
    }
}

fn hints(o: &Options, harder: bool) -> DecodeHints {
    let mut set: HashSet<_> = o.formats.iter().map(|f| f.rx()).collect();
    if o.formats.contains(&Format::DataBar) {
        set.insert(rxing::BarcodeFormat::RSS_EXPANDED);
    }
    DecodeHints {
        TryHarder: Some(harder),
        PossibleFormats: Some(set),
        ..DecodeHints::default()
    }
}

fn to_found(r: &rxing::RXingResult) -> Option<Found> {
    let name = format!("{:?}", r.getBarcodeFormat());
    let format = Format::from_key(&name)?;
    if r.getText().is_empty() {
        return None;
    }
    Some(Found {
        code: Code {
            format: format.key().to_string(),
            text: r.getText().to_string(),
        },
        points: r.getPoints().iter().map(|p| (p.x, p.y)).collect(),
    })
}

fn source(luma: &[u8], w: usize, h: usize, inverted: bool) -> Option<Luma8LuminanceSource> {
    let mut s = Luma8LuminanceSource::new(
        luma.to_vec(),
        u32::try_from(w).ok()?,
        u32::try_from(h).ok()?,
    )
    .ok()?;
    if inverted {
        s.invert();
    }
    Some(s)
}

fn one<B: Binarizer>(b: &mut BinaryBitmap<B>, h: &DecodeHints) -> Option<Found> {
    match catch_unwind(AssertUnwindSafe(|| {
        MultiFormatReader::default().decode_with_hints(b, h)
    })) {
        Ok(Ok(r)) => to_found(&r),
        _ => None,
    }
}

fn many<B: Binarizer>(b: &mut BinaryBitmap<B>, h: &DecodeHints) -> Vec<Found> {
    let mut reader = GenericMultipleBarcodeReader::new(MultiFormatReader::default());
    match catch_unwind(AssertUnwindSafe(|| reader.decode_multiple_with_hints(b, h))) {
        Ok(Ok(rs)) => rs.iter().filter_map(to_found).collect(),
        _ => Vec::new(),
    }
}

/// The part of a grey frame inside `crop` (left, top, width, height), clamped to the frame.
pub fn crop(
    luma: &[u8],
    width: usize,
    height: usize,
    c: (usize, usize, usize, usize),
) -> Option<(Vec<u8>, usize, usize)> {
    let (x, y) = (c.0.min(width), c.1.min(height));
    let (w, h) = (c.2.min(width - x), c.3.min(height - y));
    if w == 0 || h == 0 || width.checked_mul(height) != Some(luma.len()) {
        return None;
    }
    let mut out = Vec::with_capacity(w * h);
    for row in y..y + h {
        out.extend_from_slice(luma.get(row * width + x..row * width + x + w)?);
    }
    Some((out, w, h))
}

/// The first code in a live grey frame (one byte a pixel), quickly; points are in the frame's own pixels.
pub fn frame(luma: &[u8], width: usize, height: usize, o: &Options) -> Option<Found> {
    if width == 0
        || height == 0
        || width.checked_mul(height) != Some(luma.len())
        || o.formats.is_empty()
    {
        return None;
    }
    let h = hints(o, false);
    let ways: &[bool] = if o.inverted { &[false, true] } else { &[false] };
    for inverted in ways {
        if let Some(f) = one(
            &mut BinaryBitmap::new(HybridBinarizer::new(source(
                luma, width, height, *inverted,
            )?)),
            &h,
        ) {
            return Some(f);
        }
    }
    None
}

/// Every code in a picture (ARGB, row by row), up to [`MAX_IN_PICTURE`], each once, in reading order (top to
/// bottom, then left to right) so the numbers on the boxes read naturally.
pub fn picture(pixels: &[u32], width: usize, height: usize, o: &Options) -> Vec<Found> {
    if width == 0
        || height == 0
        || width.checked_mul(height) != Some(pixels.len())
        || o.formats.is_empty()
    {
        return Vec::new();
    }
    let luma: Vec<u8> = pixels
        .iter()
        .map(|p| {
            let (r, g, b) = ((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
            u8::try_from((r + 2 * g + b) / 4).unwrap_or(0)
        })
        .collect();
    let h = hints(o, o.harder);
    let ways: &[bool] = if o.inverted { &[false, true] } else { &[false] };
    let mut all: Vec<Found> = Vec::new();
    let mut seen = HashSet::new();
    for inverted in ways {
        for global in [false, true] {
            let Some(s) = source(&luma, width, height, *inverted) else {
                return Vec::new();
            };
            let found = if global {
                many(&mut BinaryBitmap::new(GlobalHistogramBinarizer::new(s)), &h)
            } else {
                many(&mut BinaryBitmap::new(HybridBinarizer::new(s)), &h)
            };
            for f in found {
                if seen.insert(f.code.clone()) {
                    all.push(f);
                }
            }
        }
        if !all.is_empty() {
            break;
        }
    }
    all.sort_by(|a, b| {
        let (ab, bb) = (
            a.bounds().unwrap_or_default(),
            b.bounds().unwrap_or_default(),
        );
        let row = |y: f32| (y / (height as f32 / 8.0)).floor() as i64;
        row(ab.1).cmp(&row(bb.1)).then(ab.0.total_cmp(&bb.0))
    });
    all.truncate(MAX_IN_PICTURE);
    all
}

/// The two-frame rule: feed each frame's read; a code comes out once two frames in a row read it the same.
#[derive(Debug, Clone, Default)]
pub struct Agree {
    last: Option<Code>,
}

impl Agree {
    /// What this frame read. Returns the code when the frame before read the same.
    pub fn see(&mut self, read: Option<&Code>) -> Option<Code> {
        let agreed = match (&self.last, read) {
            (Some(a), Some(b)) if a == b => Some(b.clone()),
            _ => None,
        };
        self.last = if agreed.is_some() {
            None
        } else {
            read.cloned()
        };
        agreed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::make::{squares, Ecc};

    fn drawn(f: Format, text: &str, cell: usize) -> (Vec<u8>, usize, usize) {
        let s = squares(f, text, Ecc::Medium).unwrap();
        let rows = if f.two_d() { s.height } else { 30 };
        let (w, h) = ((s.width + 8) * cell, (rows + 8) * cell);
        let mut luma = vec![255u8; w * h];
        for y in 0..rows * cell {
            for x in 0..s.width * cell {
                if s.get(x / cell, if f.two_d() { y / cell } else { 0 }) {
                    luma[(y + 4 * cell) * w + x + 4 * cell] = 0;
                }
            }
        }
        (luma, w, h)
    }

    #[test]
    fn frames_with_chosen_formats() {
        let (l, w, h) = drawn(Format::Qr, "hello", 4);
        assert_eq!(
            frame(&l, w, h, &Options::default()).unwrap().code.text,
            "hello"
        );
        let only_bars = Options {
            formats: vec![Format::Ean13],
            ..Options::default()
        };
        assert!(frame(&l, w, h, &only_bars).is_none());
        let inv: Vec<u8> = l.iter().map(|v| 255 - v).collect();
        assert!(frame(&inv, w, h, &Options::default()).is_some());
        let no_inv = Options {
            inverted: false,
            ..Options::default()
        };
        assert!(frame(&inv, w, h, &no_inv).is_none());
        let (c, cw, ch) = crop(&l, w, h, (0, 0, w, h)).unwrap();
        assert_eq!((c.len(), cw, ch), (l.len(), w, h));
    }

    #[test]
    fn pictures_find_codes_with_boxes() {
        let (l, w, h) = drawn(Format::Ean13, "9300000000002", 3);
        let argb: Vec<u32> = l
            .iter()
            .map(|&v| 0xff00_0000 | (u32::from(v) * 0x01_0101))
            .collect();
        let found = picture(&argb, w, h, &Options::default());
        assert_eq!(found[0].code.format, "EAN_13");
        assert!(found[0].bounds().is_some());
        assert!(picture(&[0], 2, 2, &Options::default()).is_empty());
    }

    #[test]
    fn two_frames_must_agree() {
        let a = Code {
            format: "EAN_13".into(),
            text: "1".into(),
        };
        let b = Code {
            format: "EAN_13".into(),
            text: "7".into(),
        };
        let mut g = Agree::default();
        assert_eq!(g.see(Some(&a)), None);
        assert_eq!(g.see(Some(&b)), None);
        assert_eq!(g.see(Some(&b)), Some(b.clone()));
        assert_eq!(g.see(Some(&b)), None);
        assert_eq!(g.see(None), None);
    }
}
