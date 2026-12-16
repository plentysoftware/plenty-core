//! Share privately (`plenty_share_privately`, on to start): a copy without hidden details is what goes out. The
//! original is never changed.
//!
//! - **Pictures:** JPEG loses its EXIF (place, phone, time, serial numbers), XMP, IPTC, comments, and anything after
//!   the picture (a second picture, a maker's trailer). Its colour profile stays, and which way up it is stays (a
//!   tiny EXIF with only that), so it looks the same. PNG loses its text, EXIF and time chunks; WebP its EXIF and
//!   XMP.
//! - **PDFs:** the document's details (author, the program, dates, title) and every XMP block go; the PDF is written
//!   afresh, so earlier versions kept inside it go too.
//! - **Office files** (Word, Excel, PowerPoint, and OpenDocument's text, spreadsheets and slides): the document's
//!   details (author, last saved by, company, manager, dates, custom fields) are emptied. Comments and tracked
//!   changes keep their authors' names: those are part of the document.
//! - **Anything else** (videos, recordings, other files) goes as it is, and [`Outcome::NotSupported`] says so.
//!
//! ```
//! use plenty_privacy::strip::{strip_bytes, Outcome};
//! let png = [
//!     &b"\x89PNG\r\n\x1a\n"[..],
//!     &b"\0\0\0\x0dIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89"[..],
//!     &b"\0\0\0\x0atEXtAuthor\0Dec\0\0\0\0"[..],
//!     &b"\0\0\0\0IEND\xaeB`\x82"[..],
//! ]
//! .concat();
//! let (out, outcome) = strip_bytes(&png, "x.png").unwrap();
//! assert_eq!(outcome, Outcome::Cleaned);
//! assert!(!out.windows(4).any(|w| w == b"tEXt"));
//! ```

use std::io::{BufReader, Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::PrivacyError;

/// The biggest PDF cleaned (it's read whole): 100 MB.
pub const MAX_PDF: u64 = 100 * 1024 * 1024;

/// What a file is, for cleaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A JPEG picture.
    Jpeg,
    /// A PNG picture.
    Png,
    /// A WebP picture.
    Webp,
    /// A PDF.
    Pdf,
    /// An office file (a zip: Word, Excel, PowerPoint or OpenDocument).
    Office,
    /// Anything else.
    Other,
}

/// What cleaning did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Hidden details were taken out.
    Cleaned,
    /// There were none to take out (the copy is the same).
    NothingFound,
    /// This kind of file can't be cleaned yet: the copy is the same.
    NotSupported,
}

/// The kind, from the file's first bytes (at least 12) and, for zips, its name's ending.
///
/// ```
/// use plenty_privacy::strip::{kind_of, Kind};
/// assert_eq!(kind_of(b"\xff\xd8\xff\xe0", "a"), Kind::Jpeg);
/// assert_eq!(kind_of(b"PK\x03\x04", "a.docx"), Kind::Office);
/// assert_eq!(kind_of(b"PK\x03\x04", "a.zip"), Kind::Other);
/// ```
pub fn kind_of(head: &[u8], name: &str) -> Kind {
    let lower = name.to_ascii_lowercase();
    if head.starts_with(b"\xff\xd8\xff") {
        Kind::Jpeg
    } else if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Kind::Png
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        Kind::Webp
    } else if head.starts_with(b"%PDF-") {
        Kind::Pdf
    } else if head.starts_with(b"PK\x03\x04")
        && [
            ".docx", ".xlsx", ".pptx", ".docm", ".xlsm", ".pptm", ".odt", ".ods", ".odp",
        ]
        .iter()
        .any(|e| lower.ends_with(e))
    {
        Kind::Office
    } else {
        Kind::Other
    }
}

/// Cleans the file at `from` into `to` (named `name`, for its kind). `to` always ends up usable: when the kind
/// can't be cleaned it's a plain copy, and [`Outcome::NotSupported`] says so.
pub fn strip_file(from: &Path, to: &Path, name: &str) -> Result<Outcome, PrivacyError> {
    let mut input = std::fs::File::open(from)?;
    let mut output = std::fs::File::create(to)?;
    let outcome = strip(&mut input, &mut output, name)?;
    output.sync_all()?;
    Ok(outcome)
}

/// Cleans a file held in memory (a small one: a picture to send in a message).
pub fn strip_bytes(bytes: &[u8], name: &str) -> Result<(Vec<u8>, Outcome), PrivacyError> {
    let mut out = Cursor::new(Vec::new());
    let outcome = strip(&mut Cursor::new(bytes), &mut out, name)?;
    Ok((out.into_inner(), outcome))
}

