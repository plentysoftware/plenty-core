//! MP3 with LAME (through `mp3lame-encoder`, LGPL-3.0, which wraps LAME's C): constant bit rate (so every player
//! shows the right length), quality 3 (good, and quick enough to keep up on any phone), mono or joint stereo, no VBR
//! tag. Plenty Voice Recorder 0.20.3's settings. A file cut short (the app closed mid-recording) plays to its last
//! whole frame: MP3 frames stand alone.

use std::io::Write;

use mp3lame_encoder::{
    Bitrate, Builder, Encoder, FlushNoGap, InterleavedPcm, Mode, MonoPcm, Quality,
};

use crate::{AudioError, SoundWriter};

/// The bit rate LAME takes nearest at or under `bps` (bits a second).
pub fn bitrate(bps: u32) -> Bitrate {
    let k = bps / 1000;
    let all = [
        (320, Bitrate::Kbps320),
        (256, Bitrate::Kbps256),
        (224, Bitrate::Kbps224),
        (192, Bitrate::Kbps192),
        (160, Bitrate::Kbps160),
        (128, Bitrate::Kbps128),
        (112, Bitrate::Kbps112),
        (96, Bitrate::Kbps96),
        (80, Bitrate::Kbps80),
        (64, Bitrate::Kbps64),
        (48, Bitrate::Kbps48),
        (40, Bitrate::Kbps40),
        (32, Bitrate::Kbps32),
        (24, Bitrate::Kbps24),
        (16, Bitrate::Kbps16),
    ];
    all.iter()
        .find(|(v, _)| *v <= k)
        .map(|(_, b)| *b)
        .unwrap_or(Bitrate::Kbps8)
}

/// An MP3 being written.
pub struct Mp3Writer<W: Write + Send> {
    out: W,
    enc: Encoder,
    channels: u16,
    buf: Vec<u8>,
    bytes: u64,
}

impl<W: Write + Send> Mp3Writer<W> {
    /// Starts an MP3 at `rate` (8 to 48 kHz) with `channels` (1 or 2) at `bps` bits a second.
    pub fn new(out: W, rate: u32, channels: u16, bps: u32) -> Result<Self, AudioError> {
        if !(1..=2).contains(&channels) {
            return Err(AudioError::Unsupported);
        }
        let mut b = Builder::new().ok_or(AudioError::Encoder)?;
        b.set_num_channels(channels as u8)
            .map_err(|_| AudioError::Unsupported)?;
        b.set_sample_rate(rate)
            .map_err(|_| AudioError::Unsupported)?;
        b.set_output_sample_rate(std::num::NonZeroU32::new(rate))
            .map_err(|_| AudioError::Unsupported)?;
        b.set_mode(if channels == 1 {
            Mode::Mono
        } else {
            Mode::JointStereo
        })
        .map_err(|_| AudioError::Unsupported)?;
        b.set_vbr_mode(mp3lame_encoder::VbrMode::Off)
            .map_err(|_| AudioError::Unsupported)?;
        b.set_brate(bitrate(bps))
            .map_err(|_| AudioError::Unsupported)?;
        b.set_quality(Quality::VeryNice)
            .map_err(|_| AudioError::Unsupported)?;
        b.set_to_write_vbr_tag(false)
            .map_err(|_| AudioError::Unsupported)?;
        let enc = b.build().map_err(|_| AudioError::Unsupported)?;
        Ok(Mp3Writer {
            out,
            enc,
            channels,
            buf: Vec::new(),
            bytes: 0,
        })
    }
}

impl<W: Write + Send> SoundWriter for Mp3Writer<W> {
    fn write(&mut self, pcm: &[i16]) -> Result<(), AudioError> {
        let frames = pcm.len() / usize::from(self.channels);
        self.buf.clear();
        self.buf
            .reserve(mp3lame_encoder::max_required_buffer_size(frames));
        let n = if self.channels == 1 {
            self.enc.encode_to_vec(MonoPcm(pcm), &mut self.buf)
        } else {
            self.enc.encode_to_vec(InterleavedPcm(pcm), &mut self.buf)
        }
        .map_err(|_| AudioError::Encoder)?;
        self.out.write_all(self.buf.get(..n).unwrap_or(&[]))?;
        self.bytes += n as u64;
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> Result<(), AudioError> {
        self.buf.clear();
        self.buf.reserve(7200);
        let n = self
            .enc
            .flush_to_vec::<FlushNoGap>(&mut self.buf)
            .map_err(|_| AudioError::Encoder)?;
        let tail = self.buf.get(..n).unwrap_or(&[]).to_vec();
        self.out.write_all(&tail)?;
        self.out.flush()?;
        Ok(())
    }

    fn bytes(&self) -> u64 {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::Decoder;
    use crate::testing::tone;
    use std::io::Cursor;

    fn mp3(rate: u32, ch: u16, bps: u32, secs: usize) -> (Vec<u8>, Vec<i16>) {
        let src = tone(440.0, rate as usize * secs, usize::from(ch), rate, 9000.0);
        let mut buf = Vec::new();
        {
            let mut w = Box::new(Mp3Writer::new(&mut buf, rate, ch, bps).unwrap());
            for p in src.chunks(4096) {
                w.write(p).unwrap();
            }
            w.finish().unwrap();
        }
        (buf, src)
    }

    // the rates and bit rates 0.20.3's Native check made
    #[test]
    fn constant_bit_rate_at_the_apps_rates() {
        for (rate, ch, bps) in [
            (44_100, 2, 192_000),
            (8_000, 1, 64_000),
            (48_000, 1, 128_000),
            (16_000, 1, 128_000),
        ] {
            let (bytes, _) = mp3(rate, ch, bps, 2);
            // about bps × 2 s (CBR), give or take the encoder's start and end
            let want = f64::from(bps) / 8.0 * 2.0;
            assert!(
                (bytes.len() as f64 - want).abs() < want * 0.15,
                "{rate} {ch} {bps}: {}",
                bytes.len()
            );
            let mut d = Decoder::from_bytes(bytes, Some("mp3")).unwrap();
            assert_eq!(d.rate(), rate);
            let mut frames = 0usize;
            while let Some(p) = d.next_piece().unwrap() {
                frames += p.len() / d.channels().max(1);
            }
            assert_eq!(d.channels(), usize::from(ch));
            let secs = frames as f64 / f64::from(rate);
            assert!((secs - 2.0).abs() < 0.1, "{rate}: {secs}");
        }
    }

    #[test]
    fn bit_rates_snap_down() {
        assert!(matches!(bitrate(128_000), Bitrate::Kbps128));
        assert!(matches!(bitrate(130_000), Bitrate::Kbps128));
        assert!(matches!(bitrate(23_850), Bitrate::Kbps16));
        assert!(matches!(bitrate(1_000), Bitrate::Kbps8));
        assert!(Mp3Writer::new(Cursor::new(Vec::new()), 44_100, 3, 128_000).is_err());
    }
}
