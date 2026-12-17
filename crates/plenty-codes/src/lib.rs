//! Reading QR codes and barcodes (Plenty Core, branch `camera-core`; Plenty Camera handover §11): in a live frame
//! from the camera ([`find_luma`], the shell's grey frames, quick) and in a picture ([`find_argb`], a photo or a
//! screenshot, thorough). `rxing` (Apache-2.0), a pure-Rust port of ZXing, reads every format the Kotlin apps'
//! zxing-cpp read except Micro QR and rMQR, which rxing doesn't have.
//!
//! Outside input never crashes: a picture that doesn't add up finds nothing.
//!
//! ```
//! assert!(plenty_codes::find_luma(&[255; 16], 4, 4).is_none());
//! assert!(plenty_codes::find_argb(&[0], 2, 2).is_empty());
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

pub mod content;
pub mod draw;
pub mod gs1;
pub mod labels;
pub mod link;
pub mod make;
pub mod ndef;
pub mod reader;

use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

use rxing::common::{GlobalHistogramBinarizer, HybridBinarizer};
use rxing::multi::{GenericMultipleBarcodeReader, MultipleBarcodeReader};
use rxing::{
    BarcodeFormat, Binarizer, BinaryBitmap, DecodeHints, Luma8LuminanceSource, LuminanceSource,
    MultiFormatReader, Reader,
};

/// A code that was read.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Code {
    /// ZXing's name for the format (`QR_CODE`, `EAN_13`, `CODE_128`, `PDF_417`, `AZTEC`, `DATA_MATRIX`...), as
    /// `plenty_shell::scan::Scanned` and the Kotlin apps spell it.
    pub format: String,
    /// The code's text, exactly as read.
    pub text: String,
}

/// Every format read, by ZXing's name.
pub const FORMATS: [&str; 13] = [
    "QR_CODE",
    "EAN_13",
    "EAN_8",
    "UPC_A",
    "UPC_E",
    "CODE_128",
    "CODE_39",
    "CODE_93",
    "ITF",
    "CODABAR",
    "DATA_MATRIX",
    "PDF_417",
    "AZTEC",
];

fn rx_format(format: &str) -> Option<BarcodeFormat> {
    Some(match format {
        "QR_CODE" => BarcodeFormat::QR_CODE,
        "EAN_13" => BarcodeFormat::EAN_13,
        "EAN_8" => BarcodeFormat::EAN_8,
        "UPC_A" => BarcodeFormat::UPC_A,
        "UPC_E" => BarcodeFormat::UPC_E,
        "CODE_128" => BarcodeFormat::CODE_128,
        "CODE_39" => BarcodeFormat::CODE_39,
        "CODE_93" => BarcodeFormat::CODE_93,
        "ITF" => BarcodeFormat::ITF,
        "CODABAR" => BarcodeFormat::CODABAR,
        "DATA_MATRIX" => BarcodeFormat::DATA_MATRIX,
        "PDF_417" => BarcodeFormat::PDF_417,
        "AZTEC" => BarcodeFormat::AZTEC,
        _ => return None,
    })
}

fn our_format(f: &BarcodeFormat) -> Option<&'static str> {
    FORMATS
        .iter()
        .copied()
        .find(|k| rx_format(k).as_ref() == Some(f))
}

fn hints(harder: bool) -> DecodeHints {
    DecodeHints {
        TryHarder: Some(harder),
        PossibleFormats: Some(
            FORMATS
                .iter()
                .filter_map(|k| rx_format(k))
                .collect::<HashSet<_>>(),
        ),
        ..DecodeHints::default()
    }
}

/// Whether a format is a 2D code.
pub fn two_d(format: &str) -> bool {
    matches!(format, "QR_CODE" | "PDF_417" | "AZTEC" | "DATA_MATRIX")
}

fn source(luma: &[u8], w: usize, h: usize, inverted: bool) -> Option<Luma8LuminanceSource> {
    let (w, h) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let mut s = Luma8LuminanceSource::new(luma.to_vec(), w, h).ok()?;
    if inverted {
        s.invert();
    }
    Some(s)
}

fn one<B: Binarizer>(bitmap: &mut BinaryBitmap<B>, hints: &DecodeHints) -> Option<Code> {
    let found = catch_unwind(AssertUnwindSafe(|| {
        MultiFormatReader::default().decode_with_hints(bitmap, hints)
    }));
    match found {
        Ok(Ok(r)) if !r.getText().is_empty() => Some(Code {
            format: our_format(r.getBarcodeFormat())?.to_string(),
            text: r.getText().to_string(),
        }),
        _ => None,
    }
}

