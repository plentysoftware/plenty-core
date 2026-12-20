//! Pictures read in Rust (branch `wallet-core`): a photo of a card, a screenshot of a ticket, a pass's logo, decoded
//! from PNG, JPEG, WebP or a GIF's first frame with the `image` crate (0.25, MIT or Apache-2.0, pure Rust, only those formats; the same
//! crate Slint already brings into every app). Turned upright by its EXIF orientation when asked, made smaller to a
//! longest side, and handed over as ARGB pixels row by row: the same shape as `plenty_shell::pdf`'s pages, ready for
//! reading barcodes (Wallet's `barcode::find`) or for the screen ([`Picture::to_rgba`]). Saved again as JPEG or PNG.
//!
//! Outside input never crashes: a broken or huge file is a [`Problem`] in plain words. Phones' HEIC photos can't be
//! read (no pure-Rust reader); Android's picker and share sheet usually hand them over as JPEG.
//!
//! ```
//! use plenty_ui::picture::{decode, Picture, Read};
//! let red = Picture::from_argb(2, 1, vec![0xFFFF0000, 0xFF0000FF]).unwrap();
//! let png = red.to_png().unwrap();
//! let back = decode(&png, &Read::default()).unwrap();
//! assert_eq!(back, red);
//! ```

use image::{
    codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage, ImageDecoder, ImageFormat,
    ImageReader, Limits, RgbaImage,
};
use std::io::Cursor;

/// The widest or tallest picture read (a 200-megapixel phone photo is 16,320 wide).
pub const MAX_SIDE: u32 = 20_000;

/// The most memory one picture may take while it's read (256 MB).
pub const MAX_MEMORY: u64 = 256 * 1024 * 1024;

/// The formats read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// PNG (screenshots, pass images).
    Png,
    /// JPEG (photos).
    Jpeg,
    /// WebP (pictures shared from the web and messaging apps).
    Webp,
    /// GIF: its first frame (branch `warranty-core`, Warranty's viewer).
    Gif,
}

/// Why a picture couldn't be read or saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Not a PNG, JPEG, WebP or GIF picture.
    NotAPicture,
    /// Damaged, or cut short.
    Damaged,
    /// Too big to read on a phone.
    TooBig,
}

impl Problem {
    /// What to tell the person.
    pub fn words(self) -> &'static str {
        match self {
            Problem::NotAPicture => {
                "That isn't a picture Plenty can read (a PNG, JPEG, WebP or GIF)."
            }
            Problem::Damaged => "That picture is damaged, so it can't be read.",
            Problem::TooBig => "That picture is too big to read here.",
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.words())
    }
}

/// A picture: ARGB pixels (`0xAARRGGBB`), row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Wide, in pixels.
    pub width: u32,
    /// High, in pixels.
    pub height: u32,
    /// `width × height` pixels.
    pub pixels: Vec<u32>,
}

/// How to read a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Read {
    /// Made smaller (never larger) so its longest side is at most this; 0 keeps its size.
    pub max_side: u32,
    /// Turned upright by its EXIF orientation (a phone photo taken sideways).
    pub upright: bool,
}

impl Default for Read {
    /// Full size, upright.
    fn default() -> Self {
        Read {
            max_side: 0,
            upright: true,
        }
    }
}

/// Which of the formats read `bytes` is, by its first bytes; None for anything else.
///
/// ```
/// use plenty_ui::picture::{format_of, Format};
/// assert_eq!(format_of(b"\x89PNG\r\n\x1a\n...."), Some(Format::Png));
/// assert_eq!(format_of(b"%PDF-1.7"), None);
/// ```
pub fn format_of(bytes: &[u8]) -> Option<Format> {
    match image::guess_format(bytes).ok()? {
        ImageFormat::Png => Some(Format::Png),
        ImageFormat::Jpeg => Some(Format::Jpeg),
        ImageFormat::WebP => Some(Format::Webp),
        ImageFormat::Gif => Some(Format::Gif),
        _ => None,
    }
}

fn limits() -> Limits {
    let mut l = Limits::default();
    l.max_image_width = Some(MAX_SIDE);
    l.max_image_height = Some(MAX_SIDE);
    l.max_alloc = Some(MAX_MEMORY);
    l
}

