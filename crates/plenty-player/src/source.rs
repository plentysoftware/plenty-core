//! Songs read with `plenty-audio` (symphonia): a file on the phone, a song Android's media library opened, or one
//! still downloading ([`plenty_audio::growing`]), each with its gapless trim read from its first bytes. Behind the
//! `decode` feature, so the player's own tests need no decoder.

use std::io::{Read, Seek, SeekFrom};

use plenty_audio::decode::Decoder;

use crate::engine::Song;
use crate::gapless::{self, Trim};

/// How much of a song's start is read for its trim (an MP3's LAME tag, an MP4's index at the front).
pub const HEAD: usize = 256 * 1024;

/// A song decoded by symphonia.
pub struct Decoded {
    d: Decoder,
    // the first piece, read early when the file doesn't say its channels
    first: Option<Vec<i16>>,
}

impl Decoded {
    /// Opens a song from anything that reads and seeks; `kind` is its extension or type (`flac`, `audio/mp4`).
    /// Its trim comes back with it.
    pub fn open(
        mut src: impl Read + Seek + Send + Sync + 'static,
        len: Option<u64>,
        kind: &str,
    ) -> Result<(Decoded, Trim), String> {
        let mut head = Vec::with_capacity(HEAD);
        (&mut src)
            .take(HEAD as u64)
            .read_to_end(&mut head)
            .map_err(|e| e.to_string())?;
        src.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        let trim = gapless::of(&head, kind);
        let ext = ext_of(kind);
        let mut d = Decoder::from_reader(src, len, ext).map_err(|e| e.to_string())?;
        let mut first = None;
        if d.channels() == 0 {
            first = d.next_piece().map_err(|e| e.to_string())?;
        }
        Ok((Decoded { d, first }, trim))
    }

    /// Opens a file.
    pub fn open_file(path: &std::path::Path) -> Result<(Decoded, Trim), String> {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let len = f.metadata().ok().map(|m| m.len());
        let kind = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_string();
        Decoded::open(f, len, &kind)
    }
}

/// The extension symphonia's guess wants, from an extension or a type.
fn ext_of(kind: &str) -> Option<&'static str> {
    let k = kind.to_ascii_lowercase();
    let k = k.rsplit(['/', '.']).next().unwrap_or("").to_string();
    Some(match k.as_str() {
        "mp3" | "mpeg" => "mp3",
        "m4a" | "mp4" | "m4b" | "aac" | "alac" | "x-m4a" => "m4a",
        "flac" | "x-flac" => "flac",
        "ogg" | "oga" | "vorbis" => "ogg",
        "wav" | "x-wav" | "wave" => "wav",
        "aif" | "aiff" | "x-aiff" => "aiff",
        "webm" | "mka" | "mkv" | "x-matroska" => "mka",
        _ => return None,
    })
}

fn to_f32(p: &[i16]) -> Vec<f32> {
    p.iter().map(|s| f32::from(*s) / 32_768.0).collect()
}

impl Song for Decoded {
    fn rate(&self) -> u32 {
        self.d.rate()
    }
    fn channels(&self) -> usize {
        self.d.channels().max(1)
    }
    fn frames(&self) -> Option<u64> {
        self.d.frames()
    }
    fn next_piece(&mut self) -> Result<Option<Vec<f32>>, String> {
        if let Some(p) = self.first.take() {
            return Ok(Some(to_f32(&p)));
        }
        Ok(self
            .d
            .next_piece()
            .map_err(|e| e.to_string())?
            .map(|p| to_f32(&p)))
    }
    fn seek_ms(&mut self, ms: u64) -> Result<(), String> {
        self.first = None;
        self.d.seek_ms(ms).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV of a 440 Hz tone, 16-bit stereo.
    fn wav(rate: u32, frames: usize) -> Vec<u8> {
        let data = frames * 4;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&((36 + data) as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 4).to_le_bytes());
        b.extend_from_slice(&4u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data as u32).to_le_bytes());
        for i in 0..frames {
            let v = ((i as f64 * 440.0 * std::f64::consts::TAU / f64::from(rate)).sin() * 8000.0)
                as i16;
            b.extend_from_slice(&v.to_le_bytes());
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn plays_a_song_while_it_downloads() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("plenty-player-src-{}", std::process::id()));
        let bytes = wav(48_000, 48_000);
        let (mut w, r) = plenty_audio::growing::create(&dir.join("s.part")).unwrap();
        let feed = std::thread::spawn(move || {
            for c in bytes.chunks(4096) {
                w.write_all(c).unwrap();
            }
            w.finish();
        });
        let (song, trim) = Decoded::open(r, None, "audio/wav").unwrap();
        assert_eq!(trim, Trim::default());
        let mut e = crate::engine::Engine::new(48_000);
        e.play_now(
            Box::new(song),
            crate::engine::SongInfo {
                id: "a".into(),
                ..Default::default()
            },
        );
        let mut out = vec![0.0f32; 96_000 + 2_000];
        e.fill(&mut out);
        feed.join().unwrap();
        let loud = out.iter().filter(|x| x.abs() > 0.01).count();
        assert!(loud > 50_000, "{loud} {:?}", e.events());
        let ev = e.events();
        assert!(ev.contains(&crate::engine::Event::Finished), "{ev:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kinds() {
        assert_eq!(ext_of("audio/flac"), Some("flac"));
        assert_eq!(ext_of("song.M4A"), Some("m4a"));
        assert_eq!(ext_of("opus"), None);
    }
}
