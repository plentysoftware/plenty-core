//! WAV: 16-bit PCM in a RIFF file. Written as it goes (the header's sizes are filled in at the end), so a file cut
//! short when the app was closed keeps everything written; [`repair`] fills its sizes in from its length.

use std::io::{Seek, SeekFrom, Write};

use crate::{AudioError, SoundWriter};

/// The header's length.
pub const HEADER: u64 = 44;
/// The most sound a WAV can hold (its sizes are 32-bit).
pub const MAX_DATA: u64 = 0xFFFF_FFFF - 36;

/// The 44-byte header for `data_bytes` of 16-bit sound.
pub fn header(rate: u32, channels: u16, data_bytes: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    let block = channels.saturating_mul(2);
    let parts: [&[u8]; 13] = [
        b"RIFF",
        &data_bytes.saturating_add(36).to_le_bytes(),
        b"WAVE",
        b"fmt ",
        &16u32.to_le_bytes(),
        &1u16.to_le_bytes(),
        &channels.to_le_bytes(),
        &rate.to_le_bytes(),
        &rate.saturating_mul(u32::from(block)).to_le_bytes(),
        &block.to_le_bytes(),
        &16u16.to_le_bytes(),
        b"data",
        &data_bytes.to_le_bytes(),
    ];
    let mut at = 0;
    for p in parts {
        for b in p {
            if let Some(slot) = h.get_mut(at) {
                *slot = *b;
            }
            at += 1;
        }
    }
    h
}

/// A WAV being written.
pub struct WavWriter<W: Write + Seek + Send> {
    out: W,
    rate: u32,
    channels: u16,
    data: u64,
}

impl<W: Write + Seek + Send> WavWriter<W> {
    /// Starts a WAV (its header says "no sound yet" until [`SoundWriter::finish`]).
    pub fn new(mut out: W, rate: u32, channels: u16) -> Result<Self, AudioError> {
        if rate == 0 || channels == 0 {
            return Err(AudioError::Unsupported);
        }
        out.write_all(&header(rate, channels, 0))?;
        Ok(WavWriter {
            out,
            rate,
            channels,
            data: 0,
        })
    }
}

impl<W: Write + Seek + Send> SoundWriter for WavWriter<W> {
    fn write(&mut self, pcm: &[i16]) -> Result<(), AudioError> {
        let bytes = pcm.len() as u64 * 2;
        if self.data + bytes > MAX_DATA {
            return Err(AudioError::Full);
        }
        let mut buf = Vec::with_capacity(pcm.len() * 2);
        for s in pcm {
            buf.extend_from_slice(&s.to_le_bytes());
        }
        self.out.write_all(&buf)?;
        self.data += bytes;
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> Result<(), AudioError> {
        let size = u32::try_from(self.data).map_err(|_| AudioError::Full)?;
        self.out.seek(SeekFrom::Start(0))?;
        self.out
            .write_all(&header(self.rate, self.channels, size))?;
        self.out.seek(SeekFrom::End(0))?;
        self.out.flush()?;
        Ok(())
    }

    fn bytes(&self) -> u64 {
        HEADER + self.data
    }
}

/// What a WAV header says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavInfo {
    /// Samples a second.
    pub rate: u32,
    /// Channels.
    pub channels: u16,
    /// Bytes of sound the header claims.
    pub data: u32,
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at + 4)?;
    Some(u32::from_le_bytes([
        *s.first()?,
        *s.get(1)?,
        *s.get(2)?,
        *s.get(3)?,
    ]))
}

fn le16(b: &[u8], at: usize) -> Option<u16> {
    let s = b.get(at..at + 2)?;
    Some(u16::from_le_bytes([*s.first()?, *s.get(1)?]))
}

/// Reads one of our own WAV headers (44 bytes, 16-bit PCM). None when it isn't one.
pub fn read_header(h: &[u8]) -> Option<WavInfo> {
    if h.get(0..4)? != b"RIFF" || h.get(8..12)? != b"WAVE" || h.get(36..40)? != b"data" {
        return None;
    }
    if le16(h, 20)? != 1 || le16(h, 34)? != 16 {
        return None;
    }
    Some(WavInfo {
        rate: le32(h, 24)?,
        channels: le16(h, 22)?,
        data: le32(h, 40)?,
    })
}

