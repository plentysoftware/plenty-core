//! Gapless: the silence an encoder adds at a song's start (its delay) and end (its padding), so songs that run into
//! each other join with no gap and no click. Read from where each format keeps it: the LAME tag after an MP3's Xing or
//! Info header, iTunes' `iTunSMPB` (AAC and ALAC from iTunes and most encoders), and the MP4 edit list (`elst`).
//! FLAC, Vorbis, Opus (whose own pre-skip the decoder handles) and WAV need nothing.

/// What to cut from a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Trim {
    /// Frames to drop at the start.
    pub delay: u64,
    /// Frames to drop at the end.
    pub padding: u64,
    /// The song's real length in frames, when the format says (wins over `padding`).
    pub frames: Option<u64>,
}

/// The decoder's own delay for MP3 (529 frames: the MDCT's), added to the LAME tag's encoder delay.
pub const MP3_DECODER_DELAY: u64 = 529;

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The LAME tag's delay and padding, from an MP3's start (an ID3v2 tag before it is skipped).
pub fn mp3(head: &[u8]) -> Option<Trim> {
    let mut at = 0usize;
    if head.get(0..3) == Some(b"ID3") {
        let s: [u8; 4] = head.get(6..10)?.try_into().ok()?;
        let size = s
            .iter()
            .fold(0usize, |n, b| (n << 7) | usize::from(b & 0x7f));
        at = 10 + size;
    }
    // the first frame
    let limit = head.len().min(at + 64 * 1024);
    let mut frame = None;
    let mut i = at;
    while i + 4 <= limit {
        if head.get(i) == Some(&0xff) && head.get(i + 1).map(|b| b & 0xe0 == 0xe0).unwrap_or(false)
        {
            frame = Some(i);
            break;
        }
        i += 1;
    }
    let f = frame?;
    let window = head.get(f..(f + 200).min(head.len()))?;
    let tag = window
        .windows(4)
        .position(|w| w == b"Xing" || w == b"Info")?;
    let xing = f + tag;
    let flags = be32(head, xing + 4)?;
    let mut p = xing + 8;
    let mut frames_count = None;
    if flags & 1 != 0 {
        frames_count = be32(head, p);
        p += 4;
    }
    if flags & 2 != 0 {
        p += 4;
    }
    if flags & 4 != 0 {
        p += 100;
    }
    if flags & 8 != 0 {
        p += 4;
    }
    // the LAME extension: 9 bytes of encoder name, then 12 more bytes, then 3 bytes of delay and padding (12 bits each)
    let lame = head.get(p..p + 24)?;
    if !(lame.starts_with(b"LAME")
        || lame.starts_with(b"Lavc")
        || lame.starts_with(b"Lavf")
        || lame.starts_with(b"L3.9"))
    {
        return Some(Trim {
            delay: MP3_DECODER_DELAY,
            padding: 0,
            frames: None,
        });
    }
    let [d0, d1, d2]: [u8; 3] = head.get(p + 21..p + 24)?.try_into().ok()?;
    let delay = (u64::from(d0) << 4) | (u64::from(d1) >> 4);
    let padding = ((u64::from(d1) & 0x0f) << 8) | u64::from(d2);
    let _ = frames_count;
    Some(Trim {
        delay: delay + MP3_DECODER_DELAY,
        padding: padding.saturating_sub(MP3_DECODER_DELAY),
        frames: None,
    })
}

/// iTunes' `iTunSMPB` comment (" 00000000 00000840 000001CA 00000000001CC5F6 …"): delay, padding, real length.
pub fn itunsmpb(text: &str) -> Option<Trim> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    let hex = |i: usize| parts.get(i).and_then(|p| u64::from_str_radix(p, 16).ok());
    let (delay, padding, frames) = (hex(1)?, hex(2)?, hex(3)?);
    Some(Trim {
        delay,
        padding,
        frames: (frames > 0).then_some(frames),
    })
}

/// Finds a box by its path inside MP4 bytes (`moov/trak/edts/elst`): the box's body.
fn find_box<'a>(b: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    let (first, rest) = path.split_first()?;
    let mut at = 0usize;
    while at + 8 <= b.len() {
        let size = be32(b, at)? as usize;
        let kind = b.get(at + 4..at + 8)?;
        let (header, size) = match size {
            1 => (16, be64(b, at + 8)? as usize),
            0 => (8, b.len() - at),
            s => (8, s),
        };
        if size < header {
            return None;
        }
        let body = b.get(at + header..(at + size).min(b.len()))?;
        if kind == &first[..] {
            return if rest.is_empty() {
                Some(body)
            } else {
                find_box(body, rest)
            };
        }
        at += size;
    }
    None
}

/// The MP4 edit list's first entry: (segment length in the movie's time scale, media start in the track's).
pub fn mp4_edit(moov_or_file: &[u8]) -> Option<(u64, i64)> {
    let elst = find_box(moov_or_file, &[b"moov", b"trak", b"edts", b"elst"])
        .or_else(|| find_box(moov_or_file, &[b"trak", b"edts", b"elst"]))?;
    let version = *elst.first()?;
    let count = be32(elst, 4)?;
    if count == 0 {
        return None;
    }
    if version == 1 {
        Some((be64(elst, 8)?, be64(elst, 16)? as i64))
    } else {
        Some((u64::from(be32(elst, 8)?), i64::from(be32(elst, 12)? as i32)))
    }
}

