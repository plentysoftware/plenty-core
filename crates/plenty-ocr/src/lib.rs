//! Reading text in pictures, on the phone (Standard §4.4, "`ocrs` (pure Rust), in Plenty Core's `ocr` piece"):
//! one piece for Plenty Budget's receipts, Plenty Recipes and Plenty Camera.
//!
//! - **The models** are `ocrs`'s English text detection and recognition models (ONNX), never kept in a repo: an
//!   app's build fetches them ([`MODELS`], `tools/ocr-models.sh`) and checks each against its pinned SHA-256, and
//!   [`TextReader::new`] checks them again before using them, so a changed or damaged file is refused.
//! - **The picture** is made ready the way receipts need ([`prepare`]): grey, the contrast stretched (thermal paper
//!   is pale), no bigger than [`MAX_SIDE`]. Turning it upright by its EXIF is the picture piece's (`plenty-ui`).
//! - **The lines** come back in reading order. [`Layout::Rows`] keeps a receipt's whole row together (an item's
//!   name and its price far to the right are one line, as the receipt reader needs); [`Layout::Blocks`] is
//!   `ocrs`'s own layout, for pages with columns (recipes, documents).
//!
//! Nothing read is ever logged: receipts hold shop numbers and card digits. Reading is slow (a second or more on
//! a phone): call it off the screen's thread.
//!
//! ```
//! let (w, h, grey) = plenty_ocr::prepare(&[200, 200, 200, 255, 90, 90, 90, 255], 2, 1);
//! assert_eq!((w, h), (2, 1));
//! assert!(grey[0] > grey[1]);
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

use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};
use rten_imageproc::RotatedRect;
use sha2::{Digest, Sha256};

#[cfg(feature = "scan")]
mod scan_hook;
#[cfg(feature = "scan")]
pub use scan_hook::ScanReader;

/// One model file: its name in the app's assets, where the build fetches it, its size and its SHA-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// The file's name.
    pub name: &'static str,
    /// Where it comes from (`ocrs`'s own models, robertknight/ocrs-models). The models are CC BY-SA 4.0 (trained
    /// on Google Research's HierText dataset, whose licence they inherit; the repo's code is MIT or Apache-2.0): an
    /// app that ships them credits "Ocrs models (https://github.com/robertknight/ocrs-models), trained on the
    /// HierText dataset by Google Research. Licensed under CC BY-SA 4.0."
    pub url: &'static str,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256, lower-case hex.
    pub sha256: &'static str,
}

/// The text detection model.
pub const DETECTION: ModelFile = ModelFile {
    name: "text-detection.onnx",
    url: "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx",
    size: 2_499_479,
    sha256: "a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe",
};

/// The text recognition model.
pub const RECOGNITION: ModelFile = ModelFile {
    name: "text-recognition.onnx",
    url: "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx",
    size: 9_713_177,
    sha256: "86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5",
};

/// Both models.
pub const MODELS: [ModelFile; 2] = [DETECTION, RECOGNITION];

/// The longest side a picture is read at (bigger is slower and reads no better).
pub const MAX_SIDE: u32 = 2400;

/// Something that stopped a reading, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A model file is missing, damaged or not the one pinned.
    Model,
    /// The picture is empty or the wrong size.
    Picture,
    /// The reader failed on this picture.
    Reading,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Problem::Model => {
                "The text reader is missing or damaged in this copy of the app. Install it again."
            }
            Problem::Picture => "That picture couldn't be read.",
            Problem::Reading => {
                "No text could be read in that picture. Try again with better light."
            }
        })
    }
}

impl std::error::Error for Problem {}

/// Whether `bytes` are the pinned model file `m`.
pub fn is_pinned(m: &ModelFile, bytes: &[u8]) -> bool {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    u64::try_from(bytes.len()).ok() == Some(m.size) && hex == m.sha256
}

/// How lines are put together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// One column of whole rows, top to bottom (receipts).
    Rows,
    /// `ocrs`'s own reading order, with columns (recipes, documents).
    Blocks,
}