/// Cleans `input` into `output`.
pub fn strip<R: Read + Seek, W: Write + Seek>(
    input: &mut R,
    output: &mut W,
    name: &str,
) -> Result<Outcome, PrivacyError> {
    let mut head = [0u8; 12];
    let n = read_up_to(input, &mut head)?;
    input.seek(SeekFrom::Start(0))?;
    let kind = kind_of(head.get(..n).unwrap_or(&[]), name);
    let changed = match kind {
        Kind::Jpeg => jpeg(&mut BufReader::new(input), output)?,
        Kind::Png => png(&mut BufReader::new(input), output)?,
        Kind::Webp => webp(&mut BufReader::new(input), output)?,
        Kind::Pdf => pdf(input, output)?,
        Kind::Office => office(input, output)?,
        Kind::Other => {
            std::io::copy(input, output)?;
            return Ok(Outcome::NotSupported);
        }
    };
    output.flush()?;
    Ok(if changed {
        Outcome::Cleaned
    } else {
        Outcome::NothingFound
    })
}

fn read_up_to(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        let Some(rest) = buf.get_mut(n..) else { break };
        match r.read(rest) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

fn byte(r: &mut impl Read) -> Result<u8, PrivacyError> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b).map_err(|_| PrivacyError::Broken)?;
    Ok(b[0])
}

fn arr<const N: usize>(r: &mut impl Read) -> Result<[u8; N], PrivacyError> {
    let mut v = [0u8; N];
    r.read_exact(&mut v).map_err(|_| PrivacyError::Broken)?;
    Ok(v)
}

fn exact(r: &mut impl Read, n: usize) -> Result<Vec<u8>, PrivacyError> {
    let mut v = vec![0u8; n];
    r.read_exact(&mut v).map_err(|_| PrivacyError::Broken)?;
    Ok(v)
}

/// Whether anything is left after the end.
fn more_after(r: &mut impl Read) -> bool {
    let mut b = [0u8; 1];
    matches!(r.read(&mut b), Ok(n) if n > 0)
}

// ------------------------------------------------------------------ JPEG

/// A tiny EXIF block saying only which way up the picture is.
fn orientation_app1(o: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(32);
    body.extend_from_slice(b"Exif\0\0MM\0\x2a\0\0\0\x08");
    body.extend_from_slice(&1u16.to_be_bytes());
    body.extend_from_slice(&0x0112u16.to_be_bytes());
    body.extend_from_slice(&3u16.to_be_bytes());
    body.extend_from_slice(&1u32.to_be_bytes());
    body.extend_from_slice(&o.to_be_bytes());
    body.extend_from_slice(&[0, 0]);
    body.extend_from_slice(&0u32.to_be_bytes());
    let mut seg = vec![0xFF, 0xE1];
    seg.extend_from_slice(&u16::try_from(body.len() + 2).unwrap_or(0).to_be_bytes());
    seg.extend_from_slice(&body);
    seg
}

fn orientation_in(app1_body: &[u8]) -> Option<u16> {
    if !app1_body.starts_with(b"Exif\0\0") {
        return None;
    }
    let len = u16::try_from(app1_body.len() + 2).ok()?;
    let mut fake = vec![0xFF, 0xD8, 0xFF, 0xE1];
    fake.extend_from_slice(&len.to_be_bytes());
    fake.extend_from_slice(app1_body);
    plenty_photo::exif::read(&fake)?
        .orientation
        .filter(|o| (2..=8).contains(o))
}

