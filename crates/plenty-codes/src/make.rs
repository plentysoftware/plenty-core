//! Making codes (Plenty Code Scanner handover §5.8 and §8 "Making"): what each of the 12 made formats takes, checked
//! as it's typed with plain words, the check digit added, and the code's squares (2D) or bars (1D) through rxing's
//! writers, with no margin (the drawing adds it).
//!
//! ```
//! use plenty_codes::make::{prepare, squares, Ecc, Format};
//! assert_eq!(prepare(Format::Ean13, "930000000000").unwrap(), "9300000000002");
//! let s = squares(Format::Qr, "hello", Ecc::Medium).unwrap();
//! assert_eq!((s.width, s.height), (21, 21));
//! ```

use rxing::{BarcodeFormat, EncodeHints, MultiFormatWriter, Writer};

use crate::gs1;

/// Every format Codes knows: 13 made and read, and MaxiCode and GS1 DataBar read only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// QR code.
    Qr,
    /// Data Matrix.
    DataMatrix,
    /// PDF 417.
    Pdf417,
    /// Aztec.
    Aztec,
    /// MaxiCode (read only).
    MaxiCode,
    /// EAN-13.
    Ean13,
    /// EAN-8.
    Ean8,
    /// UPC-A.
    UpcA,
    /// UPC-E.
    UpcE,
    /// Code 128.
    Code128,
    /// Code 39.
    Code39,
    /// Code 93.
    Code93,
    /// Codabar.
    Codabar,
    /// ITF (Interleaved 2 of 5).
    Itf,
    /// GS1 DataBar (read only).
    DataBar,
}

/// All 15, in Settings' order.
pub const ALL: [Format; 15] = [
    Format::Qr,
    Format::DataMatrix,
    Format::Pdf417,
    Format::Aztec,
    Format::MaxiCode,
    Format::Ean13,
    Format::Ean8,
    Format::UpcA,
    Format::UpcE,
    Format::Code128,
    Format::Code39,
    Format::Code93,
    Format::Codabar,
    Format::Itf,
    Format::DataBar,
];

impl Format {
    /// ZXing's name, as records keep it (`QR_CODE`, `EAN_13`; DataBar as `RSS_14`).
    pub fn key(self) -> &'static str {
        match self {
            Format::Qr => "QR_CODE",
            Format::DataMatrix => "DATA_MATRIX",
            Format::Pdf417 => "PDF_417",
            Format::Aztec => "AZTEC",
            Format::MaxiCode => "MAXICODE",
            Format::Ean13 => "EAN_13",
            Format::Ean8 => "EAN_8",
            Format::UpcA => "UPC_A",
            Format::UpcE => "UPC_E",
            Format::Code128 => "CODE_128",
            Format::Code39 => "CODE_39",
            Format::Code93 => "CODE_93",
            Format::Codabar => "CODABAR",
            Format::Itf => "ITF",
            Format::DataBar => "RSS_14",
        }
    }

    /// From ZXing's name (`RSS_EXPANDED` is DataBar too).
    pub fn from_key(k: &str) -> Option<Format> {
        if k == "RSS_EXPANDED" {
            return Some(Format::DataBar);
        }
        ALL.iter().copied().find(|f| f.key() == k)
    }

    /// The name people see ("QR code", "EAN-13", "PDF 417").
    pub fn name(self) -> &'static str {
        match self {
            Format::Qr => "QR code",
            Format::DataMatrix => "Data Matrix",
            Format::Pdf417 => "PDF 417",
            Format::Aztec => "Aztec",
            Format::MaxiCode => "MaxiCode",
            Format::Ean13 => "EAN-13",
            Format::Ean8 => "EAN-8",
            Format::UpcA => "UPC-A",
            Format::UpcE => "UPC-E",
            Format::Code128 => "Code 128",
            Format::Code39 => "Code 39",
            Format::Code93 => "Code 93",
            Format::Codabar => "Codabar",
            Format::Itf => "ITF",
            Format::DataBar => "GS1 DataBar",
        }
    }

    /// A 2D code (squares rather than bars).
    pub fn two_d(self) -> bool {
        matches!(
            self,
            Format::Qr | Format::DataMatrix | Format::Pdf417 | Format::Aztec | Format::MaxiCode
        )
    }

    /// Codes can make it.
    pub fn makeable(self) -> bool {
        !matches!(self, Format::MaxiCode | Format::DataBar)
    }

    pub(crate) fn rx(self) -> BarcodeFormat {
        match self {
            Format::Qr => BarcodeFormat::QR_CODE,
            Format::DataMatrix => BarcodeFormat::DATA_MATRIX,
            Format::Pdf417 => BarcodeFormat::PDF_417,
            Format::Aztec => BarcodeFormat::AZTEC,
            Format::MaxiCode => BarcodeFormat::MAXICODE,
            Format::Ean13 => BarcodeFormat::EAN_13,
            Format::Ean8 => BarcodeFormat::EAN_8,
            Format::UpcA => BarcodeFormat::UPC_A,
            Format::UpcE => BarcodeFormat::UPC_E,
            Format::Code128 => BarcodeFormat::CODE_128,
            Format::Code39 => BarcodeFormat::CODE_39,
            Format::Code93 => BarcodeFormat::CODE_93,
            Format::Codabar => BarcodeFormat::CODABAR,
            Format::Itf => BarcodeFormat::ITF,
            Format::DataBar => BarcodeFormat::RSS_14,
        }
    }
}