/// The reader, with its models loaded (keep one; loading takes a moment).
pub struct TextReader {
    engine: OcrEngine,
}

impl std::fmt::Debug for TextReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TextReader")
    }
}

impl TextReader {
    /// The reader from the two model files' bytes, each checked against its pin.
    pub fn new(detection: Vec<u8>, recognition: Vec<u8>) -> Result<TextReader, Problem> {
        if !is_pinned(&DETECTION, &detection) || !is_pinned(&RECOGNITION, &recognition) {
            return Err(Problem::Model);
        }
        Self::unchecked(detection, recognition)
    }

    fn unchecked(detection: Vec<u8>, recognition: Vec<u8>) -> Result<TextReader, Problem> {
        let d = rten::Model::load(detection).map_err(|_| Problem::Model)?;
        let r = rten::Model::load(recognition).map_err(|_| Problem::Model)?;
        let engine = OcrEngine::new(OcrEngineParams {
            detection_model: Some(d),
            recognition_model: Some(r),
            ..Default::default()
        })
        .map_err(|_| Problem::Model)?;
        Ok(TextReader { engine })
    }

    /// The reader from a folder holding the two files (tests and tools).
    pub fn from_folder(dir: &std::path::Path) -> Result<TextReader, Problem> {
        let read = |m: &ModelFile| std::fs::read(dir.join(m.name)).map_err(|_| Problem::Model);
        Self::new(read(&DETECTION)?, read(&RECOGNITION)?)
    }

    /// Reads an RGBA picture (`width × height × 4` bytes): its lines, top to bottom, one per line of the result.
    pub fn read_rgba(
        &self,
        rgba: &[u8],
        width: u32,
        height: u32,
        layout: Layout,
    ) -> Result<String, Problem> {
        let (w, h, grey) = prepare(rgba, width, height);
        self.read_grey(&grey, w, h, layout)
    }