fn reader(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, Problem> {
    let format = match format_of(bytes).ok_or(Problem::NotAPicture)? {
        Format::Png => ImageFormat::Png,
        Format::Jpeg => ImageFormat::Jpeg,
        Format::Webp => ImageFormat::WebP,
        Format::Gif => ImageFormat::Gif,
    };
    let mut r = ImageReader::with_format(Cursor::new(bytes), format);
    r.limits(limits());
    Ok(r)
}

fn problem(e: image::ImageError) -> Problem {
    match e {
        image::ImageError::Limits(_) => Problem::TooBig,
        image::ImageError::Unsupported(_) => Problem::NotAPicture,
        _ => Problem::Damaged,
    }
}

/// A picture's size (wide, high) without reading it all, as stored (before turning upright).
pub fn size_of(bytes: &[u8]) -> Result<(u32, u32), Problem> {
    reader(bytes)?.into_dimensions().map_err(problem)
}

/// The size a picture `width` by `height` is made for a longest side of `max_side` (0: as it is), never larger, as
/// Android's `createScaledBitmap` did it in the Kotlin apps (each side times the scale, rounded down, at least 1).
pub fn fitted(width: u32, height: u32, max_side: u32) -> (u32, u32) {
    let longest = width.max(height);
    if max_side == 0 || longest <= max_side {
        return (width, height);
    }
    let scale = f64::from(max_side) / f64::from(longest);
    let side = |s: u32| ((f64::from(s) * scale) as u32).max(1);
    (side(width), side(height))
}

/// Reads a PNG, JPEG, WebP or GIF (its first frame) picture.
pub fn decode(bytes: &[u8], how: &Read) -> Result<Picture, Problem> {
    let mut decoder = reader(bytes)?.into_decoder().map_err(problem)?;
    let orientation = if how.upright {
        decoder.orientation().ok()
    } else {
        None
    };
    let mut img = DynamicImage::from_decoder(decoder).map_err(problem)?;
    if let Some(o) = orientation {
        img.apply_orientation(o);
    }
    let (w, h) = fitted(img.width(), img.height(), how.max_side);
    if (w, h) != (img.width(), img.height()) {
        img = img.resize_exact(w, h, FilterType::Triangle);
    }
    Ok(Picture::from_rgba_image(&img.to_rgba8()))
}

impl Picture {
    /// A picture from ARGB pixels; None when there aren't `width × height` of them.
    pub fn from_argb(width: u32, height: u32, pixels: Vec<u32>) -> Option<Picture> {
        let n = usize::try_from(u64::from(width) * u64::from(height)).ok()?;
        (n == pixels.len()).then_some(Picture {
            width,
            height,
            pixels,
        })
    }

    fn from_rgba_image(img: &RgbaImage) -> Picture {
        Picture {
            width: img.width(),
            height: img.height(),
            pixels: img
                .pixels()
                .map(|p| {
                    let [r, g, b, a] = p.0;
                    u32::from_be_bytes([a, r, g, b])
                })
                .collect(),
        }
    }

    fn to_rgba_image(&self) -> Option<RgbaImage> {
        RgbaImage::from_raw(self.width, self.height, self.to_rgba())
    }

    /// The pixels as RGBA bytes, row by row (for the screen: Slint's `SharedPixelBuffer`).
    pub fn to_rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|p| {
                let [a, r, g, b] = p.to_be_bytes();
                [r, g, b, a]
            })
            .collect()
    }

    /// The same picture made smaller so its longest side is at most `max_side` ([`fitted`]).
    pub fn fitted(&self, max_side: u32) -> Picture {
        let (w, h) = fitted(self.width, self.height, max_side);
        if (w, h) == (self.width, self.height) {
            return self.clone();
        }
        match self.to_rgba_image() {
            Some(img) => {
                Picture::from_rgba_image(&image::imageops::resize(&img, w, h, FilterType::Triangle))
            }
            None => self.clone(),
        }
    }

    /// Saved as JPEG at `quality` (1 to 100; the Kotlin Wallet kept photos at 85 and PDF pages at 82), on white
    /// where it's see-through.
    pub fn to_jpeg(&self, quality: u8) -> Result<Vec<u8>, Problem> {
        let rgb: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|p| {
                let [a, r, g, b] = p.to_be_bytes();
                let on_white = |c: u8| {
                    let (c, a) = (u32::from(c), u32::from(a));
                    u8::try_from((c * a + 255 * (255 - a) + 127) / 255).unwrap_or(255)
                };
                [on_white(r), on_white(g), on_white(b)]
            })
            .collect();
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100))
            .encode(
                &rgb,
                self.width,
                self.height,
                image::ExtendedColorType::Rgb8,
            )
            .map_err(problem)?;
        Ok(out)
    }

    /// Saved as PNG, exactly.
    pub fn to_png(&self) -> Result<Vec<u8>, Problem> {
        let img = self.to_rgba_image().ok_or(Problem::Damaged)?;
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).map_err(problem)?;
        Ok(out.into_inner())
    }
}

