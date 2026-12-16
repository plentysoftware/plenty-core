//! Reading sound files with `symphonia` (pure Rust): WAV, FLAC, MP3, and AAC (LC) in MP4 or M4A. The sound comes as
//! 16-bit samples (channels interleaved) a piece at a time, so a file of any length is never held whole. AMR-WB (3GP)
//! and HE-AAC aren't read here: the shell reads those with the phone's own decoder.

use std::io::Cursor;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

use crate::AudioError;

/// Anything that can be read and moved about in, as symphonia wants it.
struct Source<R> {
    inner: R,
    len: Option<u64>,
}

impl<R: std::io::Read> std::io::Read for Source<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
}

impl<R: std::io::Seek> std::io::Seek for Source<R> {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(to)
    }
}

impl<R: std::io::Read + std::io::Seek + Send + Sync> MediaSource for Source<R> {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        self.len
    }
}

/// A sound file being read.
pub struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    rate: u32,
    channels: usize,
    frames: Option<u64>,
    /// Frames to drop after a seek (the reader lands at or before the place asked for).
    skip: u64,
    /// The time base's ticks to frames, after a seek.
    want_frame: Option<u64>,
    time_base: Option<symphonia::core::units::TimeBase>,
    scratch: Vec<i16>,
}

impl Decoder {
    /// Opens a file. `ext` ("m4a", "mp3"…) helps it guess.
    pub fn open(path: &std::path::Path) -> Result<Decoder, AudioError> {
        let f = std::fs::File::open(path)?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase);
        Decoder::from_source(Box::new(f), ext.as_deref())
    }

    /// Reads from an open file (a song Android's media library handed over), or anything else that can be read and
    /// moved about in, such as a song still coming in over the network ([`crate::growing`]). `len`: its whole size, when
    /// known.
    pub fn from_reader(
        src: impl std::io::Read + std::io::Seek + Send + Sync + 'static,
        len: Option<u64>,
        ext: Option<&str>,
    ) -> Result<Decoder, AudioError> {
        Decoder::from_source(Box::new(Source { inner: src, len }), ext)
    }

    /// Reads sound held in memory (tests, small pieces).
    pub fn from_bytes(bytes: Vec<u8>, ext: Option<&str>) -> Result<Decoder, AudioError> {
        Decoder::from_source(Box::new(Cursor::new(bytes)), ext)
    }

    fn from_source(src: Box<dyn MediaSource>, ext: Option<&str>) -> Result<Decoder, AudioError> {
        let mss = MediaSourceStream::new(src, Default::default());
        let mut hint = Hint::new();
        if let Some(e) = ext {
            hint.with_extension(e);
        }
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|_| AudioError::NotSound)?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or(AudioError::NotSound)?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or(AudioError::NotSound)?;
        let rate = params.sample_rate.ok_or(AudioError::NotSound)?;
        let channels = params.channels.as_ref().map(|c| c.count()).unwrap_or(0);
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|_| AudioError::NotSound)?;
        let frames = track.num_frames.filter(|n| *n > 0);
        let id = track.id;
        let time_base = track.time_base;
        Ok(Decoder {
            format,
            decoder,
            track: id,
            rate,
            channels,
            frames,
            skip: 0,
            want_frame: None,
            time_base,
            scratch: Vec::new(),
        })
    }

    /// Samples a second.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Channels (0 until the first piece when the file doesn't say).
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// The length in frames, when the file says.
    pub fn frames(&self) -> Option<u64> {
        self.frames
    }

    /// The length in milliseconds, when the file says.
    pub fn ms(&self) -> Option<u64> {
        self.frames.map(|f| crate::ms_of(f, self.rate))
    }

    /// The next piece of sound, or None at the end. A damaged piece is skipped.
    pub fn next_piece(&mut self) -> Result<Option<Vec<i16>>, AudioError> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(None),
                // the end of a file cut short, or a damaged end: what was read is kept
                Err(_) => return Ok(None),
            };
            if packet.track_id != self.track {
                continue;
            }
            if let (Some(want), Some(tb)) = (self.want_frame.take(), self.time_base) {
                let at = tb
                    .calc_time(packet.pts)
                    .map(|t| {
                        (t.as_micros().max(0) as u64).saturating_mul(u64::from(self.rate))
                            / 1_000_000
                    })
                    .unwrap_or(want);
                self.skip = want.saturating_sub(at);
            }
            match self.decoder.decode(&packet) {
                Ok(buf) => {
                    let n = buf.samples_interleaved();
                    if n == 0 {
                        continue;
                    }
                    let mut tmp = std::mem::take(&mut self.scratch);
                    tmp.resize(n, 0);
                    buf.copy_to_slice_interleaved(&mut tmp[..]);
                    let ch = buf.spec().channels().count().max(1);
                    self.channels = ch;
                    let mut out = tmp;
                    if self.skip > 0 {
                        let drop = (self.skip as usize).min(out.len() / ch);
                        out.drain(..drop * ch);
                        self.skip -= drop as u64;
                        if out.is_empty() {
                            continue;
                        }
                    }
                    return Ok(Some(out));
                }
                Err(Error::DecodeError(_)) => continue,
                Err(_) => return Err(AudioError::NotSound),
            }
        }
    }

    /// Moves to `ms` from the start: the next piece starts there.
    pub fn seek_ms(&mut self, ms: u64) -> Result<(), AudioError> {
        let time = Time::from_millis(i64::try_from(ms).unwrap_or(i64::MAX));
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track),
                },
            )
            .map_err(|_| AudioError::NotSound)?;
        self.decoder.reset();
        self.want_frame = Some(crate::frames_of(ms, self.rate));
        self.skip = 0;
        Ok(())
    }
}