    /// Reads a grey picture made by [`prepare`].
    pub fn read_grey(
        &self,
        grey: &[u8],
        width: u32,
        height: u32,
        layout: Layout,
    ) -> Result<String, Problem> {
        Ok(self
            .find_grey(grey, width, height, layout)?
            .lines
            .into_iter()
            .map(|l| l.text)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Reads an RGBA picture as [`TextReader::read_rgba`] does, keeping where each line is (Plenty Core 0.35.2, the
    /// scanner frame's outlines: `plenty_ui::viewfinder`). The places are in the picture as read, which
    /// [`prepare`] may have made smaller: [`Found`] says its size.
    pub fn find_rgba(
        &self,
        rgba: &[u8],
        width: u32,
        height: u32,
        layout: Layout,
    ) -> Result<Found, Problem> {
        let (w, h, grey) = prepare(rgba, width, height);
        self.find_grey(&grey, w, h, layout)
    }

    /// Reads a grey picture made by [`prepare`], keeping where each line is.
    pub fn find_grey(
        &self,
        grey: &[u8],
        width: u32,
        height: u32,
        layout: Layout,
    ) -> Result<Found, Problem> {
        if width == 0
            || height == 0
            || u64::try_from(grey.len()).ok() != Some(u64::from(width) * u64::from(height))
        {
            return Err(Problem::Picture);
        }
        let src = ImageSource::from_bytes(grey, (width, height)).map_err(|_| Problem::Picture)?;
        let input = self
            .engine
            .prepare_input(src)
            .map_err(|_| Problem::Picture)?;
        let words = self
            .engine
            .detect_words(&input)
            .map_err(|_| Problem::Reading)?;
        let lines = match layout {
            Layout::Rows => rows(&words),
            Layout::Blocks => self.engine.find_text_lines(&input, &words),
        };
        let text = self
            .engine
            .recognize_text(&input, &lines)
            .map_err(|_| Problem::Reading)?;
        let found = text
            .into_iter()
            .flatten()
            .filter_map(|l| {
                let words = l.to_string().trim().to_string();
                if words.is_empty() {
                    return None;
                }
                let r = l.bounding_rect();
                let at = |v: i32| u32::try_from(v.max(0)).unwrap_or(0);
                Some(FoundLine {
                    text: words,
                    left: at(r.left()),
                    top: at(r.top()),
                    width: at(r.width()),
                    height: at(r.height()),
                })
            })
            .collect();
        Ok(Found {
            width,
            height,
            lines: found,
        })
    }
}

/// What [`TextReader::find_rgba`] read: the lines, each with where it is, in a picture `width` × `height` (the
/// picture as read: [`prepare`] makes a big one smaller).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The read picture's width.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// The lines, in reading order.
    pub lines: Vec<FoundLine>,
}

/// One line read, and where: its box in the read picture's pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundLine {
    /// The words.
    pub text: String,
    /// From the left edge.
    pub left: u32,
    /// From the top.
    pub top: u32,
    /// Wide.
    pub width: u32,
    /// High.
    pub height: u32,
}

/// A picture made ready for reading: grey (from RGBA), no bigger than [`MAX_SIDE`], and its contrast stretched so
/// the darkest ink is black and the paper white (the darkest and lightest 1% are ignored, so a speck doesn't set
/// them). Gives the size and the grey bytes.
pub fn prepare(rgba: &[u8], width: u32, height: u32) -> (u32, u32, Vec<u8>) {
    let n = usize::try_from(u64::from(width) * u64::from(height)).unwrap_or(0);
    if n == 0 || rgba.len() < n * 4 {
        return (0, 0, Vec::new());
    }
    let grey: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .take(n)
        .map(|[r, g, b, _]| {
            // the eye's weights, in whole numbers (299, 587, 114 per thousand)
            let v = (u32::from(*r) * 299 + u32::from(*g) * 587 + u32::from(*b) * 114 + 500) / 1000;
            u8::try_from(v).unwrap_or(255)
        })
        .collect();
    let (w, h, small) = shrink(&grey, width, height, MAX_SIDE);
    (w, h, stretch(&small))
}

/// Made smaller (by averaging boxes) so the longest side is at most `max`.
fn shrink(grey: &[u8], width: u32, height: u32, max: u32) -> (u32, u32, Vec<u8>) {
    let long = width.max(height);
    if long <= max || max == 0 {
        return (width, height, grey.to_vec());
    }
    let w = u32::try_from(u64::from(width) * u64::from(max) / u64::from(long))
        .unwrap_or(1)
        .max(1);
    let h = u32::try_from(u64::from(height) * u64::from(max) / u64::from(long))
        .unwrap_or(1)
        .max(1);
    let mut out = Vec::with_capacity(usize::try_from(u64::from(w) * u64::from(h)).unwrap_or(0));
    for y in 0..h {
        let y0 = u64::from(y) * u64::from(height) / u64::from(h);
        let y1 = (u64::from(y + 1) * u64::from(height) / u64::from(h)).max(y0 + 1);
        for x in 0..w {
            let x0 = u64::from(x) * u64::from(width) / u64::from(w);
            let x1 = (u64::from(x + 1) * u64::from(width) / u64::from(w)).max(x0 + 1);
            let (mut sum, mut count) = (0u64, 0u64);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let i = usize::try_from(yy * u64::from(width) + xx).unwrap_or(usize::MAX);
                    if let Some(v) = grey.get(i) {
                        sum += u64::from(*v);
                        count += 1;
                    }
                }
            }
            out.push(u8::try_from(sum / count.max(1)).unwrap_or(255));
        }
    }
    (w, h, out)
}

