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
}
