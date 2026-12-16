//! Plain file names when sharing (`plenty_plain_names`, on to start): `IMG_20261214_183012.jpg` goes out as
//! `photo-1.jpg`, so a shared file's name doesn't give away when it was taken, who made it or what it's about. The
//! kind of thing and its ending stay, so the other phone still opens it.
//!
//! ```
//! use plenty_privacy::names::plain_names;
//! assert_eq!(
//!     plain_names(&["IMG_1.JPG", "Tax return Declan.pdf", "IMG_2.heic", "notes"]),
//!     vec!["photo-1.jpg", "document-1.pdf", "photo-2.heic", "file-1"]
//! );
//! ```

/// The word for a file's kind, from its ending ("photo", "video", "recording", "document", "spreadsheet",
/// "presentation", "contact", "event", else "file").
///
/// ```
/// assert_eq!(plenty_privacy::names::kind_word("x.MOV"), "video");
/// ```
pub fn kind_word(name: &str) -> &'static str {
    match ending(name).as_deref() {
        Some(
            "jpg" | "jpeg" | "png" | "webp" | "heic" | "heif" | "gif" | "dng" | "avif" | "bmp"
            | "tif" | "tiff",
        ) => "photo",
        Some("mp4" | "mov" | "mkv" | "webm" | "3gp" | "m4v" | "avi") => "video",
        Some("m4a" | "mp3" | "wav" | "flac" | "ogg" | "opus" | "aac" | "amr" | "oga") => {
            "recording"
        }
        Some("pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md") => "document",
        Some("xls" | "xlsx" | "ods" | "csv") => "spreadsheet",
        Some("ppt" | "pptx" | "odp") => "presentation",
        Some("vcf") => "contact",
        Some("ics") => "event",
        _ => "file",
    }
}

/// A name's ending, lower case, without the dot (None when there's none, or it isn't a plain short ending).
fn ending(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (stem, ext) = base.rsplit_once('.')?;
    if stem.is_empty()
        || ext.is_empty()
        || ext.len() > 5
        || !ext.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(ext.to_ascii_lowercase())
}

/// Plain names for files shared together, numbered within each kind in the order given (`photo-1.jpg`,
/// `photo-2.jpg`, `document-1.pdf`).
pub fn plain_names(originals: &[&str]) -> Vec<String> {
    let mut counts: Vec<(&'static str, u32)> = Vec::new();
    originals
        .iter()
        .map(|name| {
            let kind = kind_word(name);
            let n = match counts.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, c)) => {
                    *c += 1;
                    *c
                }
                None => {
                    counts.push((kind, 1));
                    1
                }
            };
            match ending(name) {
                Some(ext) => format!("{kind}-{n}.{ext}"),
                None => format!("{kind}-{n}"),
            }
        })
        .collect()
}

/// The name a file goes out with: the plain one when `plain` (the switch) is on, else its own.
///
/// ```
/// use plenty_privacy::names::shared_name;
/// assert_eq!(shared_name(true, "PXL_20261201.mp4", 3), "video-3.mp4");
/// assert_eq!(shared_name(false, "PXL_20261201.mp4", 3), "PXL_20261201.mp4");
/// ```
pub fn shared_name(plain: bool, original: &str, n: u32) -> String {
    if !plain {
        return original.to_string();
    }
    let kind = kind_word(original);
    match ending(original) {
        Some(ext) => format!("{kind}-{n}.{ext}"),
        None => format!("{kind}-{n}"),
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn endings_that_arent_endings_are_dropped() {
        assert_eq!(plain_names(&[".hidden"]), vec!["file-1"]);
        assert_eq!(plain_names(&["a.b c"]), vec!["file-1"]);
        assert_eq!(plain_names(&["dir.v2/IMG.JPEG"]), vec!["photo-1.jpeg"]);
        assert_eq!(plain_names(&["x.verylongending"]), vec!["file-1"]);
    }

    #[test]
    fn numbering_is_per_kind() {
        assert_eq!(
            plain_names(&["a.jpg", "b.pdf", "c.png", "d.xlsx", "e.pdf"]),
            vec![
                "photo-1.jpg",
                "document-1.pdf",
                "photo-2.png",
                "spreadsheet-1.xlsx",
                "document-2.pdf"
            ]
        );
    }
}