fn jpeg(r: &mut impl Read, w: &mut impl Write) -> Result<bool, PrivacyError> {
    if byte(r)? != 0xFF || byte(r)? != 0xD8 {
        return Err(PrivacyError::Broken);
    }
    w.write_all(&[0xFF, 0xD8])?;
    let mut changed = false;
    let mut orientation: Option<u16> = None;
    let mut placed = false;
    // a marker met while reading a picture's data
    let mut pending: Option<u8> = None;
    loop {
        let m = match pending.take() {
            Some(m) => m,
            None => {
                if byte(r)? != 0xFF {
                    return Err(PrivacyError::Broken);
                }
                let mut m = byte(r)?;
                while m == 0xFF {
                    m = byte(r)?;
                }
                m
            }
        };
        match m {
            0xD9 => {
                w.write_all(&[0xFF, 0xD9])?;
                if more_after(r) {
                    changed = true;
                }
                return Ok(changed);
            }
            0x01 | 0xD0..=0xD7 => {
                w.write_all(&[0xFF, m])?;
                continue;
            }
            0xD8 => return Err(PrivacyError::Broken),
            _ => {}
        }
        let len = u16::from_be_bytes([byte(r)?, byte(r)?]);
        if len < 2 {
            return Err(PrivacyError::Broken);
        }
        let body = exact(r, usize::from(len) - 2)?;
        let keep = match m {
            0xE0 | 0xEE => true,
            0xE2 => body.starts_with(b"ICC_PROFILE\0"),
            0xE1 => {
                if orientation.is_none() {
                    orientation = orientation_in(&body);
                }
                false
            }
            0xE3..=0xED | 0xEF | 0xFE => false,
            _ => true,
        };
        if !keep {
            changed = true;
            continue;
        }
        if !placed && !(0xE0..=0xEF).contains(&m) {
            placed = true;
            if let Some(o) = orientation {
                w.write_all(&orientation_app1(o))?;
            }
        }
        w.write_all(&[0xFF, m])?;
        w.write_all(&len.to_be_bytes())?;
        w.write_all(&body)?;
        if m == 0xDA {
            // the picture's data, up to the next real marker
            loop {
                let b = byte(r)?;
                if b != 0xFF {
                    w.write_all(&[b])?;
                    continue;
                }
                let mut n = byte(r)?;
                while n == 0xFF {
                    n = byte(r)?;
                }
                if n == 0x00 || (0xD0..=0xD7).contains(&n) {
                    w.write_all(&[0xFF, n])?;
                } else {
                    pending = Some(n);
                    break;
                }
            }
        }
    }
}

// ------------------------------------------------------------------ PNG

fn png(r: &mut impl Read, w: &mut impl Write) -> Result<bool, PrivacyError> {
    let sig: [u8; 8] = arr(r)?;
    if &sig != b"\x89PNG\r\n\x1a\n" {
        return Err(PrivacyError::Broken);
    }
    w.write_all(&sig)?;
    let mut changed = false;
    loop {
        let head: [u8; 8] = arr(r)?;
        let [a, b, c, d, k0, k1, k2, k3] = head;
        let len = u32::from_be_bytes([a, b, c, d]);
        let kind = &[k0, k1, k2, k3];
        let drop = matches!(kind, b"tEXt" | b"zTXt" | b"iTXt" | b"eXIf" | b"tIME");
        let total = u64::from(len) + 4;
        if drop {
            changed = true;
            let skipped = std::io::copy(&mut r.take(total), &mut std::io::sink())?;
            if skipped != total {
                return Err(PrivacyError::Broken);
            }
            continue;
        }
        w.write_all(&head)?;
        let copied = std::io::copy(&mut r.take(total), w)?;
        if copied != total {
            return Err(PrivacyError::Broken);
        }
        if kind == b"IEND" {
            if more_after(r) {
                changed = true;
            }
            return Ok(changed);
        }
    }
}

// ------------------------------------------------------------------ WebP

fn webp(r: &mut impl Read, w: &mut (impl Write + Seek)) -> Result<bool, PrivacyError> {
    let head: [u8; 12] = arr(r)?;
    let [r0, r1, r2, r3, s0, s1, s2, s3, w0, w1, w2, w3] = head;
    if &[r0, r1, r2, r3] != b"RIFF" || &[w0, w1, w2, w3] != b"WEBP" {
        return Err(PrivacyError::Broken);
    }
    let riff = u64::from(u32::from_le_bytes([s0, s1, s2, s3]));
    let start = w.stream_position()?;
    w.write_all(b"RIFF\0\0\0\0WEBP")?;
    let mut left = riff.checked_sub(4).ok_or(PrivacyError::Broken)?;
    let mut written: u64 = 4;
    let mut changed = false;
    while left >= 8 {
        let ch: [u8; 8] = arr(r)?;
        left -= 8;
        let [f0, f1, f2, f3, z0, z1, z2, z3] = ch;
        let size = u64::from(u32::from_le_bytes([z0, z1, z2, z3]));
        let padded = size + (size & 1);
        if padded > left {
            return Err(PrivacyError::Broken);
        }
        left -= padded;
        let fourcc = &[f0, f1, f2, f3];
        if fourcc == b"EXIF" || fourcc == b"XMP " {
            changed = true;
            std::io::copy(&mut r.take(padded), &mut std::io::sink())?;
            continue;
        }
        w.write_all(&ch)?;
        if fourcc == b"VP8X" && size >= 10 {
            let mut body = exact(
                r,
                usize::try_from(padded).map_err(|_| PrivacyError::Broken)?,
            )?;
            if let Some(flags) = body.get_mut(0) {
                // EXIF (bit 3) and XMP (bit 2) no longer there
                *flags &= !0x0C;
            }
            w.write_all(&body)?;
        } else if std::io::copy(&mut r.take(padded), w)? != padded {
            return Err(PrivacyError::Broken);
        }
        written += 8 + padded;
    }
    if left > 0 || more_after(r) {
        changed = true;
    }
    let end = w.stream_position()?;
    w.seek(SeekFrom::Start(start + 4))?;
    w.write_all(
        &u32::try_from(written)
            .map_err(|_| PrivacyError::TooBig)?
            .to_le_bytes(),
    )?;
    w.seek(SeekFrom::Start(end))?;
    Ok(changed)
}

