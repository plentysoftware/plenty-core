//! PDF pages as pictures (docs/SHELL.md "Scanning and PDF pages"): Android's own `PdfRenderer` (the Standard's
//! allowed PDF reader, Declan's yes on 14 December 2026) through the shell's small `PlentyPdf`, for any app that reads
//! PDFs: Wallet's PDF tickets (each page's barcode, read in Rust), Warranty's and Budget's receipts. [`sizes`] gives
//! every page's size; [`page`] draws one page on white at a width the app chooses, as ARGB pixels row by row (the
//! same as `plenty_ui::picture` gives, ready for barcode reading). The sizes are worked out and
//! checked here, in plain Rust, before Android draws anything.
//!
//! ```
//! use plenty_shell::pdf::{pixel_size, PageSize};
//! // an A4 page (595 by 842 points) at 1,200 pixels wide
//! assert_eq!(pixel_size(PageSize { width: 595, height: 842 }, 1200), Some((1200, 1698)));
//! ```

/// The widest a page is drawn, in pixels.
pub const MAX_WIDTH: u32 = 4096;

/// The most pixels one drawn page may have (about 64 MB of picture).
pub const MAX_PIXELS: u64 = 16_000_000;

/// The most pages a PDF may have to be read (a ticket book is a few pages; a 2,000-page PDF isn't a ticket).
pub const MAX_PAGES: usize = 500;

/// A page's size in PDF points (1/72 of an inch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSize {
    /// Wide.
    pub width: u32,
    /// High.
    pub height: u32,
}

/// A drawn page: ARGB pixels (`0xAARRGGBB`), row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Wide, in pixels.
    pub width: u32,
    /// High, in pixels.
    pub height: u32,
    /// `width × height` pixels.
    pub pixels: Vec<u32>,
}

/// Why a PDF couldn't be read, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Locked with a password.
    Locked,
    /// Not a PDF, damaged, or gone.
    Unreadable,
    /// More pages than [`MAX_PAGES`], or a page too big to draw.
    TooBig,
    /// No page with that number.
    NoSuchPage,
}

impl Problem {
    /// What to tell the person.
    pub fn words(self) -> &'static str {
        match self {
            Problem::Locked => "That PDF is locked with a password, so it can't be read.",
            Problem::Unreadable => "That file couldn't be read as a PDF.",
            Problem::TooBig => "That PDF is too big to read here.",
            Problem::NoSuchPage => "That PDF doesn't have that page.",
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.words())
    }
}

/// The pixel size a page is drawn at for `width` pixels wide (kept between 1 and [`MAX_WIDTH`]), its height in
/// proportion; narrower when that would be over [`MAX_PIXELS`]. None when the page has no size, or is so long that
/// even one pixel wide is too many.
pub fn pixel_size(page: PageSize, width: u32) -> Option<(u32, u32)> {
    if page.width == 0 || page.height == 0 {
        return None;
    }
    let (pw, ph) = (u64::from(page.width), u64::from(page.height));
    let high = |w: u64| ((w * ph + pw / 2) / pw).max(1);
    let mut w = u64::from(width.clamp(1, MAX_WIDTH));
    if w * high(w) > MAX_PIXELS {
        // the widest that fits: w × w × ph / pw ≤ MAX_PIXELS
        w = ((MAX_PIXELS * pw / ph) as f64).sqrt() as u64;
        while w > 1 && w * high(w) > MAX_PIXELS {
            w -= 1;
        }
    }
    let h = high(w.max(1));
    if w == 0 || w * h > MAX_PIXELS {
        return None;
    }
    Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?))
}

