//! Sound for every Plenty app (Plenty Core 0.20.0's `recorder-core`, built for Plenty Voice Recorder; Music, Notes'
//! voice notes and Talk can use it). Plain Rust that runs the same on the computer and the phone; the microphone,
//! the speaker and the phone's own AAC and AMR-WB encoders are the shell's (`plenty_shell::audio`).
//!
//! - **Writing:** [`wav`] (written as it goes, so a closed app leaves a file [`wav::repair`] makes whole), [`flac`]
//!   (our own encoder: fixed predictors, Rice codes, mid and side, the MD5 in its header), and MP3 with LAME
//!   (`mp3`, behind the `mp3` feature: it wraps C). Each is a [`SoundWriter`].
//! - **Reading:** [`decode`] reads WAV, FLAC, MP3, AAC (LC) and MP4 with `symphonia` (pure Rust), as 16-bit samples
//!   a piece at a time, with seeking (the `music` feature adds Ogg Vorbis, ALAC, Matroska and AIFF); [`growing`]
//!   plays a song while it still downloads.
//! - **For transcription:** [`resample`] makes 16 kHz mono with a windowed-sinc filter, [`speech`] cuts it into
//!   pieces at pauses (8 to 25 seconds) and drops what's only quiet.
//! - **For playing:** [`peaks`] (waveform bars), [`silence`] (skipping quiet stretches, the file untouched),
//!   [`stretch`] (0.75× to 2× with the voice's pitch kept: our own WSOLA).
//! - **For editing:** [`edit`] keeps or cuts a part as the sound streams through.
//!
//! Samples are 16-bit, channels interleaved, everywhere.
//!
//! ```
//! use plenty_audio::peaks::level;
//! assert_eq!(level(0), 0);
//! assert_eq!(level(32767), 255);
//! ```

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::cast_possible_truncation
    )
)]

pub mod decode;
pub mod edit;
pub mod flac;
pub mod growing;
#[cfg(feature = "mp3")]
pub mod mp3;
pub mod peaks;
pub mod resample;
pub mod silence;
pub mod speech;
pub mod stretch;
pub mod wav;

/// What went wrong with sound, in plain words.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// Reading or writing the file failed.
    #[error("the sound file couldn't be read or written")]
    Io(#[from] std::io::Error),
    /// The file isn't sound this can read.
    #[error("that isn't a sound file this app can read")]
    NotSound,
    /// The rate or channels can't be made in this format.
    #[error("this format can't be made at that rate or with those channels")]
    Unsupported,
    /// The file has reached the most its format can hold.
    #[error("the sound file is as big as it can be")]
    Full,
    /// The encoder refused.
    #[error("the sound couldn't be encoded")]
    Encoder,
}

/// Something sound is written to as it comes in: a file in one format.
pub trait SoundWriter: Send {
    /// Adds samples (16-bit, channels interleaved; a whole number of frames).
    fn write(&mut self, pcm: &[i16]) -> Result<(), AudioError>;
    /// Finishes the file (headers filled in). It plays from now on.
    fn finish(self: Box<Self>) -> Result<(), AudioError>;
    /// Bytes written so far (about, for the encoders that hold some back).
    fn bytes(&self) -> u64;
}

/// Mono from interleaved samples (the channels averaged).
pub fn to_mono(pcm: &[i16], channels: usize) -> Vec<i16> {
    let ch = channels.max(1);
    pcm.chunks_exact(ch)
        .map(|f| {
            let s: i32 = f.iter().map(|&x| i32::from(x)).sum();
            (s / ch as i32) as i16
        })
        .collect()
}

/// Milliseconds from frames at a rate.
pub fn ms_of(frames: u64, rate: u32) -> u64 {
    frames.saturating_mul(1000) / u64::from(rate.max(1))
}

/// Frames from milliseconds at a rate.
pub fn frames_of(ms: u64, rate: u32) -> u64 {
    ms.saturating_mul(u64::from(rate)) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_and_times() {
        assert_eq!(to_mono(&[100, 300, -4, -6, 7], 2), [200, -5]);
        assert_eq!(to_mono(&[1, 2], 1), [1, 2]);
        assert_eq!(ms_of(44_100, 44_100), 1000);
        assert_eq!(frames_of(1500, 16_000), 24_000);
        assert_eq!(ms_of(5, 0), 5000);
    }
}

/// Test sound shared by the modules' tests.
#[cfg(test)]
pub(crate) mod testing {
    /// Speech-like sound: two tones that swell and fade, with a little noise (deterministic).
    pub fn speechy(frames: usize, channels: usize, rate: u32) -> Vec<i16> {
        let mut seed: u32 = 7;
        let mut out = Vec::with_capacity(frames * channels);
        for i in 0..frames {
            let t = i as f64 / f64::from(rate);
            let swell = 0.5 + 0.5 * (2.0 * std::f64::consts::PI * 2.0 * t).sin();
            for c in 0..channels {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let noise = f64::from((seed >> 16) % 400) - 200.0;
                let v = ((2.0 * std::f64::consts::PI * 220.0 * t + c as f64).sin() * 8000.0
                    + (2.0 * std::f64::consts::PI * 1330.0 * t).sin() * 3000.0)
                    * swell
                    + noise;
                out.push(v.clamp(-32768.0, 32767.0) as i16);
            }
        }
        out
    }

    /// A sine at `freq` Hz.
    pub fn tone(freq: f64, frames: usize, channels: usize, rate: u32, amp: f64) -> Vec<i16> {
        (0..frames * channels)
            .map(|i| {
                let t = (i / channels) as f64 / f64::from(rate);
                ((2.0 * std::f64::consts::PI * freq * t).sin() * amp) as i16
            })
            .collect()
    }
}
