//! A photo's details from its EXIF (JPEG's APP1 block, or a TIFF-shaped file such as DNG), and taking out where it
//! was taken. Our own reading of TIFF's entries: every offset is checked, so a broken file gives nothing, never a
//! crash.
//!
//! Taking out the location (Plenty Gallery's handover §10, "a copy without GPS is made for sending; the picture
//! itself is never changed or shrunk") blanks the GPS block in place: its entries and their values become zeros
//! and it lists none, so the file keeps its size and every other byte, and every reader sees no location.

/// What a photo's EXIF says (each part only when it's there).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    /// When it was taken, as the camera wrote it: (year, month, day, hour, minute, second), the camera's own clock.
    pub taken: Option<(i32, u32, u32, u32, u32, u32)>,
    /// The camera's offset from UTC when it was taken ("+10:00"), when the camera wrote one.
    pub offset: Option<String>,
    /// The camera's maker ("Google").
    pub make: Option<String>,
    /// The camera ("Pixel 9a").
    pub model: Option<String>,
    /// Which way up (EXIF's 1 to 8; 1 is upright).
    pub orientation: Option<u16>,
    /// The picture's width and height as the camera wrote them.
    pub size: Option<(u32, u32)>,
    /// Exposure time in seconds.
    pub exposure: Option<f64>,
    /// The f-number.
    pub f_number: Option<f64>,
    /// ISO.
    pub iso: Option<u32>,
    /// Focal length in mm.
    pub focal_mm: Option<f64>,
    /// Where it was taken: (latitude, longitude) in degrees, south and west below zero.
    pub place: Option<(f64, f64)>,
}

impl Details {
    /// The camera in words ("Google Pixel 9a"; the maker left out when the model already says it).
    pub fn camera(&self) -> Option<String> {
        let model = self
            .model
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty());
        let make = self
            .make
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty());
        match (make, model) {
            (Some(a), Some(m)) if m.to_lowercase().starts_with(&a.to_lowercase()) => {
                Some(m.to_string())
            }
            (Some(a), Some(m)) => Some(format!("{a} {m}")),
            (None, Some(m)) => Some(m.to_string()),
            (Some(a), None) => Some(a.to_string()),
            (None, None) => None,
        }
    }

    /// The camera's settings in words ("f/1.7 · 1/120 s · ISO 100 · 4.4 mm"), as 0.20.4's details showed them.
    pub fn settings_line(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(f) = self.f_number.filter(|f| *f > 0.0) {
            parts.push(format!("f/{}", trim_num(f)));
        }
        if let Some(e) = self.exposure.filter(|e| *e > 0.0) {
            if e < 1.0 {
                parts.push(format!("1/{} s", (1.0 / e).round() as i64));
            } else {
                parts.push(format!("{} s", trim_num(e)));
            }
        }
        if let Some(i) = self.iso.filter(|i| *i > 0) {
            parts.push(format!("ISO {i}"));
        }
        if let Some(m) = self.focal_mm.filter(|m| *m > 0.0) {
            parts.push(format!("{} mm", trim_num(m)));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }
}

fn trim_num(v: f64) -> String {
    let s = format!("{:.1}", v);
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

/// Where TIFF's data starts in `bytes`: inside a JPEG's EXIF block, or at 0 for a TIFF-shaped file.
pub fn tiff_start(bytes: &[u8]) -> Option<usize> {
    match bytes.get(0..4)? {
        [0x49, 0x49, 0x2A, 0x00] | [0x4D, 0x4D, 0x00, 0x2A] => return Some(0),
        _ => {}
    }
    if bytes.get(0..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut at = 2usize;
    loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            at += 2;
            continue;
        }
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if marker == 0xDA || marker == 0xD9 {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([
            *bytes.get(at + 2)?,
            *bytes.get(at + 3)?,
        ]));
        if len < 2 {
            return None;
        }
        if marker == 0xE1 && bytes.get(at + 4..at + 10)? == b"Exif\0\0" {
            return Some(at + 10);
        }
        at = at.checked_add(2 + len)?;
    }
}

#[derive(Clone, Copy)]
struct Tiff<'a> {
    b: &'a [u8],
    little: bool,
}

#[derive(Clone, Copy)]
struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    /// Where the entry's 4 value bytes are (from TIFF's start).
    at: usize,
}

