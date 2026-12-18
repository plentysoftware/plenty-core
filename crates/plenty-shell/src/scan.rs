//! Scanning any barcode with the camera (docs/SHELL.md "Scanning and PDF pages"): `files::pick` with
//! [`crate::files::Pick::Barcode`] opens the same scanner as the QR codes (zxing-android-embedded 4.3.0, the Standard's
//! allowed scanner) with every format it reads, as Plenty Wallet 0.20.4 did, and answers the format and the text.
//! [`Scanned::from_answer`] reads that answer. Codes in pictures (a screenshot, a PDF page) are read in Rust by the
//! app, never here.

/// What the scanner read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scanned {
    /// ZXing's name for the format, as ZXing's `BarcodeFormat` spells it: `QR_CODE`, `EAN_13`, `CODE_128`,
    /// `PDF_417`, `AZTEC`, `DATA_MATRIX`, `CODE_39`, `CODE_93`, `EAN_8`, `UPC_A`, `UPC_E`, `ITF`, `CODABAR`, and
    /// the rarer `RSS_14`, `RSS_EXPANDED`, `MAXICODE`, `UPC_EAN_EXTENSION`.
    pub format: String,
    /// The code's text, exactly as read (a barcode's number, a ticket's whole code).
    pub text: String,
}

/// The longest format name kept (ZXing's longest is 17 characters).
const FORMAT_MAX: usize = 32;

impl Scanned {
    /// Reads the scanner's answer: the format on the first line, then the text (which may itself hold new lines).
    /// None when the person backed out, or the answer has no format or no text.
    ///
    /// ```
    /// use plenty_shell::scan::Scanned;
    /// let s = Scanned::from_answer(Some("EAN_13\n9300000000001")).unwrap();
    /// assert_eq!((s.format.as_str(), s.text.as_str()), ("EAN_13", "9300000000001"));
    /// assert_eq!(Scanned::from_answer(None), None);
    /// ```
    pub fn from_answer(answer: Option<&str>) -> Option<Scanned> {
        let (format, text) = answer?.split_once('\n')?;
        let plain = !format.is_empty()
            && format.len() <= FORMAT_MAX
            && format
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        (plain && !text.is_empty()).then(|| Scanned {
            format: format.to_string(),
            text: text.to_string(),
        })
    }

    /// Whether it's a 2D code (QR, PDF417, Aztec, Data Matrix, MaxiCode), which a ticket usually has.
    pub fn two_d(&self) -> bool {
        matches!(
            self.format.as_str(),
            "QR_CODE" | "PDF_417" | "AZTEC" | "DATA_MATRIX" | "MAXICODE"
        )
    }
}

/// What the join scanner ([`crate::files::Pick::Qr`]) answered (Plenty Core 0.33.0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Qr {
    /// The code's text, exactly as read.
    Read(String),
    /// The person backed out.
    Cancelled,
    /// The camera wasn't allowed (now, or for good).
    Refused,
    /// This device has no camera.
    NoCamera,
}

impl Qr {
    /// Reads the shell's answer: `read`, a new line and the text; `cancel`; `refused`; `nocamera`. Nothing, or
    /// anything else, is a back-out.
    ///
    /// ```
    /// use plenty_shell::scan::Qr;
    /// assert_eq!(Qr::from_answer(Some("read\nplentyconnect://join?x")), Qr::Read("plentyconnect://join?x".into()));
    /// assert_eq!(Qr::from_answer(Some("refused")), Qr::Refused);
    /// assert_eq!(Qr::from_answer(None), Qr::Cancelled);
    /// ```
    pub fn from_answer(answer: Option<&str>) -> Qr {
        match answer {
            Some("refused") => Qr::Refused,
            Some("nocamera") => Qr::NoCamera,
            Some(a) => match a.split_once('\n') {
                Some(("read", text)) if !text.is_empty() => Qr::Read(text.to_string()),
                _ => Qr::Cancelled,
            },
            None => Qr::Cancelled,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_join_scanner_answers_as_the_java_writes_them() {
        assert_eq!(
            Qr::from_answer(Some("read\nplentyconnect://join?s=a\nmore")),
            Qr::Read("plentyconnect://join?s=a\nmore".into())
        );
        assert_eq!(Qr::from_answer(Some("cancel")), Qr::Cancelled);
        assert_eq!(Qr::from_answer(Some("refused")), Qr::Refused);
        assert_eq!(Qr::from_answer(Some("nocamera")), Qr::NoCamera);
        assert_eq!(Qr::from_answer(Some("read\n")), Qr::Cancelled);
        assert_eq!(Qr::from_answer(Some("something else")), Qr::Cancelled);
        assert_eq!(Qr::from_answer(None), Qr::Cancelled);
    }

    #[test]
    fn answers_read_as_the_java_writes_them() {
        let s = Scanned::from_answer(Some("PDF_417\nM1SMITH/JANE\nE ABC123")).unwrap();
        assert_eq!(s.format, "PDF_417");
        assert_eq!(s.text, "M1SMITH/JANE\nE ABC123");
        assert!(s.two_d());
        let c = Scanned::from_answer(Some("CODE_128\n0042")).unwrap();
        assert!(!c.two_d());
        // backed out, nothing read, or something that isn't a format
        assert_eq!(Scanned::from_answer(None), None);
        assert_eq!(Scanned::from_answer(Some("")), None);
        assert_eq!(Scanned::from_answer(Some("QR_CODE\n")), None);
        assert_eq!(Scanned::from_answer(Some("\n123")), None);
        assert_eq!(Scanned::from_answer(Some("qr code\n123")), None);
        assert_eq!(Scanned::from_answer(Some("123")), None);
        let long = format!("{}\n1", "A".repeat(40));
        assert_eq!(Scanned::from_answer(Some(&long)), None);
    }
}
