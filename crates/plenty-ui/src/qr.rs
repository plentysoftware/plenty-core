//! QR codes for Move, pairing and Send once: the code as squares, and as pixels for the screen (dark on light,
//! with the quiet border scanners need, whatever the theme).

use qrcode::{Color, EcLevel, QrCode};

/// The code's squares (true is dark), `size` × `size`, with a 4-square quiet border. `None` if the text won't fit.
/// Since Plenty Core 0.34.8 the code mends a quarter of itself where the text allows (error correction Q, else M as
/// before), so the sharing app's logo in its middle never stops a phone reading it.
///
/// ```
/// let (size, squares) = plenty_ui::qr::squares("plentysend://v1?h=192.168.1.9:4000").unwrap();
/// assert_eq!(squares.len(), size * size);
/// ```
pub fn squares(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::Q)
        .or_else(|_| QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M))
        .ok()?;
    let inner = code.width();
    let colours = code.to_colors();
    let size = inner + 8;
    let mut out = vec![false; size * size];
    for y in 0..inner {
        for x in 0..inner {
            if colours.get(y * inner + x) == Some(&Color::Dark) {
                if let Some(cell) = out.get_mut((y + 4) * size + x + 4) {
                    *cell = true;
                }
            }
        }
    }
    Some((size, out))
}

/// The code as RGBA pixels, each square `scale` pixels: (width, height, bytes).
pub fn rgba(text: &str, scale: usize) -> Option<(u32, u32, Vec<u8>)> {
    let (size, sq) = squares(text)?;
    let scale = scale.max(1);
    let px = size * scale;
    let mut out = vec![255u8; px * px * 4];
    for y in 0..px {
        for x in 0..px {
            if sq.get((y / scale) * size + x / scale) == Some(&true) {
                let i = (y * px + x) * 4;
                if let Some(p) = out.get_mut(i..i + 3) {
                    p.copy_from_slice(&[0, 0, 0]);
                }
            }
        }
    }
    let side = u32::try_from(px).ok()?;
    Some((side, side, out))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_code_has_its_finder_squares_and_border() {
        let (size, sq) = squares("plentypair://v1?h=192.168.1.20:4567&s=AAAA").unwrap();
        // the quiet border is light
        assert!(!sq[0] && !sq[size * 4 - 1]);
        // the top-left finder starts dark at (4, 4)
        assert!(sq[4 * size + 4]);
        let (w, h, px) = rgba("x", 3).unwrap();
        assert_eq!((w * h * 4) as usize, px.len());
    }

    /// The code as the QrCode piece draws it (Plenty Core 0.34.8): the code `piece - 16` px wide inside a `piece` px
    /// card, and the sharing app's logo on a white square `min(56, piece / 5)` px wide in the middle; ARGB pixels.
    fn with_logo(text: &str, piece: usize) -> (usize, Vec<u32>) {
        let (size, _) = squares(text).unwrap();
        // whole pixels per square, at least 2, as close to the piece's size as they go
        let scale = ((piece - 16) / size).max(2);
        let (w, _, px) = rgba(text, scale).unwrap();
        let w = w as usize;
        let mut argb: Vec<u32> = px
            .chunks(4)
            .map(|p| {
                0xFF00_0000 | (u32::from(p[0]) << 16) | (u32::from(p[1]) << 8) | u32::from(p[2])
            })
            .collect();
        // the logo's share of the code, as on screen: its side over the code's drawn width
        let logo = (56.0f64).min(piece as f64 / 5.0) / (piece - 16) as f64;
        let side = (logo * w as f64).ceil() as usize;
        let start = (w - side) / 2;
        for y in start..start + side {
            for x in start..start + side {
                // the logo: the white square with a dark mark across most of it
                let mark = x > start + side / 8 && x < start + side * 7 / 8 && (y - start) % 6 < 3;
                argb[y * w + x] = if mark { 0xFF22_2222 } else { 0xFFFF_FFFF };
            }
        }
        (w, argb)
    }

    #[test]
    fn codes_with_the_logo_still_read() {
        let vcard = concat!(
            "BEGIN:VCARD\nVERSION:3.0\nFN:Ann Example\n",
            "TEL:+61255500100\nEMAIL:ann@example.org\nEND:VCARD"
        );
        let long = format!(
            "https://connect.example.org/join?invite={}&name=Example%20Family&from=plenty-sample",
            "Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z".repeat(4)
        );
        let texts = [
            "plentyjoin://v1?h=connect.example.org:4000&k=AAAABBBBCCCCDDDDEEEEFFFF0000",
            vcard,
            long.as_str(),
        ];
        let o = plenty_codes::reader::Options::default();
        for text in texts {
            // the smallest the piece is drawn (the share pop-up's 120 px on a short screen), its usual 260 px, and
            // the largest, 440 px
            for piece in [120, 160, 260, 440] {
                let (w, argb) = with_logo(text, piece);
                let found = plenty_codes::reader::picture(&argb, w, w, &o);
                assert!(
                    found.iter().any(|f| f.code.text == text),
                    "{piece}px with the logo: read {:?}, not {text}",
                    found
                        .iter()
                        .map(|f| f.code.text.as_str())
                        .collect::<Vec<_>>()
                );
            }
        }
    }
}