impl<'a> Tiff<'a> {
    fn new(b: &'a [u8]) -> Option<Tiff<'a>> {
        let little = match b.get(0..2)? {
            b"II" => true,
            b"MM" => false,
            _ => return None,
        };
        let t = Tiff { b, little };
        if t.u16(2)? != 42 {
            return None;
        }
        Some(t)
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let s = self.b.get(at..at + 2)?;
        let a = [*s.first()?, *s.get(1)?];
        Some(if self.little {
            u16::from_le_bytes(a)
        } else {
            u16::from_be_bytes(a)
        })
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let s = self.b.get(at..at + 4)?;
        let a = [*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?];
        Some(if self.little {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        })
    }

    fn first_ifd(&self) -> Option<usize> {
        usize::try_from(self.u32(4)?).ok()
    }

    /// The entries of the block at `at` (at most 500: a broken count can't run away).
    fn entries(&self, at: usize) -> Vec<Entry> {
        let Some(n) = self.u16(at) else {
            return Vec::new();
        };
        (0..usize::from(n).min(500))
            .filter_map(|i| {
                let e = at + 2 + i * 12;
                Some(Entry {
                    tag: self.u16(e)?,
                    kind: self.u16(e + 2)?,
                    count: self.u32(e + 4)?,
                    at: e + 8,
                })
            })
            .collect()
    }

    fn size_of(kind: u16) -> usize {
        match kind {
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => 1,
        }
    }

    /// Where an entry's value is: in the entry when it fits in 4 bytes, else at its offset.
    fn value_at(&self, e: &Entry) -> Option<(usize, usize)> {
        let len = Self::size_of(e.kind).checked_mul(usize::try_from(e.count).ok()?)?;
        let at = if len <= 4 {
            e.at
        } else {
            usize::try_from(self.u32(e.at)?).ok()?
        };
        if at.checked_add(len)? > self.b.len() {
            return None;
        }
        Some((at, len))
    }

    fn text(&self, e: &Entry) -> Option<String> {
        let (at, len) = self.value_at(e)?;
        let s = self.b.get(at..at + len)?;
        let s: Vec<u8> = s.iter().copied().take_while(|c| *c != 0).collect();
        let t = String::from_utf8_lossy(&s).trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    }

    fn int(&self, e: &Entry) -> Option<u32> {
        let (at, _) = self.value_at(e)?;
        match e.kind {
            3 => self.u16(at).map(u32::from),
            4 | 9 => self.u32(at),
            1 | 7 => self.b.get(at).map(|v| u32::from(*v)),
            _ => None,
        }
    }

    fn rational(&self, at: usize, signed: bool) -> Option<f64> {
        let (n, d) = (self.u32(at)?, self.u32(at + 4)?);
        if d == 0 {
            return None;
        }
        Some(if signed {
            f64::from(n as i32) / f64::from(d as i32)
        } else {
            f64::from(n) / f64::from(d)
        })
    }

    fn real(&self, e: &Entry) -> Option<f64> {
        let (at, _) = self.value_at(e)?;
        match e.kind {
            5 => self.rational(at, false),
            10 => self.rational(at, true),
            _ => self.int(e).map(f64::from),
        }
    }

    fn degrees(&self, e: &Entry) -> Option<f64> {
        if e.kind != 5 || e.count < 3 {
            return None;
        }
        let (at, _) = self.value_at(e)?;
        let d = self.rational(at, false)?;
        let m = self.rational(at + 8, false).unwrap_or(0.0);
        let s = self.rational(at + 16, false).unwrap_or(0.0);
        Some(d + m / 60.0 + s / 3600.0)
    }
}

const EXIF_IFD: u16 = 0x8769;
const GPS_IFD: u16 = 0x8825;

fn date(text: &str) -> Option<(i32, u32, u32, u32, u32, u32)> {
    // "2026:12:12 09:41:07"
    let t = text.trim();
    let num = |a: usize, b: usize| t.get(a..b).and_then(|s| s.parse::<u32>().ok());
    let y = i32::try_from(num(0, 4)?).ok()?;
    let mo = num(5, 7)?;
    let d = num(8, 10)?;
    let h = num(11, 13).unwrap_or(0);
    let mi = num(14, 16).unwrap_or(0);
    let s = num(17, 19).unwrap_or(0);
    if y < 1900 || !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60
    {
        return None;
    }
    Some((y, mo, d, h, mi, s))
}

/// A photo's details from its bytes (the start of the file is enough: EXIF is near the start), or None when it has
/// no EXIF it can read.
pub fn read(bytes: &[u8]) -> Option<Details> {
    let start = tiff_start(bytes)?;
    let t = Tiff::new(bytes.get(start..)?)?;
    let ifd0 = t.entries(t.first_ifd()?);
    let mut d = Details::default();
    let mut exif_at = None;
    let mut gps_at = None;
    let mut plain_date = None;
    for e in &ifd0 {
        match e.tag {
            0x010F => d.make = t.text(e),
            0x0110 => d.model = t.text(e),
            0x0112 => d.orientation = t.int(e).and_then(|v| u16::try_from(v).ok()),
            0x0132 => plain_date = t.text(e).as_deref().and_then(date),
            EXIF_IFD => exif_at = t.int(e),
            GPS_IFD => gps_at = t.int(e),
            _ => {}
        }
    }
    let (mut w, mut h) = (None, None);
    if let Some(at) = exif_at.and_then(|v| usize::try_from(v).ok()) {
        for e in t.entries(at) {
            match e.tag {
                0x9003 => d.taken = t.text(&e).as_deref().and_then(date),
                0x9011 => d.offset = t.text(&e),
                0x829A => d.exposure = t.real(&e),
                0x829D => d.f_number = t.real(&e),
                0x8827 => d.iso = t.int(&e),
                0x920A => d.focal_mm = t.real(&e),
                0xA002 => w = t.int(&e),
                0xA003 => h = t.int(&e),
                _ => {}
            }
        }
    }
    if d.taken.is_none() {
        d.taken = plain_date;
    }
    if let (Some(w), Some(h)) = (w, h) {
        d.size = Some((w, h));
    }
    if let Some(at) = gps_at.and_then(|v| usize::try_from(v).ok()) {
        let (mut lat, mut lon, mut ns, mut ew) = (None, None, None, None);
        for e in t.entries(at) {
            match e.tag {
                1 => ns = t.text(&e),
                2 => lat = t.degrees(&e),
                3 => ew = t.text(&e),
                4 => lon = t.degrees(&e),
                _ => {}
            }
        }
        if let (Some(la), Some(lo)) = (lat, lon) {
            let la = if ns.as_deref() == Some("S") { -la } else { la };
            let lo = if ew.as_deref() == Some("W") { -lo } else { lo };
            if la.abs() <= 90.0 && lo.abs() <= 180.0 && !(la == 0.0 && lo == 0.0) {
                d.place = Some((la, lo));
            }
        }
    }
    Some(d)
}

/// Takes out where the photo was taken, in place: the GPS block's entries and the values they point to become
/// zeros, and it lists none. True when there was a location to take out (the bytes changed); false leaves the bytes
/// as they were (no EXIF, no GPS block, or a file this can't read: such files are sent as they are, as 0.20.4).
pub fn strip_location(bytes: &mut [u8]) -> bool {
    let Some(start) = tiff_start(bytes) else {
        return false;
    };
    let spans = {
        let Some(tiff) = bytes.get(start..) else {
            return false;
        };
        let Some(t) = Tiff::new(tiff) else {
            return false;
        };
        let Some(first) = t.first_ifd() else {
            return false;
        };
        let Some(gps) = t
            .entries(first)
            .iter()
            .find(|e| e.tag == GPS_IFD)
            .and_then(|e| t.int(e))
            .and_then(|v| usize::try_from(v).ok())
        else {
            return false;
        };
        let entries = t.entries(gps);
        if entries.is_empty() {
            return false;
        }
        let mut spans: Vec<(usize, usize)> = entries
            .iter()
            .filter_map(|e| t.value_at(e))
            .filter(|(_, len)| *len > 4)
            .collect();
        spans.push((gps, 2 + entries.len() * 12));
        spans
    };
    let mut changed = false;
    for (at, len) in spans {
        if let Some(s) = bytes.get_mut(start + at..start + at + len) {
            if s.iter().any(|b| *b != 0) {
                changed = true;
            }
            s.fill(0);
        }
    }
    changed
}

/// The orientation tag (IFD0).
const ORIENTATION: u16 = 0x0112;

/// EXIF's orientation after turning a photo a quarter to the right `quarters` times (negative: to the left), keeping
/// a mirrored photo mirrored: 1 → 6 → 3 → 8 → 1, and mirrored 2 → 7 → 4 → 5 → 2. Anything unknown counts as 1.
///
/// ```
/// use plenty_photo::exif::turned;
/// assert_eq!(turned(1, 1), 6);
/// assert_eq!(turned(6, -1), 1);
/// assert_eq!(turned(2, 2), 4);
/// ```
pub fn turned(now: u16, quarters: i32) -> u16 {
    const PLAIN: [u16; 4] = [1, 6, 3, 8];
    const MIRRORED: [u16; 4] = [2, 7, 4, 5];
    let (ring, at) = match (
        PLAIN.iter().position(|v| *v == now),
        MIRRORED.iter().position(|v| *v == now),
    ) {
        (Some(i), _) => (&PLAIN, i),
        (None, Some(i)) => (&MIRRORED, i),
        _ => (&PLAIN, 0),
    };
    let i = (at as i32 + quarters).rem_euclid(4) as usize;
    ring.get(i).copied().unwrap_or(1)
}

/// Where IFD0's orientation value is (from the file's start) and the reader, or None.
fn orientation_spot(bytes: &[u8]) -> Option<(usize, bool, u16)> {
    let start = tiff_start(bytes)?;
    let t = Tiff::new(bytes.get(start..)?)?;
    let e = t
        .entries(t.first_ifd()?)
        .into_iter()
        .find(|e| e.tag == ORIENTATION && e.kind == 3 && e.count == 1)?;
    let now = t.u16(e.at)?;
    Some((start + e.at, t.little, now))
}

/// Turns a photo by changing only its EXIF orientation, in place (Plenty Gallery's Turn: nothing in the picture is
/// encoded again). False when the file has no orientation entry to change (then the picture itself is turned).
pub fn turn_in_place(bytes: &mut [u8], quarters: i32) -> bool {
    let Some((at, little, now)) = orientation_spot(bytes) else {
        return false;
    };
    let v = turned(now, quarters);
    let b = if little {
        v.to_le_bytes()
    } else {
        v.to_be_bytes()
    };
    match bytes.get_mut(at..at + 2) {
        Some(s) => {
            s.copy_from_slice(&b);
            true
        }
        None => false,
    }
}

/// A JPEG's EXIF block (its whole APP1 segment, marker included), or None.
pub fn exif_segment(jpeg: &[u8]) -> Option<&[u8]> {
    let start = tiff_start(jpeg)?;
    // the segment starts 10 bytes before TIFF's start: FF E1, its length, "Exif\0\0"
    let seg = start.checked_sub(10)?;
    if start == 0 || jpeg.get(seg..seg + 2)? != [0xFF, 0xE1] {
        return None;
    }
    let len = usize::from(u16::from_be_bytes([
        *jpeg.get(seg + 2)?,
        *jpeg.get(seg + 3)?,
    ]));
    jpeg.get(seg..seg + 2 + len)
}

/// A newly made JPEG (an edited copy) with the original's EXIF block put back right after its start, upright (the
/// orientation set to 1, as the new picture is drawn the right way up), so the copy keeps its date taken, camera and
/// place. A JPEG that already has an EXIF block, or isn't a JPEG, comes back as it was.
pub fn with_exif(jpeg: &[u8], segment: &[u8]) -> Vec<u8> {
    if jpeg.get(0..2) != Some(&[0xFF, 0xD8][..]) || tiff_start(jpeg).is_some() {
        return jpeg.to_vec();
    }
    if segment.get(0..2) != Some(&[0xFF, 0xE1][..]) || segment.get(4..10) != Some(&b"Exif\0\0"[..])
    {
        return jpeg.to_vec();
    }
    let mut seg = segment.to_vec();
    // a stand-in JPEG start, so the orientation can be found inside the segment alone
    let mut probe = vec![0xFF, 0xD8];
    probe.extend_from_slice(&seg);
    if let Some((at, little, _)) = orientation_spot(&probe) {
        let b = if little {
            1u16.to_le_bytes()
        } else {
            1u16.to_be_bytes()
        };
        if let Some(s) = seg.get_mut(at - 2..at) {
            s.copy_from_slice(&b);
        }
    }
    let mut out = Vec::with_capacity(jpeg.len() + seg.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    out.extend_from_slice(&seg);
    out.extend_from_slice(jpeg.get(2..).unwrap_or_default());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A little-endian TIFF block written by hand: IFD0 (make, model, orientation, the Exif and GPS pointers), the
    /// Exif block (date taken, offset, exposure, f-number, ISO, focal length, size) and the GPS block (Brisbane).
    fn tiff() -> Vec<u8> {
        let mut b = vec![0u8; 400];
        b[0..2].copy_from_slice(b"II");
        b[2..4].copy_from_slice(&42u16.to_le_bytes());
        b[4..8].copy_from_slice(&8u32.to_le_bytes());
        let entry = |b: &mut Vec<u8>, at: usize, tag: u16, kind: u16, count: u32, value: u32| {
            b[at..at + 2].copy_from_slice(&tag.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&kind.to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&count.to_le_bytes());
            b[at + 8..at + 12].copy_from_slice(&value.to_le_bytes());
        };
        // IFD0 at 8: 5 entries
        b[8..10].copy_from_slice(&5u16.to_le_bytes());
        entry(&mut b, 10, 0x010F, 2, 7, 360); // make
        entry(&mut b, 22, 0x0110, 2, 9, 370); // model
        entry(&mut b, 34, 0x0112, 3, 1, 6); // turned
        entry(&mut b, 46, EXIF_IFD, 4, 1, 80);
        entry(&mut b, 58, GPS_IFD, 4, 1, 160);
        b[360..367].copy_from_slice(b"Google\0");
        b[370..379].copy_from_slice(b"Pixel 9a\0");
        // Exif at 80: 6 entries
        b[80..82].copy_from_slice(&6u16.to_le_bytes());
        entry(&mut b, 82, 0x9003, 2, 20, 230);
        entry(&mut b, 94, 0x829A, 5, 1, 260);
        entry(&mut b, 106, 0x829D, 5, 1, 268);
        entry(&mut b, 118, 0x8827, 3, 1, 100);
        entry(&mut b, 130, 0xA002, 4, 1, 4000);
        entry(&mut b, 142, 0xA003, 4, 1, 3000);
        b[230..250].copy_from_slice(b"2026:12:12 09:41:07\0");
        b[260..264].copy_from_slice(&1u32.to_le_bytes());
        b[264..268].copy_from_slice(&120u32.to_le_bytes());
        b[268..272].copy_from_slice(&17u32.to_le_bytes());
        b[272..276].copy_from_slice(&10u32.to_le_bytes());
        // GPS at 160: 4 entries (S, 27°28', E, 153°1')
        b[160..162].copy_from_slice(&4u16.to_le_bytes());
        entry(&mut b, 162, 1, 2, 2, u32::from(b'S'));
        entry(&mut b, 174, 2, 5, 3, 300);
        entry(&mut b, 186, 3, 2, 2, u32::from(b'E'));
        entry(&mut b, 198, 4, 5, 3, 330);
        for (at, v) in [
            (300, 27u32),
            (308, 28),
            (316, 0),
            (330, 153),
            (338, 1),
            (346, 0),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&1u32.to_le_bytes());
        }
        b
    }

    fn jpeg(tiff: &[u8]) -> Vec<u8> {
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
        let len = (tiff.len() + 8) as u16;
        j.extend_from_slice(&len.to_be_bytes());
        j.extend_from_slice(b"Exif\0\0");
        j.extend_from_slice(tiff);
        j.extend_from_slice(&[0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9]);
        j
    }

    #[test]
    fn details_from_a_jpeg() {
        let j = jpeg(&tiff());
        let d = read(&j).unwrap();
        assert_eq!(d.taken, Some((2026, 12, 12, 9, 41, 7)));
        assert_eq!(d.camera().as_deref(), Some("Google Pixel 9a"));
        assert_eq!(d.orientation, Some(6));
        assert_eq!(d.size, Some((4000, 3000)));
        assert_eq!(d.iso, Some(100));
        assert_eq!(
            d.settings_line().as_deref(),
            Some("f/1.7 · 1/120 s · ISO 100")
        );
        let (la, lo) = d.place.unwrap();
        assert!((la + 27.4667).abs() < 0.001, "{la}");
        assert!((lo - 153.0167).abs() < 0.001, "{lo}");
    }

    #[test]
    fn the_location_comes_out_and_nothing_else_changes() {
        let mut j = jpeg(&tiff());
        let before = j.clone();
        assert!(strip_location(&mut j));
        assert_eq!(j.len(), before.len());
        let d = read(&j).unwrap();
        assert_eq!(d.place, None);
        assert_eq!(d.taken, Some((2026, 12, 12, 9, 41, 7)));
        assert_eq!(d.camera().as_deref(), Some("Google Pixel 9a"));
        // the picture's bytes after the EXIF block are as they were
        assert_eq!(&j[j.len() - 9..], &before[before.len() - 9..]);
        // a second time: nothing left to take out
        assert!(!strip_location(&mut j));
    }

    #[test]
    fn turning_changes_only_the_orientation() {
        let mut j = jpeg(&tiff());
        let before = j.clone();
        assert!(turn_in_place(&mut j, 1));
        assert_eq!(read(&j).unwrap().orientation, Some(3));
        assert_eq!(j.len(), before.len());
        assert!(turn_in_place(&mut j, -2));
        assert_eq!(read(&j).unwrap().orientation, Some(1));
        let mut png = b"\x89PNG\r\n\x1a\n....".to_vec();
        assert!(!turn_in_place(&mut png, 1));
        assert_eq!(turned(5, 1), 2);
        assert_eq!(turned(0, 1), 6);
        assert_eq!(turned(8, 1), 1);
    }

    #[test]
    fn an_edited_copy_keeps_the_details_upright() {
        let original = jpeg(&tiff());
        let seg = exif_segment(&original).unwrap().to_vec();
        assert_eq!(&seg[0..2], &[0xFF, 0xE1]);
        let plain = vec![0xFF, 0xD8, 0xFF, 0xDA, 0, 2, 9, 9, 0xFF, 0xD9];
        let copy = with_exif(&plain, &seg);
        let d = read(&copy).unwrap();
        assert_eq!(d.orientation, Some(1));
        assert_eq!(d.taken, Some((2026, 12, 12, 9, 41, 7)));
        assert_eq!(&copy[copy.len() - 8..], &plain[2..]);
        // the original isn't changed, and a copy that has EXIF already stays as it is
        assert_eq!(read(&original).unwrap().orientation, Some(6));
        assert_eq!(with_exif(&copy, &seg), copy);
        assert_eq!(with_exif(b"nope", &seg), b"nope".to_vec());
        assert_eq!(exif_segment(&plain), None);
    }

    #[test]
    fn broken_and_plain_files_give_nothing() {
        assert_eq!(read(b""), None);
        assert_eq!(read(b"not a photo at all"), None);
        assert_eq!(read(&[0xFF, 0xD8, 0xFF, 0xDA, 0, 2]), None);
        let mut t = tiff();
        t[8] = 0xFF; // a count running far past the end
        t[9] = 0xFF;
        let _ = read(&jpeg(&t));
        let mut short = jpeg(&tiff());
        short.truncate(60);
        let _ = read(&short);
        let mut png = b"\x89PNG\r\n\x1a\n....".to_vec();
        assert!(!strip_location(&mut png));
    }

    #[test]
    fn a_tiff_shaped_file_reads_too() {
        let d = read(&tiff()).unwrap();
        assert_eq!(d.model.as_deref(), Some("Pixel 9a"));
    }

    #[test]
    fn camera_words() {
        let d = Details {
            make: Some("samsung".into()),
            model: Some("SM-S918B".into()),
            ..Default::default()
        };
        assert_eq!(d.camera().as_deref(), Some("samsung SM-S918B"));
        let d = Details {
            make: Some("Apple".into()),
            model: Some("Apple iPhone".into()),
            ..Default::default()
        };
        assert_eq!(d.camera().as_deref(), Some("Apple iPhone"));
        assert_eq!(Details::default().camera(), None);
        assert_eq!(Details::default().settings_line(), None);
    }
}
