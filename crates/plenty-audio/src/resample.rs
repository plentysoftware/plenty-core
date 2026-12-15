//! Turning sound (any rate, mono or stereo, 16-bit) into what transcription reads: 16 kHz mono, as numbers between
//! minus one and one. Higher rates go through a low-pass filter first (a windowed sinc: 63 taps, Blackman window, cut
//! at 47% of the new rate's half), so nothing above 8 kHz folds back in as noise; then each new sample is read
//! between the two nearest old ones. It works on the sound as it comes in. The numbers are Plenty Voice Recorder
//! 0.20.3's, so transcripts read the same.

use std::f64::consts::PI;

/// A windowed-sinc low-pass filter: `cutoff` as a fraction of the sample rate, `taps` long, summing to 1.
pub fn low_pass(cutoff: f64, taps: usize) -> Vec<f32> {
    let m = (taps.max(2) - 1) as f64;
    let mut h: Vec<f64> = (0..taps)
        .map(|i| {
            let x = i as f64 - m / 2.0;
            let sinc = if x == 0.0 {
                2.0 * cutoff
            } else {
                (2.0 * PI * cutoff * x).sin() / (PI * x)
            };
            let i = i as f64;
            let window = 0.42 - 0.5 * (2.0 * PI * i / m).cos() + 0.08 * (4.0 * PI * i / m).cos();
            sinc * window
        })
        .collect();
    let sum: f64 = h.iter().sum();
    if sum != 0.0 {
        for v in &mut h {
            *v /= sum;
        }
    }
    h.into_iter().map(|v| v as f32).collect()
}

/// Sound to 16 kHz (or another rate) mono, a piece at a time.
pub struct Resampler {
    channels: usize,
    step: f64,
    taps: Option<Vec<f32>>,
    /// Filtered sound not yet used.
    hist: Vec<f32>,
    /// Sound waiting for the filter.
    raw: Vec<f32>,
    pos: f64,
    started: bool,
}

impl Resampler {
    /// From `in_rate` with `channels` to `out_rate` mono.
    pub fn new(in_rate: u32, channels: usize, out_rate: u32) -> Resampler {
        let in_rate = in_rate.max(1);
        let out_rate = out_rate.max(1);
        let taps = (in_rate > out_rate)
            .then(|| low_pass(f64::from(out_rate) * 0.47 / f64::from(in_rate), 63));
        Resampler {
            channels: channels.max(1),
            step: f64::from(in_rate) / f64::from(out_rate),
            taps,
            hist: Vec::new(),
            raw: Vec::new(),
            pos: 0.0,
            started: false,
        }
    }

    /// Adds samples (channels interleaved) and gives back the new ones.
    pub fn push(&mut self, pcm: &[i16]) -> Vec<f32> {
        let ch = self.channels;
        let mono: Vec<f32> = pcm
            .chunks_exact(ch)
            .map(|f| f.iter().map(|&s| f32::from(s)).sum::<f32>() / (ch as f32 * 32768.0))
            .collect();
        if mono.is_empty() {
            return Vec::new();
        }
        let filtered = self.filter(&mono);
        let mut all = std::mem::take(&mut self.hist);
        all.extend_from_slice(&filtered);
        let mut out = Vec::with_capacity((filtered.len() as f64 / self.step) as usize + 2);
        while self.pos + 1.0 < all.len() as f64 {
            let i = self.pos.floor() as usize;
            let f = (self.pos - i as f64) as f32;
            let (a, b) = (
                all.get(i).copied().unwrap_or(0.0),
                all.get(i + 1).copied().unwrap_or(0.0),
            );
            out.push(a * (1.0 - f) + b * f);
            self.pos += self.step;
        }
        let keep_from = (self.pos.floor() as usize).min(all.len());
        self.hist = all.split_off(keep_from);
        self.pos -= keep_from as f64;
        out
    }

    fn filter(&mut self, x: &[f32]) -> Vec<f32> {
        let Some(t) = &self.taps else {
            return x.to_vec();
        };
        if !self.started {
            // the filter's first output lines up with the first input sample
            self.raw = vec![0.0; t.len() / 2];
            self.started = true;
        }
        let mut all = std::mem::take(&mut self.raw);
        all.extend_from_slice(x);
        if all.len() < t.len() {
            self.raw = all;
            return Vec::new();
        }
        let n = all.len() - t.len() + 1;
        let y: Vec<f32> = all
            .windows(t.len())
            .take(n)
            .map(|w| w.iter().zip(t).map(|(a, b)| a * b).sum())
            .collect();
        self.raw = all.split_off(n);
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::rms;
    use crate::testing::tone;

    fn resampled(freq: f64, rate: u32, ch: usize) -> Vec<f32> {
        let s = tone(freq, rate as usize * 2, ch, rate, 16_000.0);
        let mut rs = Resampler::new(rate, ch, 16_000);
        s.chunks(960 * ch).flat_map(|p| rs.push(p)).collect()
    }

    // 0.20.3's AudioTest.resamplingKeepsSpeechAndDropsWhatsTooHigh, the same sounds and limits
    #[test]
    fn keeps_speech_and_drops_whats_too_high() {
        let full = 16_000.0 / 32768.0 / 2f64.sqrt();
        for (rate, ch) in [
            (48_000, 1),
            (44_100, 2),
            (22_050, 1),
            (16_000, 1),
            (8_000, 1),
        ] {
            let out = resampled(1000.0, rate, ch);
            assert!(
                (out.len() as f64 - 32_000.0).abs() <= 100.0,
                "length at {rate}: {}",
                out.len()
            );
            let tail = &out[4000..];
            let level = rms(tail);
            assert!(
                (level - full).abs() <= full * 0.06,
                "level at {rate}: {level}"
            );
        }
        let high = resampled(10_000.0, 48_000, 1);
        assert!(rms(&high[4000..]) < 0.01);
    }

    #[test]
    fn the_filter_sums_to_one() {
        let h = low_pass(0.15, 63);
        assert_eq!(h.len(), 63);
        assert!((h.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(Resampler::new(16_000, 1, 16_000).push(&[]).is_empty());
    }
}