/// The contrast stretched between the 1st and 99th percentiles.
fn stretch(grey: &[u8]) -> Vec<u8> {
    let mut hist = [0u64; 256];
    for v in grey {
        if let Some(c) = hist.get_mut(usize::from(*v)) {
            *c += 1;
        }
    }
    let total = u64::try_from(grey.len()).unwrap_or(0);
    let cut = total / 100;
    let (mut lo, mut hi) = (0usize, 255usize);
    let mut seen = 0;
    for (i, c) in hist.iter().enumerate() {
        seen += c;
        if seen > cut {
            lo = i;
            break;
        }
    }
    seen = 0;
    for (i, c) in hist.iter().enumerate().rev() {
        seen += c;
        if seen > cut {
            hi = i;
            break;
        }
    }
    if hi <= lo + 16 {
        // a nearly flat picture: leave it as it is
        return grey.to_vec();
    }
    let (lo, span) = (lo as u32, (hi - lo) as u32);
    grey.iter()
        .map(|v| {
            u8::try_from((u32::from(*v).saturating_sub(lo) * 255 / span).min(255)).unwrap_or(255)
        })
        .collect()
}

/// A word's slope (radians, along its long side, held to ±45°) and its short side.
fn slope_and_height(r: &RotatedRect) -> (f32, f32) {
    let [a, b, _, d] = r.corners();
    let e1 = (b.x - a.x, b.y - a.y);
    let e2 = (d.x - a.x, d.y - a.y);
    let l1 = e1.0.hypot(e1.1);
    let l2 = e2.0.hypot(e2.1);
    let (long, short) = if l1 >= l2 { (e1, l2) } else { (e2, l1) };
    let mut t = long.1.atan2(long.0);
    let quarter = std::f32::consts::FRAC_PI_2;
    while t > quarter / 2.0 {
        t -= quarter * 2.0;
    }
    while t < -quarter / 2.0 {
        t += quarter * 2.0;
    }
    (t.clamp(-quarter / 2.0, quarter / 2.0), short.max(1.0))
}

/// A row being gathered: its middle across the slope, its height, its words with where they are along it.
type Row = (f32, f32, Vec<(f32, RotatedRect)>);

