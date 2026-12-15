//! Small picture models on the phone (branch `plants-core`; Plenty Plants handover §2 and §11, the family review's
//! "ML: one piece in Plenty Core"): first Plenty Plants' plant identifier (the Iris 9 classifier, CC BY 4.0), later
//! anything else that looks at a photo and answers with scores (Plenty Camera's palm, for one).
//!
//! - **The runtime** is `rten` 0.28 (MIT or Apache-2.0, pure Rust), the one `plenty-ocr` already brings, loading
//!   ONNX files as they are (float16 weights become float32 as they load).
//! - **The model file** is never kept in a repo: an app's build fetches (and if needed converts) it, and
//!   [`Classifier::new`] checks its SHA-256 against the pin in the app ([`ModelFile`]) before using it.
//! - **The framing** is the model's own ([`Framing`]): the largest centred square, area-averaged down to a size,
//!   a bilinear resize, then the middle cropped, with Pillow's filters matched byte for byte ([`resample`]), because
//!   a model sees the pixels it was trained on only when the filters are the same.
//! - **Several photos** of one thing are each run and their scores averaged ([`Classifier::scores`]); [`top`] picks
//!   the best few.
//!
//! Running a model is slow (a fraction of a second to a second on a phone): call it off the screen's thread. Nothing
//! about a photo is logged.
//!
//! ```
//! use plenty_ml::{top, Framing, Rgb};
//! let photo = Rgb { width: 4, height: 2, data: vec![9; 4 * 2 * 3] };
//! let f = Framing { shrink_to: 0, resize_to: 2, crop_to: 2, scale: 1.0 };
//! assert_eq!(f.tensor(&photo).len(), 2 * 2 * 3);
//! assert_eq!(top(&[0.1, 0.7, 0.2], 2, 0.0), vec![(1, 0.7), (2, 0.2)]);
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

pub mod resample;

use rten_tensor::NdTensor;
use sha2::{Digest, Sha256};

use resample::{resize, Filter};

/// A picture as 8-bit RGB, row by row (`width × height × 3` bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgb {
    /// Wide, in pixels.
    pub width: u32,
    /// High, in pixels.
    pub height: u32,
    /// Red, green, blue for each pixel.
    pub data: Vec<u8>,
}

impl Rgb {
    /// From ARGB pixels (`0xAARRGGBB`, as Plenty UI's `picture::Picture` and the shell's PDF pages hand them over);
    /// None when the sizes don't match.
    ///
    /// ```
    /// let p = plenty_ml::Rgb::from_argb(1, 1, &[0xFF102030]).unwrap();
    /// assert_eq!(p.data, vec![0x10, 0x20, 0x30]);
    /// ```
    pub fn from_argb(width: u32, height: u32, pixels: &[u32]) -> Option<Rgb> {
        if pixels.len() != (width as usize).checked_mul(height as usize)? {
            return None;
        }
        let mut data = Vec::with_capacity(pixels.len() * 3);
        for p in pixels {
            data.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        Some(Rgb {
            width,
            height,
            data,
        })
    }

    /// The part from (`left`, `top`), `width` × `height` (cut to what's there).
    pub fn crop(&self, left: u32, top: u32, width: u32, height: u32) -> Rgb {
        let width = width.min(self.width.saturating_sub(left));
        let height = height.min(self.height.saturating_sub(top));
        let mut data = Vec::with_capacity(width as usize * height as usize * 3);
        for y in top..top + height {
            let start = ((y as usize) * self.width as usize + left as usize) * 3;
            if let Some(row) = self.data.get(start..start + width as usize * 3) {
                data.extend_from_slice(row);
            }
        }
        Rgb {
            width,
            height,
            data,
        }
    }

    /// The largest centred square (Pillow's `crop` of `((w − s) / 2, (h − s) / 2)`, whole pixels).
    pub fn centre_square(&self) -> Rgb {
        let s = self.width.min(self.height);
        self.crop((self.width - s) / 2, (self.height - s) / 2, s, s)
    }
}

/// How a model wants its photo: the largest centred square; if wider than `shrink_to` (and that isn't 0),
/// area-averaged down to it; resized to `resize_to` with the bilinear filter; the middle `crop_to` kept; each value
/// times `scale` (1.0 hands over 0–255).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    /// Area-average down to this first when the square is bigger (0: never).
    pub shrink_to: u32,
    /// Then bilinear to this.
    pub resize_to: u32,
    /// Then the middle this many pixels.
    pub crop_to: u32,
    /// Each 0–255 value times this.
    pub scale: f32,
}