/// A WAV cut short (the app closed mid-recording): its header filled in from the file's length (whole frames
/// only). Returns the seconds of sound it holds, or None when it isn't one of ours.
pub fn repair<F: std::io::Read + Write + Seek>(f: &mut F) -> Result<Option<f64>, AudioError> {
    let len = f.seek(SeekFrom::End(0))?;
    if len < HEADER {
        return Ok(None);
    }
    f.seek(SeekFrom::Start(0))?;
    let mut h = [0u8; 44];
    f.read_exact(&mut h)?;
    let Some(info) = read_header(&h) else {
        return Ok(None);
    };
    if info.rate == 0 || info.channels == 0 {
        return Ok(None);
    }
    let frame = u64::from(info.channels) * 2;
    let data = ((len - HEADER).min(MAX_DATA) / frame) * frame;
    let size = u32::try_from(data).map_err(|_| AudioError::Full)?;
    f.seek(SeekFrom::Start(0))?;
    f.write_all(&header(info.rate, info.channels, size))?;
    f.flush()?;
    Ok(Some(data as f64 / frame as f64 / f64::from(info.rate)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::speechy;
    use std::io::Cursor;

    // 0.20.3's AudioTest.wavHeaderSaysWhatsInIt, the same checks
    #[test]
    fn the_header_says_whats_in_it() {
        let src = speechy(1000, 2, 48_000);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = Box::new(WavWriter::new(&mut buf, 48_000, 2).unwrap());
            w.write(&src).unwrap();
            assert_eq!(w.bytes(), 44 + src.len() as u64 * 2);
            w.finish().unwrap();
        }
        let out = buf.into_inner();
        assert_eq!(out.len(), 44 + src.len() * 2);
        assert_eq!(le32(&out, 4), Some(36 + src.len() as u32 * 2));
        assert_eq!(le16(&out, 22), Some(2));
        assert_eq!(le32(&out, 24), Some(48_000));
        assert_eq!(le32(&out, 40), Some(src.len() as u32 * 2));
        assert_eq!(le16(&out, 44 + 10).map(|v| v as i16), Some(src[5]));
    }

    #[test]
    fn finished_files_and_files_cut_short() {
        let path =
            std::env::temp_dir().join(format!("plenty-audio-wav-{}.wav", std::process::id()));
        let src = speechy(16_000, 1, 16_000);
        {
            let f = std::fs::File::create(&path).unwrap();
            let mut w: Box<dyn SoundWriter> = Box::new(WavWriter::new(f, 16_000, 1).unwrap());
            w.write(&src).unwrap();
            w.finish().unwrap();
        }
        let b = std::fs::read(&path).unwrap();
        assert_eq!(
            read_header(&b),
            Some(WavInfo {
                rate: 16_000,
                channels: 1,
                data: 32_000
            })
        );

        // cut short: the header still says nothing, plus half a frame at the end
        let mut cut = header(16_000, 1, 0).to_vec();
        for s in &src[..8000] {
            cut.extend_from_slice(&s.to_le_bytes());
        }
        cut.push(1);
        let mut c = Cursor::new(cut);
        let secs = repair(&mut c).unwrap().unwrap();
        assert!((secs - 0.5).abs() < 1e-9);
        assert_eq!(read_header(c.get_ref()).unwrap().data, 16_000);
        assert_eq!(repair(&mut Cursor::new(b"RIFF".to_vec())).unwrap(), None);
        assert_eq!(repair(&mut Cursor::new(vec![0u8; 100])).unwrap(), None);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn nothing_odd_is_made() {
        assert!(WavWriter::new(Cursor::new(Vec::new()), 0, 1).is_err());
        let mut w = WavWriter::new(Cursor::new(Vec::new()), 8000, 1).unwrap();
        w.data = MAX_DATA;
        assert!(matches!(w.write(&[1]), Err(AudioError::Full)));
    }
}