/// The trim from an MP4's edit list: the start to skip, and the real length (both in the track's frames, when the
/// track's time scale is its sample rate, as for AAC). `movie_scale`: mvhd's; `track_scale`: the audio track's.
pub fn mp4_trim(moov_or_file: &[u8], movie_scale: u32, track_scale: u32) -> Option<Trim> {
    let (seg, start) = mp4_edit(moov_or_file)?;
    if start < 0 || movie_scale == 0 {
        return None;
    }
    let frames = seg * u64::from(track_scale) / u64::from(movie_scale);
    Some(Trim {
        delay: start as u64,
        padding: 0,
        frames: Some(frames),
    })
}

/// A box's time scale (mvhd's or mdhd's: version 0 keeps it after 12 bytes, version 1 after 20).
fn time_scale(body: &[u8]) -> Option<u32> {
    match body.first()? {
        1 => be32(body, 20),
        _ => be32(body, 12),
    }
}

/// iTunes' `iTunSMPB` text, wherever it sits in an MP4's tags (the `----` box's `data`, after its type and locale).
fn itunsmpb_in(b: &[u8]) -> Option<&str> {
    let at = b.windows(8).position(|w| w == b"iTunSMPB")?;
    let rest = b.get(at + 8..(at + 64).min(b.len()))?;
    let data = rest.windows(4).position(|w| w == b"data")?;
    let start = at + 8 + data + 12;
    let text = b.get(start..(start + 160).min(b.len()))?;
    let end = text
        .iter()
        .position(|c| !(c.is_ascii_hexdigit() || *c == b' '))
        .unwrap_or(text.len());
    std::str::from_utf8(text.get(..end)?).ok()
}

/// An MP4's (AAC, ALAC) trim: `iTunSMPB` first, else the edit list with the movie's and the sound track's time
/// scales. None when its tags aren't in `b` (a file with its index at the end, read from the start).
pub fn mp4(b: &[u8]) -> Option<Trim> {
    if let Some(t) = itunsmpb_in(b).and_then(itunsmpb) {
        return Some(t);
    }
    let movie = find_box(b, &[b"moov", b"mvhd"]).and_then(time_scale)?;
    let track = find_box(b, &[b"moov", b"trak", b"mdia", b"mdhd"]).and_then(time_scale)?;
    mp4_trim(b, movie, track)
}

/// A song's trim from its first bytes and its kind (`mp3`, `m4a`…; a type like `audio/mp4` works too).
pub fn of(head: &[u8], kind: &str) -> Trim {
    let k = kind.to_ascii_lowercase();
    let k = k.rsplit(['/', '.']).next().unwrap_or("");
    match k {
        "mp3" | "mpeg" => mp3(head),
        "m4a" | "mp4" | "m4b" | "aac" | "alac" | "x-m4a" => mp4(head),
        _ => None,
    }
    .unwrap_or_default()
}

/// Cuts a stream of pieces to its trim, as they come: the delay off the front, and everything after the real length
/// (or the padding, which needs the end held back until it's known).
#[derive(Debug, Clone)]
pub struct Trimmer {
    channels: usize,
    skip: u64,
    left: Option<u64>,
    padding: usize,
    held: Vec<f32>,
}

impl Trimmer {
    /// A trimmer for sound with `channels`.
    pub fn new(trim: Trim, channels: usize) -> Trimmer {
        let channels = channels.max(1);
        Trimmer {
            channels,
            skip: trim.delay,
            left: trim.frames,
            padding: if trim.frames.is_some() {
                0
            } else {
                trim.padding as usize * channels
            },
            held: Vec::new(),
        }
    }

    /// One decoded piece in; what may play now out.
    pub fn push(&mut self, piece: &[f32]) -> Vec<f32> {
        let mut p = piece;
        if self.skip > 0 {
            let drop = (self.skip as usize * self.channels).min(p.len());
            self.skip -= (drop / self.channels) as u64;
            p = p.get(drop..).unwrap_or(&[]);
        }
        let mut out: Vec<f32> = if self.padding > 0 {
            self.held.extend_from_slice(p);
            let ready = self.held.len().saturating_sub(self.padding);
            self.held.drain(..ready).collect()
        } else {
            p.to_vec()
        };
        if let Some(left) = self.left.as_mut() {
            let max = *left as usize * self.channels;
            out.truncate(max);
            *left -= (out.len() / self.channels) as u64;
        }
        out
    }

    /// The song ended: the padding held back is dropped.
    pub fn finish(&mut self) {
        self.held.clear();
    }

