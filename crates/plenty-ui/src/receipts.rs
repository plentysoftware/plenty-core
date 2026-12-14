//! Receipt tiles and the viewer (Plenty Core branch `warranty-core`; Plenty Warranty handover §6.2 and §6.4, shared
//! with Plenty Budget): the rules behind `ReceiptGrid`, `ReceiptTile` and `ReceiptViewer` in `ui/plenty.slint`.
//! The app gives each tile its two lines (Warranty: the warranty's name, then shop · date · price; Budget: its own),
//! and this works out the thumbnail (kept once, by the file's hash, in the store), how many go across, what the
//! viewer shows for a kind of file, its "Page 1 of 2" line and its ⋮ menu.
//!
//! ```
//! use plenty_ui::receipts::{across, Shows};
//! assert_eq!(across(360.0), 2);
//! assert_eq!(across(900.0), 5);
//! assert_eq!(Shows::of("application/pdf"), Shows::Pdf);
//! assert_eq!(Shows::of("image/heic"), Shows::Other);
//! ```

use crate::picture::{decode, Picture, Read};
use crate::words::{fill, word};

/// A tile's thumbnail side, in pixels (made once, kept by the file's hash).
pub const THUMB_SIDE: u32 = 360;

/// How many tiles go across a screen this wide (in logical pixels): two on a phone, more on wide screens.
pub fn across(width: f32) -> usize {
    ((width / 170.0) as usize).clamp(2, 5)
}

/// What the viewer shows for a kind of file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// A photo (JPEG, PNG, WebP, a GIF's first frame): fitted, pinch and double-tap to zoom, drag to move.
    Photo,
    /// A PDF: pages one under another (drawn by the shell's `pdf`).
    Pdf,
    /// Anything else: a card with its icon, name and size, and Open in another app.
    Other,
}

impl Shows {
    /// From the file's kind.
    pub fn of(mime: &str) -> Shows {
        match mime {
            "image/jpeg" | "image/png" | "image/webp" | "image/gif" => Shows::Photo,
            "application/pdf" => Shows::Pdf,
            _ => Shows::Other,
        }
    }

    /// The icon on a tile without a thumbnail (`ui/icons/`).
    pub fn icon(self) -> &'static str {
        match self {
            Shows::Photo => "camera",
            Shows::Pdf | Shows::Other => "file",
        }
    }
}

/// One tile as `ReceiptTile` draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    /// Line 1, bold.
    pub title: String,
    /// Line 2 (wraps to a second line rather than cutting off).
    pub line: String,
    /// The small kind badge ("" for none).
    pub badge: String,
    /// What a screen reader says.
    pub spoken: String,
    /// The icon when there's no thumbnail.
    pub icon: &'static str,
}

impl Tile {
    /// A tile from the app's lines and the file's kind.
    pub fn new(title: &str, line: &str, badge: &str, spoken: &str, mime: &str) -> Tile {
        Tile {
            title: title.to_string(),
            line: line.to_string(),
            badge: badge.to_string(),
            spoken: spoken.to_string(),
            icon: Shows::of(mime).icon(),
        }
    }
}

/// A square thumbnail of a picture: the middle of it, `side` across.
pub fn thumbnail(p: &Picture, side: u32) -> Picture {
    let s = p.width.min(p.height).max(1);
    let (x0, y0) = ((p.width - s) / 2, (p.height - s) / 2);
    let mut px = Vec::with_capacity((s * s) as usize);
    for y in y0..y0 + s {
        for x in x0..x0 + s {
            px.push(
                p.pixels
                    .get((y * p.width + x) as usize)
                    .copied()
                    .unwrap_or(0xFFFFFFFF),
            );
        }
    }
    Picture {
        width: s,
        height: s,
        pixels: px,
    }
    .fitted(side)
}

/// A photo file's thumbnail as JPEG bytes to keep (`None` when it can't be read). A PDF's comes from its first page,
/// drawn by the shell, through [`thumbnail`].
pub fn photo_thumbnail(bytes: &[u8], side: u32) -> Option<Vec<u8>> {
    // read small first: a 50 MB photo never sits whole in memory as pixels
    let p = decode(
        bytes,
        &Read {
            max_side: side.saturating_mul(3),
            upright: true,
        },
    )
    .ok()?;
    thumbnail(&p, side).to_jpeg(80).ok()
}

/// "Page 1 of 2 · pinch to zoom".
pub fn pdf_line(page: usize, of: usize) -> String {
    fill(
        "plenty_core_view_pdf_line",
        &[&page.to_string(), &of.max(page).to_string()],
    )
}

/// A ⋮ item in the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// Open in another app.
    OpenElsewhere,
    /// What is this file? (Receipt, Photo, Manual, Document)
    WhatIsIt,
    /// Use as its picture (photos).
    UseAsPicture,
    /// Scan this photo (photos).
    ScanThis,
    /// Change the details (a receipt on its own).
    Details,
    /// Remove (red; to the bin with Undo).
    Remove,
}

/// The viewer's ⋮, in order: view only gets just Open in another app (Share is in the bar).
pub fn menu(shows: Shows, on_its_own: bool, view_only: bool) -> Vec<Item> {
    if view_only {
        return vec![Item::OpenElsewhere];
    }
    let mut v = vec![Item::OpenElsewhere, Item::WhatIsIt];
    if shows == Shows::Photo {
        v.push(Item::UseAsPicture);
        v.push(Item::ScanThis);
    }
    if on_its_own {
        v.push(Item::Details);
    }
    v.push(Item::Remove);
    v
}

/// "Open in another app".
pub fn open_elsewhere() -> String {
    word("plenty_core_view_open_elsewhere").to_string()
}

/// "That file is still on its way to this phone. Try again in a moment."
pub fn not_here_yet() -> String {
    word("plenty_core_view_not_here").to_string()
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn tiles_and_thumbnails() {
        let t = Tile::new(
            "Washing machine",
            "The Good Guys · 24 Dec 2025 · $1,149.00",
            "Receipt",
            "Receipt, Washing machine",
            "application/pdf",
        );
        assert_eq!(t.icon, "file");
        let p = Picture::from_argb(4, 2, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        let th = thumbnail(&p, 360);
        assert_eq!((th.width, th.height), (2, 2));
        assert_eq!(th.pixels, vec![2, 3, 6, 7]);
        let big = Picture::from_argb(800, 600, vec![0xFFFF0000; 480_000]).unwrap();
        let png = big.to_png().unwrap();
        let jpeg = photo_thumbnail(&png, 100).unwrap();
        let back = decode(&jpeg, &Read::default()).unwrap();
        assert_eq!((back.width, back.height), (100, 100));
        assert!(photo_thumbnail(b"not a picture", 100).is_none());
        assert_eq!(across(170.0), 2);
    }

    #[test]
    fn the_viewer() {
        assert_eq!(pdf_line(1, 2), "Page 1 of 2 · pinch to zoom");
        assert_eq!(
            menu(Shows::Photo, false, false),
            [
                Item::OpenElsewhere,
                Item::WhatIsIt,
                Item::UseAsPicture,
                Item::ScanThis,
                Item::Remove
            ]
        );
        assert_eq!(
            menu(Shows::Pdf, true, false),
            [
                Item::OpenElsewhere,
                Item::WhatIsIt,
                Item::Details,
                Item::Remove
            ]
        );
        assert_eq!(menu(Shows::Pdf, true, true), [Item::OpenElsewhere]);
        assert_eq!(Shows::of("image/gif"), Shows::Photo);
        assert_eq!(open_elsewhere(), "Open in another app");
        assert!(not_here_yet().starts_with("That file is still on its way"));
    }
}