/// One step of a pinch (Plenty Core 0.34.0, plan 2.7: Find's map, Code Scanner's and Camera's zoom jumped): the
/// change from the last update to this one, kept between 0.9 and 1.1, so a finger landing or lifting never jumps the
/// zoom. `ZoomPicture` does the same in Slint; a map or a camera preview multiplies its zoom by it.
///
/// ```
/// assert_eq!(plenty_ui::picture::pinch_step(1.0, 1.05), 1.05);
/// assert_eq!(plenty_ui::picture::pinch_step(1.0, 3.0), 1.1);
/// ```
pub fn pinch_step(last: f32, now: f32) -> f32 {
    if !(last.is_finite() && now.is_finite() && last > 0.0 && now > 0.0) {
        return 1.0;
    }
    (now / last).clamp(0.9, 1.1)
}

/// Where a picture `pic_w` × `pic_h` is drawn whole in a box `box_w` × `box_h` at its own shape (`ZoomPicture`'s
/// default fit, plan 2.8): its left, top, width and height in the box.
pub fn contained(box_w: f32, box_h: f32, pic_w: f32, pic_h: f32) -> (f32, f32, f32, f32) {
    if !(box_w > 0.0 && box_h > 0.0 && pic_w > 0.0 && pic_h > 0.0) {
        return (0.0, 0.0, box_w.max(0.0), box_h.max(0.0));
    }
    let k = (box_w / pic_w).min(box_h / pic_h);
    let (w, h) = (pic_w * k, pic_h * k);
    ((box_w - w) / 2.0, (box_h - h) / 2.0, w, h)
}

#[cfg(test)]
mod fit_and_pinch {
    use super::*;

    #[test]
    fn a_pinch_never_jumps() {
        assert_eq!(pinch_step(1.0, 1.05), 1.05);
        assert_eq!(pinch_step(2.0, 0.5), 0.9);
        assert_eq!(pinch_step(1.0, 9.0), 1.1);
        assert_eq!(pinch_step(0.0, 1.0), 1.0);
        assert_eq!(pinch_step(1.0, f32::NAN), 1.0);
    }

    #[test]
    fn a_picture_keeps_its_shape_in_any_box() {
        // a tall picture in a wide box: as tall as the box, centred across
        let (x, y, w, h) = contained(400.0, 200.0, 100.0, 200.0);
        assert_eq!((x, y, w, h), (150.0, 0.0, 100.0, 200.0));
        // a card photo (85.6 × 54 mm) in a square box
        let (_, y, w, h) = contained(300.0, 300.0, 856.0, 540.0);
        assert!(((w / h) - 856.0 / 540.0).abs() / (856.0 / 540.0) < 0.01);
        assert!(y > 0.0);
        assert_eq!(contained(0.0, 10.0, 5.0, 5.0), (0.0, 0.0, 0.0, 10.0));
    }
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

    fn checks(w: u32, h: u32) -> Picture {
        let px = (0..w * h)
            .map(|i| {
                if (i % w + i / w).is_multiple_of(2) {
                    0xFF00_0000
                } else {
                    0xFFFF_FFFF
                }
            })
            .collect();
        Picture::from_argb(w, h, px).unwrap()
    }