/// Words grouped into whole rows, top to bottom, each row left to right (receipts are one column, with wide gaps
/// before prices). The page's slope is the words' middle slope, so a crooked photo's rows stay whole: a word joins
/// a row when its middle, measured across the slope, is within half a word's height of the row's.
pub fn rows(words: &[RotatedRect]) -> Vec<Vec<RotatedRect>> {
    let mut slopes: Vec<f32> = words
        .iter()
        .filter(|w| w.width().max(w.height()) > 1.5 * w.width().min(w.height()))
        .map(|w| slope_and_height(w).0)
        .collect();
    slopes.sort_by(f32::total_cmp);
    let t = slopes.get(slopes.len() / 2).copied().unwrap_or(0.0);
    let (sin, cos) = t.sin_cos();
    // across (y) and along (x) the page's slope
    let placed: Vec<(f32, f32, f32, RotatedRect)> = words
        .iter()
        .map(|w| {
            let c = w.center();
            (
                c.y * cos - c.x * sin,
                c.x * cos + c.y * sin,
                slope_and_height(w).1,
                *w,
            )
        })
        .collect();
    let mut sorted: Vec<&(f32, f32, f32, RotatedRect)> = placed.iter().collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    // each row: its middle across, its height, its words (with where they are along)
    let mut out: Vec<Row> = Vec::new();
    for (across, along, h, w) in sorted {
        let joined = out
            .iter_mut()
            .rev()
            .take(3)
            .find(|(mid, rh, _)| (across - *mid).abs() < 0.65 * rh.max(*h));
        match joined {
            Some((mid, rh, row)) => {
                let n = row.len() as f32;
                *mid = (*mid * n + across) / (n + 1.0);
                *rh = rh.max(*h);
                row.push((*along, *w));
            }
            None => out.push((*across, *h, vec![(*along, *w)])),
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter()
        .map(|(_, _, mut row)| {
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            row.into_iter().map(|(_, w)| w).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rten_imageproc::{PointF, Vec2};

    fn word(x: f32, y: f32, w: f32, h: f32) -> RotatedRect {
        RotatedRect::new(PointF::from_yx(y, x), Vec2::from_yx(-1.0, 0.0), w, h)
    }

    #[test]
    fn a_row_keeps_its_price() {
        // "MILK 2L ........ 3.40" then "BREAD ...... 2.80", the price a little lower (a crooked photo)
        let words = vec![
            word(500.0, 103.0, 60.0, 20.0),
            word(40.0, 100.0, 50.0, 20.0),
            word(100.0, 100.0, 30.0, 20.0),
            word(45.0, 140.0, 60.0, 20.0),
            word(498.0, 142.0, 60.0, 20.0),
        ];
        let r = rows(&words);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].len(), 3);
        assert!(r[0][0].center().x < r[0][1].center().x && r[0][1].center().x < r[0][2].center().x);
        assert_eq!(r[1].len(), 2);
    }

    #[test]
    fn a_crooked_photo_keeps_its_rows() {
        // the page turned 2°: across 500 px the price sits 17 px higher than its name, nearly a line's gap
        let up = Vec2::from_yx(-(2f32.to_radians().cos()), -(2f32.to_radians().sin()));
        let at =
            |x: f32, y: f32| RotatedRect::new(PointF::from_yx(y - x * 0.035, x), up, 80.0, 20.0);
        let words = vec![
            at(40.0, 100.0),
            at(520.0, 100.0),
            at(40.0, 128.0),
            at(520.0, 128.0),
            at(40.0, 156.0),
            at(520.0, 156.0),
        ];
        let r = rows(&words);
        assert_eq!(r.len(), 3, "{r:?}");
        assert!(r.iter().all(|row| row.len() == 2));
    }

    #[test]
    fn pale_paper_is_stretched_and_big_pictures_shrink() {
        // pale thermal print: ink at 150, paper at 210
        let mut rgba = Vec::new();
        for i in 0..400u32 {
            let v = if i % 10 == 0 { 150 } else { 210 };
            rgba.extend_from_slice(&[v, v, v, 255]);
        }
        let (w, h, g) = prepare(&rgba, 20, 20);
        assert_eq!((w, h), (20, 20));
        assert_eq!(*g.iter().min().unwrap(), 0);
        assert_eq!(*g.iter().max().unwrap(), 255);
        let big = vec![128u8; 5000 * 4 * 10];
        let (w, h, g) = prepare(&big, 5000, 10);
        assert_eq!((w, h, g.len()), (MAX_SIDE, 4, (MAX_SIDE * 4) as usize));
        assert_eq!(prepare(&[], 0, 0).0, 0);
    }

    #[test]
    fn only_the_pinned_models_load() {
        assert!(!is_pinned(&DETECTION, b"not a model"));
        assert_eq!(
            TextReader::new(vec![1, 2], vec![3]).unwrap_err(),
            Problem::Model
        );
        assert_eq!(
            Problem::Model.to_string(),
            "The text reader is missing or damaged in this copy of the app. Install it again."
        );
    }

    /// With the real models (set `PLENTY_OCR_MODELS` to their folder; CI fetches them): a drawn receipt reads.
    #[test]
    fn reads_a_receipt_when_the_models_are_here() {
        let Ok(dir) = std::env::var("PLENTY_OCR_MODELS") else {
            return;
        };
        let reader = TextReader::from_folder(std::path::Path::new(&dir)).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/receipts/woolworths-clean.jpg");
        let img = image::open(path).unwrap().to_rgba8();
        let text = reader
            .read_rgba(img.as_raw(), img.width(), img.height(), Layout::Rows)
            .unwrap();
        assert!(text.to_uppercase().contains("WOOLWORTHS"), "{text}");
        assert!(text.contains("3.40"), "{text}");
        // the same lines, each with where it is in the picture as read
        let found = reader
            .find_rgba(img.as_raw(), img.width(), img.height(), Layout::Rows)
            .unwrap();
        let joined: Vec<&str> = found.lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(joined.join("\n"), text);
        assert!(found.width <= MAX_SIDE && found.height <= MAX_SIDE);
        for l in &found.lines {
            assert!(l.width > 0 && l.height > 0, "{l:?}");
            assert!(l.left + l.width <= found.width + 2, "{l:?}");
            assert!(l.top + l.height <= found.height + 2, "{l:?}");
        }
    }
}