// ------------------------------------------------------------------ PDF

fn pdf(r: &mut (impl Read + Seek), w: &mut impl Write) -> Result<bool, PrivacyError> {
    let size = r.seek(SeekFrom::End(0))?;
    r.seek(SeekFrom::Start(0))?;
    if size > MAX_PDF {
        return Err(PrivacyError::TooBig);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    r.read_to_end(&mut bytes)?;
    let mut doc = lopdf::Document::load_mem(&bytes).map_err(|_| PrivacyError::Broken)?;
    if doc.is_encrypted() {
        return Err(PrivacyError::Broken);
    }
    let mut changed = doc.trailer.remove(b"Info").is_some();
    for obj in doc.objects.values_mut() {
        let dict = match obj {
            lopdf::Object::Dictionary(d) => d,
            lopdf::Object::Stream(s) => &mut s.dict,
            _ => continue,
        };
        if dict.remove(b"Metadata").is_some() {
            changed = true;
        }
        if dict.remove(b"PieceInfo").is_some() {
            changed = true;
        }
    }
    // the details and XMP blocks no longer linked are left out of the new file
    if !doc.prune_objects().is_empty() {
        changed = true;
    }
    // written afresh even when nothing was found: earlier versions kept inside go too
    doc.save_to(w).map_err(|_| PrivacyError::Broken)?;
    Ok(changed || bytes.windows(9).filter(|x| x == b"startxref").count() > 1)
}

// ------------------------------------------------------------------ office files

const OOXML_CORE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"/>"#;
const OOXML_APP: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"/>"#;
const OOXML_CUSTOM: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"/>"#;
const ODF_META: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" office:version="1.2"><office:meta/></office:document-meta>"#;

fn blank_for(name: &str) -> Option<&'static str> {
    match name {
        "docProps/core.xml" => Some(OOXML_CORE),
        "docProps/app.xml" => Some(OOXML_APP),
        "docProps/custom.xml" => Some(OOXML_CUSTOM),
        "meta.xml" => Some(ODF_META),
        _ => None,
    }
}