impl Framing {
    /// The Iris 9 plant classifier's framing (its fact sheet, `model.json`: `source_size` 448, `load_size` 366,
    /// `input_size` 320, values 0–255 with the scaling inside the model).
    pub const IRIS9: Framing = Framing {
        shrink_to: 448,
        resize_to: 366,
        crop_to: 320,
        scale: 1.0,
    };

    /// The framed picture (`crop_to` × `crop_to`).
    pub fn frame(&self, photo: &Rgb) -> Rgb {
        let mut sq = photo.centre_square();
        if self.shrink_to > 0 && sq.width > self.shrink_to {
            sq = resize(&sq, self.shrink_to, self.shrink_to, Filter::Box);
        }
        let loaded = resize(&sq, self.resize_to, self.resize_to, Filter::Bilinear);
        let off = self.resize_to.saturating_sub(self.crop_to) / 2;
        loaded.crop(off, off, self.crop_to, self.crop_to)
    }

    /// The framed picture as the model's input values, NHWC (row by row, red, green, blue).
    pub fn tensor(&self, photo: &Rgb) -> Vec<f32> {
        self.frame(photo)
            .data
            .iter()
            .map(|v| f32::from(*v) * self.scale)
            .collect()
    }
}

/// One model file: its name in the app's assets, where it comes from, its size and its SHA-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// The file's name.
    pub name: &'static str,
    /// Where it comes from, and how it was made (for the credits and the build's fetch script).
    pub source: &'static str,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256, lower-case hex.
    pub sha256: &'static str,
}

/// Whether `bytes` are the pinned file `m`.
pub fn is_pinned(m: &ModelFile, bytes: &[u8]) -> bool {
    u64::try_from(bytes.len()).ok() == Some(m.size) && sha256_hex(bytes) == m.sha256
}

/// The SHA-256 of `bytes`, lower-case hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Something that stopped a model, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The model file is missing, damaged or not the one pinned.
    Model,
    /// The photo couldn't be used (empty, or the wrong size for the model).
    Photo,
    /// The model failed on this photo.
    Running,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Problem::Model => {
                "The identifier on this phone is missing or damaged in this copy of the app. Install it again."
            }
            Problem::Photo => "That photo couldn't be used. Try another one.",
            Problem::Running => "The identifier on this phone couldn't look at that photo.",
        })
    }
}

impl std::error::Error for Problem {}

/// A classifier: a model that takes one framed photo and answers with a score for each thing it knows.
pub struct Classifier {
    model: rten::Model,
    framing: Framing,
    classes: usize,
}

impl std::fmt::Debug for Classifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Classifier({} classes)", self.classes)
    }
}

impl Classifier {
    /// The classifier from its file's bytes, checked against `pin`; `classes` is how many scores it answers with.
    pub fn new(
        bytes: Vec<u8>,
        pin: &ModelFile,
        framing: Framing,
        classes: usize,
    ) -> Result<Classifier, Problem> {
        if !is_pinned(pin, &bytes) {
            return Err(Problem::Model);
        }
        Self::unchecked(bytes, framing, classes)
    }

    /// The classifier without the pin check (tools that compare a model being made; never the app).
    pub fn unchecked(
        bytes: Vec<u8>,
        framing: Framing,
        classes: usize,
    ) -> Result<Classifier, Problem> {
        let model = rten::Model::load(bytes).map_err(|_| Problem::Model)?;
        if model.input_ids().is_empty() || model.output_ids().is_empty() || classes == 0 {
            return Err(Problem::Model);
        }
        Ok(Classifier {
            model,
            framing,
            classes,
        })
    }

    /// How many scores it answers with.
    pub fn classes(&self) -> usize {
        self.classes
    }

    /// The model's scores for input values already framed (NHWC, `crop_to × crop_to × 3`).
    pub fn run(&self, input: &[f32]) -> Result<Vec<f32>, Problem> {
        let side = self.framing.crop_to as usize;
        if input.len() != side * side * 3 {
            return Err(Problem::Photo);
        }
        let tensor = NdTensor::try_from_data([1, side, side, 3], input.to_vec())
            .map_err(|_| Problem::Photo)?;
        let out = self
            .model
            .run_one(tensor.into(), None)
            .map_err(|_| Problem::Running)?;
        let scores: rten_tensor::Tensor<f32> = out.try_into().map_err(|_| Problem::Running)?;
        let scores = scores.into_data();
        if scores.len() != self.classes {
            return Err(Problem::Running);
        }
        Ok(scores)
    }

