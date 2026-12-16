//! Photos and videos as files (Plenty Gallery's handover §8 and §10; the family review's one `photo` piece):
//!
//! - [`kinds`]: which files are photos, videos and camera RAW, and their types (the lists every Plenty app shared in
//!   0.20.4's `Constants.kt`, with Plenty Gallery 0.2.0's extra kinds; `.ts` stays out, it's also TypeScript);
//! - [`exif`]: a photo's details from its EXIF (date taken, camera and its settings, size, which way up, where it
//!   was taken), and taking out where it was taken without touching the picture (the GPS entries blanked in place,
//!   so the file keeps its size and every other byte).
//!
//! Our own reading of TIFF's entries: no crate, nothing that can crash on a broken file (every read is checked).
//!
//! ```
//! assert!(plenty_photo::kinds::is_photo("/DCIM/Camera/IMG_1.JPG"));
//! assert!(plenty_photo::kinds::is_video("/x/00012.MTS"));
//! assert!(!plenty_photo::kinds::is_video("/x/code.ts"));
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

pub mod exif;
pub mod kinds;
