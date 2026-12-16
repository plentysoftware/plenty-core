//! Which files are photos, videos and camera RAW (0.20.4's shared lists in `Constants.kt`, which carry Plenty
//! Gallery 0.2.0's extra kinds for every app), and the type a file is saved as (Plenty Gallery's `Saver.mimeOf`).

/// Photo endings, as 0.20.4's `photoExtensions`.
pub const PHOTO: &[&str] = &[
    ".jpg", ".png", ".jpeg", ".bmp", ".webp", ".heic", ".heif", ".apng", ".avif", ".jxl", ".jfif",
    ".jpe", ".heics", ".hif", ".ico", ".wbmp",
];

/// Video endings, as 0.20.4's `videoExtensions` (not ".ts": that's also a TypeScript file).
pub const VIDEO: &[&str] = &[
    ".mp4", ".mkv", ".webm", ".avi", ".3gp", ".mov", ".m4v", ".3gpp", ".mts", ".m2ts", ".mpg",
    ".mpeg", ".m2v", ".flv", ".f4v", ".ogv", ".3g2", ".mpe", ".vob",
];

/// Camera RAW endings, as 0.20.4's `rawExtensions`.
pub const RAW: &[&str] = &[
    ".dng", ".orf", ".nef", ".arw", ".rw2", ".cr2", ".cr3", ".raf", ".pef", ".srw", ".nrw", ".rwl",
    ".srf", ".sr2", ".erf", ".kdc", ".mrw", ".x3f", ".3fr", ".iiq",
];

fn ends_with_any(path: &str, list: &[&str]) -> bool {
    let lower = path.to_lowercase();
    list.iter().any(|e| lower.ends_with(e))
}

/// A photo (not RAW, not a GIF or SVG: those are their own kinds, as 0.20.4).
pub fn is_photo(path: &str) -> bool {
    ends_with_any(path, PHOTO)
}

/// A video.
pub fn is_video(path: &str) -> bool {
    ends_with_any(path, VIDEO)
}

/// A camera RAW file.
pub fn is_raw(path: &str) -> bool {
    ends_with_any(path, RAW)
}

/// A GIF.
pub fn is_gif(path: &str) -> bool {
    path.to_lowercase().ends_with(".gif")
}

/// An SVG drawing.
pub fn is_svg(path: &str) -> bool {
    path.to_lowercase().ends_with(".svg")
}

/// Any picture or video a gallery shows.
pub fn is_media(path: &str) -> bool {
    is_photo(path) || is_video(path) || is_raw(path) || is_gif(path) || is_svg(path)
}

/// The type a file is saved as, by its ending (0.20.4's `Saver.mimeOf`, exactly); anything else is
/// `application/octet-stream`.
pub fn mime_of(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "heic" | "heif" => "image/heic",
        "avif" => "image/avif",
        "dng" => "image/x-adobe-dng",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "3gp" => "video/3gpp",
        "mkv" => "video/x-matroska",
        "m4v" => "video/x-m4v",
        "avi" => "video/x-msvideo",
        "mpg" | "mpeg" | "mpe" | "m2v" | "vob" => "video/mpeg",
        "mts" | "m2ts" => "video/mp2t",
        "flv" | "f4v" => "video/x-flv",
        "ogv" => "video/ogg",
        "3g2" => "video/3gpp2",
        "3gpp" => "video/3gpp",
        "apng" => "image/apng",
        "jxl" => "image/jxl",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "heics" | "hif" => "image/heic",
        "jfif" | "jpe" => "image/jpeg",
        "arw" | "cr2" | "cr3" | "nef" | "nrw" | "orf" | "raf" | "rw2" | "pef" | "srw" => {
            "image/x-raw"
        }
        _ => "application/octet-stream",
    }
}

/// A photo or video by its type (0.20.4's `Saver.isMedia`): what may be saved from a zip or a parcel.
pub fn is_saveable(name: &str) -> bool {
    let m = mime_of(name);
    m.starts_with("image/") || m.starts_with("video/")
}

#[cfg(test)]
mod tests {
    use super::*;

    // 0.20.4's FormatsTest, Gallery0200Test and SaverTest
    #[test]
    fn todays_kinds() {
        assert!(is_video("/x/00012.MTS"));
        assert!(is_video("/x/film.mpg"));
        assert!(is_video("/x/clip.MP4"));
        assert!(!is_video("/x/code.ts"));
        assert!(is_raw("/x/DSCF0001.RAF"));
        assert!(is_raw("/x/IMG_0001.CR3"));
        assert!(is_photo("/x/a.jfif"));
        for e in [".mts", ".m2ts", ".mpg", ".flv", ".ogv", ".vob"] {
            assert!(is_video(&format!("/x/a{e}")), "{e}");
        }
        for e in [".raf", ".pef", ".srw", ".iiq"] {
            assert!(is_raw(&format!("/x/a{e}")), "{e}");
        }
        for e in [".jfif", ".heics", ".hif", ".wbmp"] {
            assert!(is_photo(&format!("/x/a{e}")), "{e}");
        }
        let mut v: Vec<_> = VIDEO.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), VIDEO.len());
    }

    #[test]
    fn types() {
        assert_eq!(mime_of("a.MPG"), "video/mpeg");
        assert_eq!(mime_of("a.m2ts"), "video/mp2t");
        assert_eq!(mime_of("a.jxl"), "image/jxl");
        assert!(is_saveable("a.flv"));
        assert_eq!(mime_of("IMG_1.JPG"), "image/jpeg");
        assert_eq!(mime_of("clip.mp4"), "video/mp4");
        assert!(is_saveable("a.heic"));
        assert!(is_saveable("a.mov"));
        assert!(!is_saveable("notes.txt"));
        assert!(!is_saveable("evil.apk"));
        assert!(!is_saveable("noending"));
    }
}