    /// After a seek: nothing more is cut at the start.
    pub fn seeked(&mut self) {
        self.skip = 0;
        self.held.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn itunes_comment() {
        let t = itunsmpb(" 00000000 00000840 000001CA 00000000001CC5F6 00000000 00000000").unwrap();
        assert_eq!(
            t,
            Trim {
                delay: 0x840,
                padding: 0x1ca,
                frames: Some(0x1cc5f6)
            }
        );
        assert!(itunsmpb("rubbish").is_none());
    }

    #[test]
    fn lame_tag() {
        let mut b = vec![0u8; 400];
        b[0] = 0xff;
        b[1] = 0xfb;
        let x = 36;
        b[x..x + 4].copy_from_slice(b"Info");
        b[x + 4..x + 8].copy_from_slice(&1u32.to_be_bytes()); // frames only
        b[x + 8..x + 12].copy_from_slice(&100u32.to_be_bytes());
        let l = x + 12;
        b[l..l + 9].copy_from_slice(b"LAME3.100");
        // delay 576, padding 1200: 0x240, 0x4B0 → 24 04 B0
        b[l + 21] = 0x24;
        b[l + 22] = 0x04;
        b[l + 23] = 0xb0;
        let t = mp3(&b).unwrap();
        assert_eq!(t.delay, 576 + MP3_DECODER_DELAY);
        assert_eq!(t.padding, 1200 - MP3_DECODER_DELAY);
    }

    #[test]
    fn edit_list() {
        // moov > trak > edts > elst, version 0, one entry: 441000 in the movie scale, starting at 2112
        let elst: Vec<u8> = [
            vec![0, 0, 0, 0],
            1u32.to_be_bytes().to_vec(),
            441_000u32.to_be_bytes().to_vec(),
            2112u32.to_be_bytes().to_vec(),
            vec![0, 1, 0, 0],
        ]
        .concat();
        let wrap = |kind: &[u8; 4], body: Vec<u8>| {
            [
                ((body.len() + 8) as u32).to_be_bytes().to_vec(),
                kind.to_vec(),
                body,
            ]
            .concat()
        };
        let file = wrap(b"moov", wrap(b"trak", wrap(b"edts", wrap(b"elst", elst))));
        assert_eq!(mp4_edit(&file), Some((441_000, 2112)));
        let t = mp4_trim(&file, 44_100, 44_100).unwrap();
        assert_eq!((t.delay, t.frames), (2112, Some(441_000)));
    }

    #[test]
    fn mp4_tags_and_kinds() {
        let wrap = |kind: &[u8; 4], body: Vec<u8>| {
            [
                ((body.len() + 8) as u32).to_be_bytes().to_vec(),
                kind.to_vec(),
                body,
            ]
            .concat()
        };
        let text = b" 00000000 00000840 000001CA 00000000001CC5F6 00000000".to_vec();
        let data = wrap(b"data", [vec![0, 0, 0, 1, 0, 0, 0, 0], text].concat());
        let name = wrap(b"name", [vec![0, 0, 0, 0], b"iTunSMPB".to_vec()].concat());
        let file = wrap(b"moov", wrap(b"udta", [name, data].concat()));
        assert_eq!(of(&file, "audio/mp4").delay, 0x840);
        assert_eq!(of(&file, "song.m4a").frames, Some(0x1cc5f6));
        assert_eq!(of(&file, "flac"), Trim::default());

        // no iTunSMPB: the edit list, with mvhd's and mdhd's scales (version 0)
        let scale = |s: u32| [vec![0u8; 12], s.to_be_bytes().to_vec(), vec![0u8; 8]].concat();
        let elst: Vec<u8> = [
            vec![0, 0, 0, 0],
            1u32.to_be_bytes().to_vec(),
            1000u32.to_be_bytes().to_vec(),
            1024u32.to_be_bytes().to_vec(),
            vec![0, 1, 0, 0],
        ]
        .concat();
        let trak = wrap(
            b"trak",
            [
                wrap(b"edts", wrap(b"elst", elst)),
                wrap(b"mdia", wrap(b"mdhd", scale(44_100))),
            ]
            .concat(),
        );
        let file = wrap(b"moov", [wrap(b"mvhd", scale(1000)), trak].concat());
        let t = of(&file, "m4a");
        assert_eq!((t.delay, t.frames), (1024, Some(44_100)));
    }

    #[test]
    fn trimming_as_it_streams() {
        // 2 channels; 3 frames of delay, 2 of padding; pieces of 4 frames
        let mut t = Trimmer::new(
            Trim {
                delay: 3,
                padding: 2,
                frames: None,
            },
            2,
        );
        let mut out = Vec::new();
        for n in 0..3 {
            let piece: Vec<f32> = (0..8).map(|i| (n * 8 + i) as f32).collect();
            out.extend(t.push(&piece));
        }
        t.finish();
        // 12 frames in: 3 cut at the front, 2 at the end → 7 frames
        assert_eq!(out.len(), 14);
        assert_eq!(out[0], 6.0);
        assert_eq!(*out.last().unwrap(), 19.0);
        let mut t = Trimmer::new(
            Trim {
                delay: 1,
                padding: 0,
                frames: Some(2),
            },
            1,
        );
        assert_eq!(t.push(&[0.0, 1.0, 2.0, 3.0]), vec![1.0, 2.0]);
        assert!(t.push(&[4.0]).is_empty());
    }
}