/// Error correction for QR codes (and Aztec's share).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Ecc {
    /// About 7% can be lost.
    Low,
    /// About 15% (the default).
    #[default]
    Medium,
    /// About 25%.
    Quartile,
    /// About 30% (forced when something sits in the middle).
    High,
}

impl Ecc {
    /// The record's word (`low`, `medium`, `quartile`, `high`).
    pub fn key(self) -> &'static str {
        match self {
            Ecc::Low => "low",
            Ecc::Medium => "medium",
            Ecc::Quartile => "quartile",
            Ecc::High => "high",
        }
    }

    /// From the record's word (Medium for anything else).
    pub fn from_key(k: &str) -> Ecc {
        match k {
            "low" => Ecc::Low,
            "quartile" => Ecc::Quartile,
            "high" => Ecc::High,
            _ => Ecc::Medium,
        }
    }
}

/// Why text can't be made into a code, in plain words for the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Nothing typed.
    Empty,
    /// "EAN-13 takes 12 or 13 digits".
    Length(&'static str),
    /// "EAN-13 takes digits only", "Code 39 takes A to Z, 0 to 9 and - . $ / + % and space".
    Characters(&'static str),
    /// "Check digit's wrong: it should be 5".
    CheckDigit(u8),
    /// "Too long for this kind of code".
    TooLong,
    /// Codes reads it but can't make it.
    ReadOnly,
}

impl Problem {
    /// The words for the form.
    pub fn words(&self) -> String {
        match self {
            Problem::Empty => "Type something to put in the code".into(),
            Problem::Length(w) | Problem::Characters(w) => (*w).into(),
            Problem::CheckDigit(d) => format!("Check digit's wrong: it should be {d}"),
            Problem::TooLong => {
                "Too long for this kind of code. Try a QR code, or less text".into()
            }
            Problem::ReadOnly => "Codes can read this kind of code but not make it".into(),
        }
    }
}

const C39: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-. $/+%";

fn gtin(
    text: &str,
    short: usize,
    words_len: &'static str,
    words_chars: &'static str,
) -> Result<String, Problem> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Problem::Characters(words_chars));
    }
    if text.len() == short {
        let d = gs1::check_digit(text).ok_or(Problem::Characters(words_chars))?;
        return Ok(format!("{text}{d}"));
    }
    if text.len() == short + 1 {
        if gs1::check_ok(text) {
            return Ok(text.to_string());
        }
        let d = gs1::check_digit(text.get(..short).unwrap_or("")).unwrap_or(0);
        return Err(Problem::CheckDigit(d));
    }
    Err(Problem::Length(words_len))
}