/// What a sound file is, from the file itself (for an imported or recovered recording's details).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// Samples a second.
    pub rate: u32,
    /// Channels.
    pub channels: usize,
    /// Its length in milliseconds (worked out by reading it through when the file doesn't say).
    pub ms: u64,
}

/// Reads a file's rate, channels and length. A file cut short is read to its last whole piece.
pub fn info(path: &std::path::Path) -> Result<Info, AudioError> {
    let mut d = Decoder::open(path)?;
    let ms = match d.ms() {
        Some(ms) => ms,
        None => {
            let mut frames = 0u64;
            while let Some(p) = d.next_piece()? {
                frames += (p.len() / d.channels().max(1)) as u64;
            }
            crate::ms_of(frames, d.rate())
        }
    };
    if d.channels() == 0 {
        let _ = d.next_piece()?;
    }
    Ok(Info {
        rate: d.rate(),
        channels: d.channels(),
        ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::tone;
    use crate::wav::WavWriter;
    use crate::SoundWriter;

    fn wav_bytes(src: &[i16], rate: u32, ch: u16) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = Box::new(WavWriter::new(&mut buf, rate, ch).unwrap());
            w.write(src).unwrap();
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn reads_our_wav_and_seeks() {
        let src = tone(440.0, 48_000, 2, 16_000, 9000.0);
        let mut d = Decoder::from_bytes(wav_bytes(&src, 16_000, 2), Some("wav")).unwrap();
        assert_eq!(
            (d.rate(), d.channels(), d.frames(), d.ms()),
            (16_000, 2, Some(48_000), Some(3000))
        );
        let mut all = Vec::new();
        while let Some(p) = d.next_piece().unwrap() {
            all.extend(p);
        }
        assert_eq!(all, src);
        d.seek_ms(1500).unwrap();
        let p = d.next_piece().unwrap().unwrap();
        assert_eq!(
            &p[..20],
            &src[24_000 * 2..24_000 * 2 + 20],
            "lands on the frame asked for"
        );
    }

    #[test]
    fn junk_isnt_sound() {
        assert!(matches!(
            Decoder::from_bytes(b"hello there".to_vec(), None),
            Err(AudioError::NotSound)
        ));
        assert!(Decoder::open(std::path::Path::new("/no/such/file.wav")).is_err());
    }

    #[test]
    fn info_of_a_file() {
        let path =
            std::env::temp_dir().join(format!("plenty-audio-info-{}.wav", std::process::id()));
        std::fs::write(
            &path,
            wav_bytes(&tone(300.0, 8000, 1, 8000, 5000.0), 8000, 1),
        )
        .unwrap();
        assert_eq!(
            info(&path).unwrap(),
            Info {
                rate: 8000,
                channels: 1,
                ms: 1000
            }
        );
        let _ = std::fs::remove_file(&path);
    }
}