    /// The scores for one photo, framed as the model wants.
    pub fn photo(&self, photo: &Rgb) -> Result<Vec<f32>, Problem> {
        if photo.width == 0 || photo.height == 0 {
            return Err(Problem::Photo);
        }
        self.run(&self.framing.tensor(photo))
    }

    /// The scores averaged over several photos of the same thing (photos that can't be used are left out; None
    /// when none could).
    pub fn scores(&self, photos: &[Rgb]) -> Option<Vec<f32>> {
        let mut sums = vec![0f64; self.classes];
        let mut n = 0u32;
        for p in photos {
            if let Ok(s) = self.photo(p) {
                for (a, b) in sums.iter_mut().zip(s) {
                    *a += f64::from(b);
                }
                n += 1;
            }
        }
        (n > 0).then(|| sums.iter().map(|s| (s / f64::from(n)) as f32).collect())
    }
}

/// The `k` best scores at or above `floor`, best first, as (position, score). Equal scores keep their order.
pub fn top(scores: &[f32], k: usize, floor: f32) -> Vec<(usize, f32)> {
    let mut all: Vec<(usize, f32)> = scores
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, s)| s.is_finite())
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.into_iter()
        .take(k)
        .filter(|(_, s)| *s >= floor)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn pic(w: u32, h: u32) -> Rgb {
        let mut data = Vec::new();
        for y in 0..h {
            for x in 0..w {
                for c in 0..3u32 {
                    data.push(
                        ((x * 31 + y * 17 + c * 101 + ((x * y) % 13) * 7 + ((x ^ y) & 5) * 19)
                            % 256) as u8,
                    );
                }
            }
        }
        Rgb {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn pillow_vectors() {
        let v: Value = serde_json::from_str(include_str!("../testdata/pillow.json")).unwrap();
        for case in v["cases"].as_array().unwrap() {
            if let Some(f) = case.get("framing") {
                let (w, h) = (f[0].as_u64().unwrap() as u32, f[1].as_u64().unwrap() as u32);
                let framed = Framing::IRIS9.frame(&pic(w, h));
                assert_eq!((framed.width, framed.height), (320, 320));
                assert_eq!(sha256_hex(&framed.data), case["sha256"].as_str().unwrap());
                continue;
            }
            let n = |k: &str, i: usize| case[k][i].as_u64().unwrap() as u32;
            let filter = if case["filter"] == "box" {
                Filter::Box
            } else {
                Filter::Bilinear
            };
            let r = resize(
                &pic(n("in", 0), n("in", 1)),
                n("out", 0),
                n("out", 1),
                filter,
            );
            let first: Vec<u8> = case["first"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(&r.data[..12], &first[..], "{case}");
            assert_eq!(
                sha256_hex(&r.data),
                case["sha256"].as_str().unwrap(),
                "{case}"
            );
        }
    }

    #[test]
    fn squares_and_crops() {
        let p = pic(5, 3);
        let s = p.centre_square();
        assert_eq!((s.width, s.height), (3, 3));
        assert_eq!(&s.data[..3], &p.data[3..6]);
        let c = p.crop(4, 2, 9, 9);
        assert_eq!((c.width, c.height), (1, 1));
        assert!(Rgb::from_argb(2, 2, &[0; 3]).is_none());
    }

    #[test]
    fn top_scores() {
        assert_eq!(
            top(&[0.5, f32::NAN, 0.9, 0.01], 5, 0.03),
            vec![(2, 0.9), (0, 0.5)]
        );
        assert!(top(&[], 5, 0.0).is_empty());
    }

    #[test]
    fn a_wrong_file_is_refused() {
        let pin = ModelFile {
            name: "x.onnx",
            source: "",
            size: 3,
            sha256: "00",
        };
        assert_eq!(
            Classifier::new(vec![1, 2, 3], &pin, Framing::IRIS9, 2).err(),
            Some(Problem::Model)
        );
        assert_eq!(
            Classifier::unchecked(b"not a model".to_vec(), Framing::IRIS9, 2).err(),
            Some(Problem::Model)
        );
    }
}