/// Checks typed text for a format and makes it ready: the check digit added for EAN, UPC; Code 39's letters made
/// capitals. The form shows [`Problem::words`] as it's typed.
pub fn prepare(format: Format, text: &str) -> Result<String, Problem> {
    if text.is_empty() {
        return Err(Problem::Empty);
    }
    let long = |n: usize| {
        if text.chars().count() > n {
            Err(Problem::TooLong)
        } else {
            Ok(())
        }
    };
    match format {
        Format::Ean13 => gtin(
            text,
            12,
            "EAN-13 takes 12 or 13 digits",
            "EAN-13 takes digits only",
        ),
        Format::Ean8 => gtin(
            text,
            7,
            "EAN-8 takes 7 or 8 digits",
            "EAN-8 takes digits only",
        ),
        Format::UpcA => gtin(
            text,
            11,
            "UPC-A takes 11 or 12 digits",
            "UPC-A takes digits only",
        ),
        Format::UpcE => {
            if !text.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Problem::Characters("UPC-E takes digits only"));
            }
            if !(text.len() == 7 || text.len() == 8) {
                return Err(Problem::Length(
                    "UPC-E takes 7 or 8 digits, starting with 0 or 1",
                ));
            }
            if !(text.starts_with('0') || text.starts_with('1')) {
                return Err(Problem::Characters(
                    "UPC-E takes 7 or 8 digits, starting with 0 or 1",
                ));
            }
            let upca = gs1::upce_to_upca(text.get(..7).unwrap_or(text))
                .ok_or(Problem::Characters("UPC-E takes digits only"))?;
            let check = upca.get(11..12).unwrap_or("0");
            if text.len() == 8 && text.get(7..8) != Some(check) {
                return Err(Problem::CheckDigit(check.parse().unwrap_or(0)));
            }
            Ok(format!("{}{check}", text.get(..7).unwrap_or(text)))
        }
        Format::Code39 | Format::Code93 => {
            let up = text.to_ascii_uppercase();
            if !up.chars().all(|c| C39.contains(c)) {
                return Err(Problem::Characters(if format == Format::Code39 {
                    "Code 39 takes A to Z, 0 to 9 and - . $ / + % and space"
                } else {
                    "Code 93 takes A to Z, 0 to 9 and - . $ / + % and space"
                }));
            }
            long(80)?;
            Ok(up)
        }
        Format::Code128 => {
            if !text.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
                return Err(Problem::Characters(
                    "Code 128 takes letters, digits and signs on a keyboard (no accents)",
                ));
            }
            long(80)?;
            Ok(text.to_string())
        }
        Format::Codabar => {
            let up = text.to_ascii_uppercase();
            let body = up
                .strip_prefix(['A', 'B', 'C', 'D'])
                .and_then(|b| b.strip_suffix(['A', 'B', 'C', 'D']))
                .unwrap_or(&up);
            if body.is_empty()
                || !body
                    .chars()
                    .all(|c| c.is_ascii_digit() || "-$:/.+".contains(c))
            {
                return Err(Problem::Characters("Codabar takes 0 to 9 and - $ : / . +"));
            }
            long(60)?;
            Ok(if body.len() == up.len() {
                format!("A{up}A")
            } else {
                up
            })
        }
        Format::Itf => {
            if !text.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Problem::Characters("ITF takes digits only"));
            }
            if !text.len().is_multiple_of(2) {
                return Err(Problem::Length("ITF takes an even number of digits"));
            }
            long(80)?;
            Ok(text.to_string())
        }
        Format::Qr | Format::DataMatrix | Format::Pdf417 | Format::Aztec => Ok(text.to_string()),
        Format::MaxiCode | Format::DataBar => Err(Problem::ReadOnly),
    }
}

/// A code's squares (2D) or bars (1D, `height` 1), row by row, true is dark, no margin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Squares {
    /// Across.
    pub width: usize,
    /// Down (1 for bars).
    pub height: usize,
    /// `width × height` cells.
    pub dark: Vec<bool>,
}

impl Squares {
    /// Whether the cell at (x, y) is dark (false outside).
    pub fn get(&self, x: usize, y: usize) -> bool {
        x < self.width && self.dark.get(y * self.width + x).copied().unwrap_or(false)
    }
}