/// Reads what `PlentyPdf.sizes` hands back: each page's width and height in turn; `[-1]` for a locked PDF; nothing
/// for one that couldn't be read.
pub fn sizes_from(numbers: &[i32]) -> Result<Vec<PageSize>, Problem> {
    match numbers {
        [] => Err(Problem::Unreadable),
        [-1] => Err(Problem::Locked),
        _ if !numbers.len().is_multiple_of(2) => Err(Problem::Unreadable),
        _ if numbers.len() / 2 > MAX_PAGES => Err(Problem::TooBig),
        _ => Ok(numbers
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[w, h]| PageSize {
                width: u32::try_from(*w).unwrap_or(0),
                height: u32::try_from(*h).unwrap_or(0),
            })
            .collect()),
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JIntArray, JValue};

    use super::{pixel_size, sizes_from, PageSize, Picture, Problem};
    use crate::phone::{class, Phone};

    const PDF: &str = "org.plentysoftware.shell.PlentyPdf";

    /// Every page's size, in order. `address` is a picked or handed-in `content://` address, or a path in the app's
    /// own files.
    pub fn sizes(phone: &Phone, address: &str) -> Result<Vec<PageSize>, Problem> {
        let numbers = phone
            .with("the PDF couldn't be opened", |env, c| {
                let cls = class(env, c, PDF)?;
                let a = env.new_string(address)?;
                let arr: JIntArray = env
                    .call_static_method(
                        &cls,
                        "sizes",
                        "(Landroid/content/Context;Ljava/lang/String;)[I",
                        &[JValue::Object(c), JValue::Object(&a)],
                    )?
                    .l()?
                    .into();
                if arr.is_null() {
                    return Ok(Vec::new());
                }
                let n = usize::try_from(env.get_array_length(&arr)?).unwrap_or(0);
                // more than MAX_PAGES pages: only the count matters
                let mut out = vec![0i32; n.min(super::MAX_PAGES * 2 + 2)];
                env.get_int_array_region(&arr, 0, &mut out)?;
                Ok(out)
            })
            .map_err(|_| Problem::Unreadable)?;
        sizes_from(&numbers)
    }

    /// Page `index` (from 0) drawn on white `width` pixels wide (see [`pixel_size`]). Draw pages one at a time and off
    /// the screen's thread: a big page takes a moment.
    pub fn page(
        phone: &Phone,
        address: &str,
        index: usize,
        width: u32,
    ) -> Result<Picture, Problem> {
        let all = sizes(phone, address)?;
        let size = *all.get(index).ok_or(Problem::NoSuchPage)?;
        let (w, h) = pixel_size(size, width).ok_or(Problem::TooBig)?;
        let (Ok(jw), Ok(jh), Ok(ji)) = (i32::try_from(w), i32::try_from(h), i32::try_from(index))
        else {
            return Err(Problem::TooBig);
        };
        let ints = phone
            .with("the PDF page couldn't be drawn", |env, c| {
                let cls = class(env, c, PDF)?;
                let a = env.new_string(address)?;
                let arr: JIntArray = env
                    .call_static_method(
                        &cls,
                        "page",
                        "(Landroid/content/Context;Ljava/lang/String;III)[I",
                        &[
                            JValue::Object(c),
                            JValue::Object(&a),
                            JValue::Int(ji),
                            JValue::Int(jw),
                            JValue::Int(jh),
                        ],
                    )?
                    .l()?
                    .into();
                if arr.is_null() {
                    return Ok(None);
                }
                let n = usize::try_from(env.get_array_length(&arr)?).unwrap_or(0);
                let want = usize::try_from(u64::from(w) * u64::from(h)).unwrap_or(0);
                if n != want {
                    return Ok(None);
                }
                let mut out = vec![0i32; n];
                env.get_int_array_region(&arr, 0, &mut out)?;
                Ok(Some(out))
            })
            .ok()
            .flatten()
            .ok_or(Problem::Unreadable)?;
        Ok(Picture {
            width: w,
            height: h,
            pixels: ints.into_iter().map(|p| p as u32).collect(),
        })
    }
}

#[cfg(target_os = "android")]
pub use android::{page, sizes};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn page_sizes_in_proportion_and_within_limits() {
        let a4 = PageSize {
            width: 595,
            height: 842,
        };
        assert_eq!(pixel_size(a4, 595), Some((595, 842)));
        assert_eq!(pixel_size(a4, 0), Some((1, 1)));
        assert_eq!(pixel_size(a4, 2000), Some((2000, 2830)));
        // too many pixels at 4,096 wide: as wide as fits
        let (w, h) = pixel_size(a4, 100_000).unwrap();
        assert!(
            u64::from(w) * u64::from(h) <= MAX_PIXELS && w > 3300,
            "{w} × {h}"
        );
        // a page a mile long is drawn narrow, or not at all
        let strip = PageSize {
            width: 10,
            height: 100_000,
        };
        assert_eq!(pixel_size(strip, 10), Some((10, 100_000)));
        let (w, h) = pixel_size(strip, 4096).unwrap();
        assert!(
            u64::from(w) * u64::from(h) <= MAX_PIXELS && w == 40,
            "{w} × {h}"
        );
        let thread = PageSize {
            width: 1,
            height: u32::MAX,
        };
        assert_eq!(pixel_size(thread, 100), None);
        assert_eq!(
            pixel_size(
                PageSize {
                    width: 0,
                    height: 5
                },
                100
            ),
            None
        );
    }

    #[test]
    fn sizes_read_as_the_java_writes_them() {
        assert_eq!(
            sizes_from(&[595, 842, 842, 595]),
            Ok(vec![
                PageSize {
                    width: 595,
                    height: 842
                },
                PageSize {
                    width: 842,
                    height: 595
                }
            ])
        );
        assert_eq!(sizes_from(&[-1]), Err(Problem::Locked));
        assert_eq!(sizes_from(&[]), Err(Problem::Unreadable));
        assert_eq!(sizes_from(&[1, 2, 3]), Err(Problem::Unreadable));
        assert_eq!(
            sizes_from(&vec![10; MAX_PAGES * 2 + 2]),
            Err(Problem::TooBig)
        );
        assert_eq!(sizes_from(&[-5, 10]).unwrap()[0].width, 0);
        assert!(Problem::Locked.words().contains("password"));
    }
}
