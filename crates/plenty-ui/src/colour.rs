//! Picking a colour (the Kotlin `ColourDialog`): ready-made colours, a colour wheel (hue around, strength out from the
//! middle) with a brightness slider, and a colour code box. Colours are 0xRRGGBB.

/// Hue (0..360), saturation and value (0..1) to a colour.
///
/// ```
/// assert_eq!(plenty_ui::colour::from_hsv(0.0, 1.0, 1.0), 0xFF0000);
/// assert_eq!(plenty_ui::colour::from_hsv(120.0, 1.0, 1.0), 0x00FF00);
/// ```
pub fn from_hsv(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.0) / 60.0;
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let to = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (to(r) << 16) | (to(g) << 8) | to(b)
}

/// A colour to hue (0..360), saturation and value (0..1).
pub fn to_hsv(c: u32) -> (f32, f32, f32) {
    let (r, g, b) = (
        ((c >> 16) & 0xFF) as f32 / 255.0,
        ((c >> 8) & 0xFF) as f32 / 255.0,
        (c & 0xFF) as f32 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max == 0.0 { 0.0 } else { d / max }, max)
}

/// The colour code (`#2FBF71`).
pub fn to_hex(c: u32) -> String {
    format!("#{:06X}", c & 0xFFFFFF)
}

/// A colour code typed in (`#2FBF71`, `2fbf71`, `#FFF`), or `None`.
///
/// ```
/// assert_eq!(plenty_ui::colour::parse_hex("#2fbf71"), Some(0x2FBF71));
/// assert_eq!(plenty_ui::colour::parse_hex("#abc"), Some(0xAABBCC));
/// assert_eq!(plenty_ui::colour::parse_hex("green"), None);
/// ```
pub fn parse_hex(text: &str) -> Option<u32> {
    let t = text.trim().trim_start_matches('#');
    if !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match t.len() {
        6 => u32::from_str_radix(t, 16).ok(),
        3 => {
            let v = u32::from_str_radix(t, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 0xF, (v >> 4) & 0xF, v & 0xF);
            Some(((r * 17) << 16) | ((g * 17) << 8) | (b * 17))
        }
        _ => None,
    }
}

/// The wheel as RGBA pixels, `size` × `size`, at brightness `v` (outside the circle is clear).
pub fn wheel_rgba(size: u32, v: f32) -> Vec<u8> {
    let n = size as usize;
    let mut out = vec![0u8; n * n * 4];
    let r = size as f32 / 2.0;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let d = (dx * dx + dy * dy).sqrt();
            if d > r {
                continue;
            }
            let c = from_hsv(dy.atan2(dx).to_degrees(), d / r, v);
            let i = (y * n + x) * 4;
            if let Some(p) = out.get_mut(i..i + 4) {
                p.copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
            }
        }
    }
    out
}

/// The hue and saturation where a finger lands on a wheel `size` across, or `None` outside it.
pub fn pick(x: f32, y: f32, size: f32) -> Option<(f32, f32)> {
    let r = size / 2.0;
    let (dx, dy) = (x - r, y - r);
    let d = (dx * dx + dy * dy).sqrt();
    (d <= r * 1.02).then(|| {
        (
            dy.atan2(dx).to_degrees().rem_euclid(360.0),
            (d / r).min(1.0),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for c in [
            0x2FBF71u32,
            0x13233F,
            0xE3B341,
            0x000000,
            0xFFFFFF,
            0x8B6CF2,
        ] {
            let (h, s, v) = to_hsv(c);
            let back = from_hsv(h, s, v);
            for shift in [16, 8, 0] {
                let (a, b) = (
                    ((c >> shift) & 0xFF) as i32,
                    ((back >> shift) & 0xFF) as i32,
                );
                assert!((a - b).abs() <= 1, "{c:06x} came back as {back:06x}");
            }
        }
        assert_eq!(to_hex(0x2FBF71), "#2FBF71");
        assert_eq!(pick(50.0, 50.0, 100.0), Some((0.0, 0.0)));
        assert_eq!(pick(0.0, 0.0, 100.0), None);
        assert_eq!(wheel_rgba(10, 1.0).len(), 400);
    }
}