/// The code's squares or bars for already-[`prepare`]d text.
pub fn squares(format: Format, text: &str, ecc: Ecc) -> Result<Squares, Problem> {
    let ready = prepare(format, text)?;
    let mut hints = EncodeHints {
        Margin: Some("0".into()),
        ..EncodeHints::default()
    };
    match format {
        Format::Qr => {
            hints.ErrorCorrection = Some(
                match ecc {
                    Ecc::Low => "L",
                    Ecc::Medium => "M",
                    Ecc::Quartile => "Q",
                    Ecc::High => "H",
                }
                .into(),
            );
            hints.CharacterSet = (!ready.is_ascii()).then(|| "UTF-8".to_string());
        }
        Format::Aztec => {
            hints.ErrorCorrection = Some(
                match ecc {
                    Ecc::Low => "10",
                    Ecc::Medium => "23",
                    Ecc::Quartile => "36",
                    Ecc::High => "50",
                }
                .into(),
            );
            hints.CharacterSet = (!ready.is_ascii()).then(|| "UTF-8".to_string());
        }
        Format::Pdf417 => {
            hints.ErrorCorrection = Some("2".into());
            hints.CharacterSet = (!ready.is_ascii()).then(|| "UTF-8".to_string());
        }
        _ => {}
    }
    let rx = format.rx();
    let matrix = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        MultiFormatWriter.encode_with_hints(&ready, &rx, 0, 0, &hints)
    }))
    .map_err(|_| Problem::TooLong)?
    .map_err(|_| Problem::TooLong)?;
    let (w, h) = (matrix.getWidth() as usize, matrix.getHeight() as usize);
    let rows = if format.two_d() { h } else { 1 };
    let mut dark = Vec::with_capacity(w * rows);
    for y in 0..rows {
        for x in 0..w {
            dark.push(matrix.get(x as u32, y as u32));
        }
    }
    if w == 0 || dark.iter().all(|d| !d) {
        return Err(Problem::TooLong);
    }
    Ok(Squares {
        width: w,
        height: rows,
        dark,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_digits_are_added_and_checked() {
        assert_eq!(
            prepare(Format::Ean13, "930000000000").unwrap(),
            "9300000000002"
        );
        assert_eq!(
            prepare(Format::Ean13, "9300000000001"),
            Err(Problem::CheckDigit(2))
        );
        assert_eq!(
            prepare(Format::Ean13, "93"),
            Err(Problem::Length("EAN-13 takes 12 or 13 digits"))
        );
        assert_eq!(
            prepare(Format::Ean13, "93a").unwrap_err().words(),
            "EAN-13 takes digits only"
        );
        assert_eq!(prepare(Format::Ean8, "9638507").unwrap(), "96385074");
        assert_eq!(
            prepare(Format::UpcA, "03600029145").unwrap(),
            "036000291452"
        );
        assert_eq!(prepare(Format::UpcE, "0123456").unwrap(), "01234565");
        assert_eq!(
            prepare(Format::UpcE, "01234560"),
            Err(Problem::CheckDigit(5))
        );
    }

    #[test]
    fn character_sets() {
        assert_eq!(prepare(Format::Code39, "tub-0001").unwrap(), "TUB-0001");
        assert!(prepare(Format::Code39, "a_b")
            .unwrap_err()
            .words()
            .starts_with("Code 39 takes A to Z"));
        assert_eq!(prepare(Format::Codabar, "1234").unwrap(), "A1234A");
        assert_eq!(prepare(Format::Codabar, "B12C").unwrap(), "B12C");
        assert!(prepare(Format::Itf, "123").is_err());
        assert!(prepare(Format::Code128, "café").is_err());
        assert_eq!(prepare(Format::MaxiCode, "x"), Err(Problem::ReadOnly));
        assert_eq!(prepare(Format::Qr, ""), Err(Problem::Empty));
    }

    #[test]
    fn every_made_format_has_squares() {
        let samples = [
            (Format::Qr, "https://plentysoftware.org"),
            (Format::DataMatrix, "Hello"),
            (Format::Pdf417, "Hello"),
            (Format::Aztec, "Hello"),
            (Format::Ean13, "930000000000"),
            (Format::Ean8, "9638507"),
            (Format::UpcA, "03600029145"),
            (Format::UpcE, "0123456"),
            (Format::Code128, "TUB-0001"),
            (Format::Code39, "TUB-0001"),
            (Format::Code93, "TUB-0001"),
            (Format::Codabar, "1234"),
            (Format::Itf, "123456"),
        ];
        for (f, t) in samples {
            let s = squares(f, t, Ecc::Medium).unwrap_or_else(|e| panic!("{f:?}: {e:?}"));
            assert!(s.width > 0 && s.dark.len() == s.width * s.height, "{f:?}");
            assert_eq!(s.height == 1, !f.two_d(), "{f:?}");
        }
        assert!(squares(Format::Qr, &"x".repeat(5000), Ecc::High).is_err());
        assert!(squares(Format::Qr, "Café ☕", Ecc::Low).is_ok());
    }

    #[test]
    fn keys_both_ways() {
        for f in ALL {
            assert_eq!(Format::from_key(f.key()), Some(f));
        }
        assert_eq!(Format::from_key("RSS_EXPANDED"), Some(Format::DataBar));
        assert_eq!(ALL.iter().filter(|f| f.makeable()).count(), 13);
        assert_eq!(Ecc::from_key("high"), Ecc::High);
    }
}