fn many<B: Binarizer>(bitmap: &mut BinaryBitmap<B>, hints: &DecodeHints) -> Vec<Code> {
    let mut reader = GenericMultipleBarcodeReader::new(MultiFormatReader::default());
    let found = catch_unwind(AssertUnwindSafe(|| {
        reader.decode_multiple_with_hints(bitmap, hints)
    }));
    match found {
        Ok(Ok(results)) => results
            .iter()
            .filter(|r| !r.getText().is_empty())
            .filter_map(|r| {
                Some(Code {
                    format: our_format(r.getBarcodeFormat())?.to_string(),
                    text: r.getText().to_string(),
                })
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The first code in a live grey frame (`luma`: one byte a pixel, row by row), quickly: one way of telling dark
/// from light, then the frame turned light-on-dark. Meant for a few frames a second at up to about 1280 × 720.
pub fn find_luma(luma: &[u8], width: usize, height: usize) -> Option<Code> {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(luma.len()) {
        return None;
    }
    let h = hints(false);
    for inverted in [false, true] {
        let s = source(luma, width, height, inverted)?;
        if let Some(c) = one(&mut BinaryBitmap::new(HybridBinarizer::new(s)), &h) {
            return Some(c);
        }
    }
    None
}

/// Every code in a picture (`pixels`: ARGB, row by row), thoroughly, as Plenty Wallet reads pictures: both ways of
/// telling dark from light, then the picture turned light-on-dark; each code once, 2D codes first, then the longest.
pub fn find_argb(pixels: &[u32], width: usize, height: usize) -> Vec<Code> {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(pixels.len()) {
        return Vec::new();
    }
    // ZXing's grey: green counted twice
    let luma: Vec<u8> = pixels
        .iter()
        .map(|p| {
            let (r, g, b) = ((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
            u8::try_from((r + 2 * g + b) / 4).unwrap_or(0)
        })
        .collect();
    let h = hints(true);
    for inverted in [false, true] {
        for global in [false, true] {
            let Some(s) = source(&luma, width, height, inverted) else {
                return Vec::new();
            };
            let found = if global {
                many(&mut BinaryBitmap::new(GlobalHistogramBinarizer::new(s)), &h)
            } else {
                many(&mut BinaryBitmap::new(HybridBinarizer::new(s)), &h)
            };
            if !found.is_empty() {
                let mut seen = HashSet::new();
                let mut out: Vec<Code> = found
                    .into_iter()
                    .filter(|f| seen.insert(f.clone()))
                    .collect();
                out.sort_by(|a, b| {
                    two_d(&b.format)
                        .cmp(&two_d(&a.format))
                        .then(b.text.chars().count().cmp(&a.text.chars().count()))
                });
                return out;
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use rxing::{MultiFormatWriter, Writer};

    /// A code drawn black on white with a quiet border, `scale` pixels a module, as grey.
    fn drawn(format: BarcodeFormat, text: &str, w: i32, h: i32) -> (Vec<u8>, usize, usize) {
        let m = MultiFormatWriter.encode(text, &format, w, h).unwrap();
        let (mw, mh) = (m.getWidth() as usize, m.getHeight() as usize);
        let pad = 20;
        let (fw, fh) = (mw + pad * 2, mh + pad * 2);
        let mut px = vec![255u8; fw * fh];
        for y in 0..mh {
            for x in 0..mw {
                if m.get(x as u32, y as u32) {
                    px[(y + pad) * fw + x + pad] = 0;
                }
            }
        }
        (px, fw, fh)
    }

    #[test]
    fn reads_frames_and_pictures() {
        for (f, name, text, w, h) in [
            (
                BarcodeFormat::QR_CODE,
                "QR_CODE",
                "https://plentysoftware.org",
                200,
                200,
            ),
            (BarcodeFormat::EAN_13, "EAN_13", "9300601234561", 300, 100),
            (BarcodeFormat::CODE_128, "CODE_128", "PLENTY-42", 300, 100),
            (BarcodeFormat::DATA_MATRIX, "DATA_MATRIX", "hello", 120, 120),
            (BarcodeFormat::AZTEC, "AZTEC", "ticket 7", 150, 150),
            (BarcodeFormat::PDF_417, "PDF_417", "M1SMITH/JANE", 300, 120),
        ] {
            let (luma, fw, fh) = drawn(f, text, w, h);
            let c = find_luma(&luma, fw, fh).unwrap_or_else(|| panic!("{name} not read"));
            assert_eq!((c.format.as_str(), c.text.as_str()), (name, text));
            // the same as a picture, and light on dark
            let argb: Vec<u32> = luma
                .iter()
                .map(|v| 0xFF00_0000 | (u32::from(255 - v) * 0x0001_0101))
                .collect();
            let found = find_argb(&argb, fw, fh);
            assert_eq!(found[0].text, text, "{name}");
        }
    }

    #[test]
    fn nonsense_finds_nothing() {
        assert_eq!(find_luma(&[0; 10], 3, 3), None);
        assert_eq!(find_luma(&vec![128; 64 * 64], 64, 64), None);
        assert!(find_argb(&[], 0, 0).is_empty());
        assert!(two_d("AZTEC") && !two_d("EAN_8"));
    }
}