fn office(r: &mut (impl Read + Seek), w: &mut (impl Write + Seek)) -> Result<bool, PrivacyError> {
    use zip::write::SimpleFileOptions;
    let mut zin = zip::ZipArchive::new(r).map_err(|_| PrivacyError::Broken)?;
    let mut zout = zip::ZipWriter::new(w);
    let mut changed = false;
    for i in 0..zin.len() {
        let entry = zin.by_index_raw(i).map_err(|_| PrivacyError::Broken)?;
        let name = entry.name().map_err(|_| PrivacyError::Broken)?.into_owned();
        match blank_for(&name) {
            Some(blank) => {
                drop(entry);
                changed = true;
                let opts = SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);
                zout.start_file(name.as_str(), opts)
                    .map_err(|_| PrivacyError::Broken)?;
                zout.write_all(blank.as_bytes())?;
            }
            None => zout
                .raw_copy_file(entry)
                .map_err(|_| PrivacyError::Broken)?,
        }
    }
    zout.finish().map_err(|_| PrivacyError::Broken)?;
    Ok(changed)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    fn has(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    /// A JPEG's shape (not a picture anyone could look at): every kind of block, with a place in its EXIF.
    fn sample_jpeg(orientation: u16) -> Vec<u8> {
        let mut tiff = b"MM\0\x2a\0\0\0\x08".to_vec();
        // IFD0: orientation, and a GPS pointer
        tiff.extend_from_slice(&2u16.to_be_bytes());
        tiff.extend_from_slice(&[0x01, 0x12, 0, 3, 0, 0, 0, 1]);
        tiff.extend_from_slice(&orientation.to_be_bytes());
        tiff.extend_from_slice(&[0, 0]);
        tiff.extend_from_slice(&[0x88, 0x25, 0, 4, 0, 0, 0, 1, 0, 0, 0, 38]);
        tiff.extend_from_slice(&0u32.to_be_bytes());
        // the GPS block: latitude ref "S"
        tiff.extend_from_slice(&1u16.to_be_bytes());
        tiff.extend_from_slice(&[0, 1, 0, 2, 0, 0, 0, 2, b'S', 0, 0, 0]);
        tiff.extend_from_slice(&0u32.to_be_bytes());
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend_from_slice(&tiff);
        let seg = |m: u8, body: &[u8]| {
            let mut s = vec![0xFF, m];
            s.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
            s.extend_from_slice(body);
            s
        };
        [
            vec![0xFF, 0xD8],
            seg(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"),
            seg(0xE1, &exif),
            seg(
                0xE1,
                b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>Declan</x:xmpmeta>",
            ),
            seg(0xE2, b"ICC_PROFILE\0\x01\x01colours"),
            seg(0xED, b"Photoshop 3.0\0IPTC Declan"),
            seg(0xFE, b"taken at home"),
            seg(0xDB, &[0u8; 65]),
            seg(0xC0, &[8, 0, 1, 0, 1, 1, 1, 0x11, 0]),
            seg(0xDA, &[1, 1, 0, 0, 0x3f, 0]),
            vec![0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56],
            vec![0xFF, 0xD9],
            b"trailer: serial 12345".to_vec(),
        ]
        .concat()
    }

    #[test]
    fn a_jpeg_loses_everything_but_the_picture_and_which_way_up() {
        let j = sample_jpeg(6);
        assert_eq!(plenty_photo::exif::read(&j).unwrap().orientation, Some(6));
        let (out, outcome) = strip_bytes(&j, "IMG.jpg").unwrap();
        assert_eq!(outcome, Outcome::Cleaned);
        for gone in [&b"Declan"[..], b"taken at home", b"serial", b"xmpmeta"] {
            assert!(!has(&out, gone));
        }
        assert!(has(&out, b"ICC_PROFILE") && has(&out, b"JFIF"));
        assert!(has(
            &out,
            &[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0xFF, 0xD9]
        ));
        assert!(out.ends_with(&[0xFF, 0xD9]));
        let d = plenty_photo::exif::read(&out).unwrap();
        assert_eq!((d.orientation, d.place), (Some(6), None));
        // again: nothing more to take out
        let (again, outcome) = strip_bytes(&out, "IMG.jpg").unwrap();
        assert_eq!(again, out);
        assert_eq!(outcome, Outcome::Cleaned);
    }

    #[test]
    fn an_upright_jpeg_gets_no_exif_at_all() {
        let (out, _) = strip_bytes(&sample_jpeg(1), "x.jpg").unwrap();
        assert!(!has(&out, b"Exif"));
    }

    #[test]
    fn broken_pictures_are_errors_not_crashes() {
        let j = sample_jpeg(1);
        for cut in [3, 10, 40, j.len() - 30] {
            assert!(strip_bytes(&j[..cut], "x.jpg").is_err(), "{cut}");
        }
        assert!(strip_bytes(b"\xff\xd8\xff\xe1\x00\x01", "x.jpg").is_err());
        assert!(strip_bytes(b"\x89PNG\r\n\x1a\n\0\0\0\xffIDAT", "x.png").is_err());
        assert!(strip_bytes(b"RIFF\xff\0\0\0WEBPVP8 ", "x.webp").is_err());
        assert!(strip_bytes(b"%PDF-1.4 nothing", "x.pdf").is_err());
        assert!(strip_bytes(b"PK\x03\x04 nothing", "x.docx").is_err());
    }

    #[test]
    fn a_webp_loses_exif_and_xmp_and_keeps_its_size_right() {
        let chunk = |c: &[u8], body: &[u8]| {
            let mut v = c.to_vec();
            v.extend_from_slice(&(body.len() as u32).to_le_bytes());
            v.extend_from_slice(body);
            if body.len() % 2 == 1 {
                v.push(0);
            }
            v
        };
        let body = [
            b"WEBP".to_vec(),
            chunk(b"VP8X", &[0x0C | 0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            chunk(b"VP8 ", b"picture"),
            chunk(b"EXIF", b"GPS Declan"),
            chunk(b"XMP ", b"<xmp>Declan</xmp>"),
        ]
        .concat();
        let mut w = b"RIFF".to_vec();
        w.extend_from_slice(&(body.len() as u32).to_le_bytes());
        w.extend_from_slice(&body);
        let (out, outcome) = strip_bytes(&w, "x.webp").unwrap();
        assert_eq!(outcome, Outcome::Cleaned);
        assert!(!has(&out, b"Declan"));
        let riff = u32::from_le_bytes([out[4], out[5], out[6], out[7]]) as usize;
        assert_eq!(riff + 8, out.len());
        // VP8X's flags: alpha kept, EXIF and XMP cleared
        assert_eq!(out[20], 0x10);
        assert!(has(&out, b"picture"));
    }

    #[test]
    fn a_pdf_loses_its_details_and_xmp() {
        use lopdf::{dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let info = doc.add_object(dictionary! {
            "Author" => Object::string_literal("Declan Plenty"),
            "Producer" => Object::string_literal("Secret Program"),
        });
        let xmp = doc.add_object(Stream::new(
            dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
            b"<x:xmpmeta>Declan Plenty</x:xmpmeta>".to_vec(),
        ));
        let pages = doc.new_object_id();
        let page = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages });
        doc.objects.insert(
            pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog", "Pages" => pages, "Metadata" => xmp,
        });
        doc.trailer.set("Root", catalog);
        doc.trailer.set("Info", info);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        assert!(has(&bytes, b"Declan Plenty"));
        let (out, outcome) = strip_bytes(&bytes, "x.pdf").unwrap();
        assert_eq!(outcome, Outcome::Cleaned);
        assert!(!has(&out, b"Declan") && !has(&out, b"Secret Program"));
        let back = Document::load_mem(&out).unwrap();
        assert_eq!(back.get_pages().len(), 1);
    }

    fn sample_docx(core: &str) -> Vec<u8> {
        use zip::write::SimpleFileOptions;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let stored =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        z.start_file("[Content_Types].xml", stored).unwrap();
        z.write_all(b"<Types/>").unwrap();
        z.start_file("docProps/core.xml", SimpleFileOptions::default())
            .unwrap();
        z.write_all(core.as_bytes()).unwrap();
        z.start_file("docProps/app.xml", SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"<Properties><Company>Plenty Pty Ltd</Company></Properties>")
            .unwrap();
        z.start_file("word/document.xml", SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"<w:document>Our plan</w:document>").unwrap();
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn an_office_files_details_are_emptied_and_the_rest_kept() {
        let d =
            sample_docx("<cp:coreProperties><dc:creator>Declan</dc:creator></cp:coreProperties>");
        let (out, outcome) = strip_bytes(&d, "Plan.docx").unwrap();
        assert_eq!(outcome, Outcome::Cleaned);
        let mut z = zip::ZipArchive::new(Cursor::new(out)).unwrap();
        let read = |z: &mut zip::ZipArchive<Cursor<Vec<u8>>>, n: &str| {
            let mut s = String::new();
            z.by_name(n).unwrap().read_to_string(&mut s).unwrap();
            s
        };
        assert!(!read(&mut z, "docProps/core.xml").contains("Declan"));
        assert!(!read(&mut z, "docProps/app.xml").contains("Plenty Pty"));
        assert_eq!(
            read(&mut z, "word/document.xml"),
            "<w:document>Our plan</w:document>"
        );
        // the first entry stays first and stored (OpenDocument's mimetype rule)
        assert_eq!(
            z.by_index(0).unwrap().name().unwrap(),
            "[Content_Types].xml"
        );
        assert_eq!(
            z.by_index(0).unwrap().compression(),
            zip::CompressionMethod::Stored
        );
    }

    #[test]
    fn other_files_go_as_they_are() {
        let (out, outcome) = strip_bytes(b"just some words", "notes.txt").unwrap();
        assert_eq!(outcome, Outcome::NotSupported);
        assert_eq!(out, b"just some words");
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.mp4"), dir.path().join("b.mp4"));
        std::fs::write(&a, b"\0\0\0\x18ftypmp42").unwrap();
        assert_eq!(strip_file(&a, &b, "a.mp4").unwrap(), Outcome::NotSupported);
        assert_eq!(std::fs::read(&b).unwrap(), b"\0\0\0\x18ftypmp42");
    }
}
