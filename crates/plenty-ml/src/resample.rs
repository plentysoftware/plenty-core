//! Making a picture smaller the way Pillow does (its `Image.resize` with `BOX` or `BILINEAR`, on 8-bit RGB), so a
//! model trained on pictures framed by Pillow sees the same pixels on the phone. Our own code, written from how
//! Pillow's resampling works: a filter stretched by the shrink factor, its weights summed to one, turned into whole
//! numbers with 22 bits after the point, a pass across then a pass down, each rounded and held to 0–255.
//!
//! ```
//! use plenty_ml::resample::{resize, Filter};
//! use plenty_ml::Rgb;
//! // four pixels across, two grey levels, made two across: each pair averaged
//! let px = Rgb { width: 4, height: 1, data: vec![0, 0, 0, 100, 100, 100, 200, 200, 200, 255, 255, 255] };
//! let half = resize(&px, 2, 1, Filter::Box);
//! assert_eq!(half.data, vec![50, 50, 50, 228, 228, 228]);
//! ```

use crate::Rgb;

/// The two filters the models here need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Each output pixel the plain average of the input pixels it covers (Pillow's `BOX`, "area average").
    Box,
    /// A triangle, stretched when shrinking (Pillow's `BILINEAR`).
    Bilinear,
}

impl Filter {
    fn support(self) -> f64 {
        match self {
            Filter::Box => 0.5,
            Filter::Bilinear => 1.0,
        }
    }

    fn weight(self, x: f64) -> f64 {
        match self {
            Filter::Box => {
                if x > -0.5 && x <= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Filter::Bilinear => {
                let x = x.abs();
                if x < 1.0 {
                    1.0 - x
                } else {
                    0.0
                }
            }
        }
    }
}

/// Bits after the point in the whole-number weights (32 − 8 − 2, as Pillow's 8-bit path).
const PRECISION: u32 = 22;

/// For each output position: the first input it reads, and its weights (whole numbers, 22 bits after the point).
struct Weights {
    first: Vec<usize>,
    taps: Vec<Vec<i64>>,
}

fn weights(in_size: usize, out_size: usize, filter: Filter) -> Weights {
    let scale = in_size as f64 / out_size as f64;
    let stretch = scale.max(1.0);
    let support = filter.support() * stretch;
    let mut first = Vec::with_capacity(out_size);
    let mut taps = Vec::with_capacity(out_size);
    for o in 0..out_size {
        let centre = (o as f64 + 0.5) * scale;
        // rounded as Pillow rounds: half up, then cut toward zero
        let lo = ((centre - support + 0.5) as i64).max(0);
        let hi = ((centre + support + 0.5) as i64).min(in_size as i64);
        let count = (hi - lo).max(0);
        let raw: Vec<f64> = (0..count)
            .map(|x| filter.weight(((x + lo) as f64 - centre + 0.5) / stretch))
            .collect();
        let total: f64 = raw.iter().sum();
        let one = f64::from(1u32 << PRECISION);
        let whole: Vec<i64> = raw
            .iter()
            .map(|w| {
                let w = if total != 0.0 { w / total } else { *w };
                if w < 0.0 {
                    (-0.5 + w * one) as i64
                } else {
                    (0.5 + w * one) as i64
                }
            })
            .collect();
        first.push(lo as usize);
        taps.push(whole);
    }
    Weights { first, taps }
}

fn clip(sum: i64) -> u8 {
    (sum >> PRECISION).clamp(0, 255) as u8
}

/// `picture` made `width` × `height` with `filter`, exactly as Pillow 12 makes it. A side that doesn't change isn't
/// passed over (as Pillow). An empty picture or an empty size gives an empty picture.
pub fn resize(picture: &Rgb, width: u32, height: u32, filter: Filter) -> Rgb {
    let (iw, ih) = (picture.width as usize, picture.height as usize);
    let (ow, oh) = (width as usize, height as usize);
    if iw == 0 || ih == 0 || ow == 0 || oh == 0 || picture.data.len() != iw * ih * 3 {
        return Rgb {
            width: 0,
            height: 0,
            data: Vec::new(),
        };
    }
    let half = 1i64 << (PRECISION - 1);
    // across
    let across = if ow != iw {
        let w = weights(iw, ow, filter);
        let mut out = vec![0u8; ow * ih * 3];
        for y in 0..ih {
            let row = picture
                .data
                .get(y * iw * 3..(y + 1) * iw * 3)
                .unwrap_or(&[]);
            for (x, (first, taps)) in w.first.iter().zip(&w.taps).enumerate() {
                let mut sum = [half; 3];
                for (t, k) in taps.iter().enumerate() {
                    let at = (first + t) * 3;
                    if let Some(px) = row.get(at..at + 3) {
                        for (s, v) in sum.iter_mut().zip(px) {
                            *s += i64::from(*v) * k;
                        }
                    }
                }
                let at = (y * ow + x) * 3;
                if let Some(dst) = out.get_mut(at..at + 3) {
                    for (d, s) in dst.iter_mut().zip(sum) {
                        *d = clip(s);
                    }
                }
            }
        }
        Rgb {
            width,
            height: picture.height,
            data: out,
        }
    } else {
        picture.clone()
    };
    if oh == ih {
        return across;
    }
    // down
    let w = weights(ih, oh, filter);
    let stride = ow * 3;
    let mut out = vec![0u8; ow * oh * 3];
    for (y, (first, taps)) in w.first.iter().zip(&w.taps).enumerate() {
        for x in 0..ow {
            let mut sum = [half; 3];
            for (t, k) in taps.iter().enumerate() {
                let at = (first + t) * stride + x * 3;
                if let Some(px) = across.data.get(at..at + 3) {
                    for (s, v) in sum.iter_mut().zip(px) {
                        *s += i64::from(*v) * k;
                    }
                }
            }
            let at = y * stride + x * 3;
            if let Some(dst) = out.get_mut(at..at + 3) {
                for (d, s) in dst.iter_mut().zip(sum) {
                    *d = clip(s);
                }
            }
        }
    }
    Rgb {
        width,
        height,
        data: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(width: u32, height: u32, f: impl Fn(u32, u32) -> u8) -> Rgb {
        let mut data = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let v = f(x, y);
                data.extend([v, v, v]);
            }
        }
        Rgb {
            width,
            height,
            data,
        }
    }