    #[test]
    fn png_both_ways_exactly() {
        let p =
            Picture::from_argb(3, 2, vec![0xFF112233, 0x80FF0000, 0, 1, 2, 0xFFFFFFFF]).unwrap();
        let back = decode(&p.to_png().unwrap(), &Read::default()).unwrap();
        assert_eq!(back, p);
        assert_eq!(format_of(&p.to_png().unwrap()), Some(Format::Png));
        assert_eq!(size_of(&p.to_png().unwrap()), Ok((3, 2)));
        // WebP (lossless, as the image crate writes it) reads back exactly too
        let mut webp = Cursor::new(Vec::new());
        p.to_rgba_image()
            .unwrap()
            .write_to(&mut webp, ImageFormat::WebP)
            .unwrap();
        let webp = webp.into_inner();
        assert_eq!(format_of(&webp), Some(Format::Webp));
        assert_eq!(decode(&webp, &Read::default()).unwrap(), p);
    }

    #[test]
    fn jpeg_both_ways_closely() {
        let p = Picture::from_argb(16, 16, vec![0xFF3366CC; 256]).unwrap();
        let jpeg = p.to_jpeg(90).unwrap();
        assert_eq!(format_of(&jpeg), Some(Format::Jpeg));
        let back = decode(&jpeg, &Read::default()).unwrap();
        assert_eq!((back.width, back.height), (16, 16));
        let [_, r, g, b] = back.pixels[100].to_be_bytes();
        assert!(r.abs_diff(0x33) < 6 && g.abs_diff(0x66) < 6 && b.abs_diff(0xCC) < 6);
        // see-through goes on white
        let clear = Picture::from_argb(8, 8, vec![0; 64]).unwrap();
        let w = decode(&clear.to_jpeg(90).unwrap(), &Read::default()).unwrap();
        assert!(w.pixels.iter().all(|p| p & 0xFF > 0xF0));
    }

    #[test]
    fn made_smaller_as_the_kotlin_did() {
        assert_eq!(fitted(4000, 3000, 1600), (1600, 1200));
        assert_eq!(fitted(3000, 4001, 1600), (1199, 1600));
        assert_eq!(fitted(100, 50, 1600), (100, 50));
        assert_eq!(fitted(100, 50, 0), (100, 50));
        assert_eq!(fitted(10_000, 1, 100), (100, 1));
        let big = checks(40, 20);
        let small = decode(
            &big.to_png().unwrap(),
            &Read {
                max_side: 10,
                upright: true,
            },
        )
        .unwrap();
        assert_eq!((small.width, small.height), (10, 5));
        assert_eq!(big.fitted(20).width, 20);
        assert_eq!(big.fitted(100), big);
    }

    #[test]
    fn exif_turns_a_photo_upright() {
        // a 2×1 JPEG with an EXIF block saying "turned 90° clockwise" (orientation 6)
        let wide = Picture::from_argb(32, 16, vec![0xFF808080; 512]).unwrap();
        let jpeg = wide.to_jpeg(90).unwrap();
        let exif: [u8; 34] = [
            0xFF, 0xE1, 0x00, 0x20, b'E', b'x', b'i', b'f', 0, 0, b'M', b'M', 0, 0x2A, 0, 0, 0, 8,
            0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0,
        ];
        let mut with = jpeg[..2].to_vec();
        with.extend_from_slice(&exif);
        with.extend_from_slice(&jpeg[2..]);
        let up = decode(&with, &Read::default()).unwrap();
        assert_eq!((up.width, up.height), (16, 32));
        let as_stored = decode(
            &with,
            &Read {
                max_side: 0,
                upright: false,
            },
        )
        .unwrap();
        assert_eq!((as_stored.width, as_stored.height), (32, 16));
    }

    #[test]
    fn outside_input_never_crashes() {
        assert_eq!(decode(b"", &Read::default()), Err(Problem::NotAPicture));
        assert_eq!(
            decode(b"%PDF-1.4 hello", &Read::default()),
            Err(Problem::NotAPicture)
        );
        let png = checks(30, 30).to_png().unwrap();
        assert_eq!(
            decode(&png[..png.len() / 2], &Read::default()),
            Err(Problem::Damaged)
        );
        let jpeg = checks(30, 30).to_jpeg(80).unwrap();
        assert!(decode(&jpeg[..40], &Read::default()).is_err());
        // a PNG claiming to be 100,000 pixels wide
        let mut huge = png.clone();
        huge[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        assert!(matches!(
            decode(&huge, &Read::default()),
            Err(Problem::TooBig | Problem::Damaged)
        ));
        assert!(Picture::from_argb(2, 2, vec![0; 3]).is_none());
        assert!(Problem::TooBig.words().contains("too big"));
    }
}