    #[test]
    fn a_flat_picture_stays_flat() {
        let p = grey(17, 9, |_, _| 77);
        for f in [Filter::Box, Filter::Bilinear] {
            let r = resize(&p, 5, 3, f);
            assert!(r.data.iter().all(|v| *v == 77), "{f:?}");
        }
    }

    #[test]
    fn box_averages_whole_blocks() {
        // 4×4 to 2×2: each output the average of a 2×2 block (rounded half up)
        let p = grey(4, 4, |x, y| {
            [[0u8, 10, 100, 101], [20, 30, 102, 103]][(y % 2) as usize][x as usize]
        });
        let r = resize(&p, 2, 2, Filter::Box);
        assert_eq!(r.data[0], 15); // (0+10+20+30)/4
        assert_eq!(r.data[3], 102); // (100+101+102+103)/4 = 101.5, rounded
    }

    #[test]
    fn the_same_size_is_a_copy() {
        let p = grey(3, 2, |x, y| (x * 40 + y * 7) as u8);
        assert_eq!(resize(&p, 3, 2, Filter::Bilinear), p);
    }

    #[test]
    fn bilinear_matches_pillow() {
        // Pillow 12.3: Image.new("L", (6, 1)) with 0, 50, 100, 150, 200, 250 resized to (4, 1), BILINEAR, gives
        // 19, 89, 161, 231 (the triangle stretched 1.5 times, weights rounded to 22 bits)
        let p = grey(6, 1, |x, _| (x * 50) as u8);
        let r = resize(&p, 4, 1, Filter::Bilinear);
        let got: Vec<u8> = r.data.chunks(3).map(|c| c[0]).collect();
        assert_eq!(got, vec![19, 89, 161, 231]);
    }

    #[test]
    fn nothing_in_nothing_out() {
        let p = Rgb {
            width: 2,
            height: 2,
            data: vec![1, 2, 3],
        };
        assert_eq!(resize(&p, 1, 1, Filter::Box).width, 0);
        assert_eq!(resize(&grey(2, 2, |_, _| 0), 0, 1, Filter::Box).width, 0);
    }
}
