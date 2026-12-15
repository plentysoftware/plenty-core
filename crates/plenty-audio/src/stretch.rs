//! Playing faster or slower with the voice's pitch kept (0.5× to 2.5×; the app offers 0.75× to 2×): our own WSOLA.
//! Overlapping 30 ms pieces of the sound are laid down every 15 ms of output with a Hann window (which adds back up to
//! exactly one), taken from the sound every 15 ms × speed; each piece is nudged up to 10 ms either way to where it
//! best continues the last one (the most alike, by cross-correlation of the mono sound), so the joins don't click or
//! warble. At 1× the sound passes straight through.

use std::collections::VecDeque;
use std::f64::consts::PI;

/// The slowest speed.
pub const SLOWEST: f32 = 0.5;
/// The fastest speed.
pub const FASTEST: f32 = 2.5;

/// The stretcher, for sound with `channels` at `rate`.
pub struct Stretch {
    channels: usize,
    speed: f64,
    win: usize,
    hop: usize,
    search: usize,
    window: Vec<f32>,
    /// Input frames waiting, per channel, and the mono mix.
    input: Vec<VecDeque<f32>>,
    mono: VecDeque<f32>,
    /// Where the next piece is taken from, in frames from the start of `input`.
    pos: f64,
    /// Where the last piece was taken from (for its natural continuation), if any.
    prev: Option<usize>,
    /// The second half of the last piece, windowed, waiting to be added to.
    tail: Vec<Vec<f32>>,
}

impl Stretch {
    /// A stretcher at `speed`.
    pub fn new(rate: u32, channels: usize, speed: f32) -> Stretch {
        let channels = channels.max(1);
        let win = ((rate as usize * 30) / 1000).max(8) & !1;
        let hop = win / 2;
        let window = (0..win)
            .map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / win as f64).cos()) as f32)
            .collect();
        Stretch {
            channels,
            speed: f64::from(speed.clamp(SLOWEST, FASTEST)),
            win,
            hop,
            search: (rate as usize * 10) / 1000,
            window,
            input: vec![VecDeque::new(); channels],
            mono: VecDeque::new(),
            pos: 0.0,
            prev: None,
            tail: vec![vec![0.0; hop]; channels],
        }
    }

    /// The speed.
    pub fn speed(&self) -> f32 {
        self.speed as f32
    }

    fn passthrough(&self) -> bool {
        (self.speed - 1.0).abs() < 1e-3
    }

    /// Adds sound; gives back the stretched sound (channels interleaved).
    pub fn push(&mut self, pcm: &[i16]) -> Vec<i16> {
        if self.passthrough() {
            return pcm.to_vec();
        }
        for f in pcm.chunks_exact(self.channels) {
            let mut m = 0.0;
            for (c, &s) in f.iter().enumerate() {
                let v = f32::from(s);
                if let Some(ch) = self.input.get_mut(c) {
                    ch.push_back(v);
                }
                m += v;
            }
            self.mono.push_back(m / self.channels as f32);
        }
        let mut out = Vec::new();
        loop {
            let nominal = self.pos.round() as usize;
            let need = nominal + self.search + self.win;
            if self.mono.len() < need {
                break;
            }
            let chosen = self.best(nominal);
            for i in 0..self.hop {
                for c in 0..self.channels {
                    let x = self
                        .input
                        .get(c)
                        .and_then(|ch| ch.get(chosen + i))
                        .copied()
                        .unwrap_or(0.0);
                    let w = self.window.get(i).copied().unwrap_or(0.0);
                    let t = self
                        .tail
                        .get(c)
                        .and_then(|t| t.get(i))
                        .copied()
                        .unwrap_or(0.0);
                    out.push((x * w + t).round().clamp(-32768.0, 32767.0) as i16);
                }
            }
            for c in 0..self.channels {
                for i in 0..self.hop {
                    let x = self
                        .input
                        .get(c)
                        .and_then(|ch| ch.get(chosen + self.hop + i))
                        .copied()
                        .unwrap_or(0.0);
                    let w = self.window.get(self.hop + i).copied().unwrap_or(0.0);
                    if let Some(slot) = self.tail.get_mut(c).and_then(|t| t.get_mut(i)) {
                        *slot = x * w;
                    }
                }
            }
            self.prev = Some(chosen);
            self.pos += self.hop as f64 * self.speed;
            // let go of what's behind every place still to be looked at
            let keep_from = chosen
                .min(self.pos as usize)
                .min(self.pos as usize - self.search.min(self.pos as usize));
            if keep_from > 0 {
                for ch in &mut self.input {
                    ch.drain(..keep_from.min(ch.len()));
                }
                self.mono.drain(..keep_from.min(self.mono.len()));
                self.pos -= keep_from as f64;
                self.prev = self.prev.map(|p| p - keep_from);
            }
        }
        out
    }

    /// The place near `nominal` where a piece best continues the last one.
    fn best(&self, nominal: usize) -> usize {
        let Some(prev) = self.prev else {
            return nominal;
        };
        let natural = prev + self.hop;
        let lo = nominal.saturating_sub(self.search);
        let hi = nominal + self.search;
        let mut best = (f64::MIN, nominal);
        for p in lo..=hi {
            let mut dot = 0.0f64;
            let mut energy = 0.0f64;
            let mut i = 0;
            while i < self.hop {
                let a = f64::from(self.mono.get(p + i).copied().unwrap_or(0.0));
                let b = f64::from(self.mono.get(natural + i).copied().unwrap_or(0.0));
                dot += a * b;
                energy += a * a;
                i += 2;
            }
            let score = if energy > 0.0 {
                dot / energy.sqrt()
            } else {
                0.0
            };
            if score > best.0 {
                best = (score, p);
            }
        }
        best.1
    }

    /// The end of the sound: the last half-piece.
    pub fn flush(&mut self) -> Vec<i16> {
        if self.passthrough() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.hop * self.channels);
        for i in 0..self.hop {
            for c in 0..self.channels {
                let t = self
                    .tail
                    .get(c)
                    .and_then(|t| t.get(i))
                    .copied()
                    .unwrap_or(0.0);
                out.push(t.round().clamp(-32768.0, 32767.0) as i16);
            }
        }
        for t in &mut self.tail {
            t.iter_mut().for_each(|v| *v = 0.0);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::tone;

    /// The frequency of a mono sound, by counting where it crosses zero going up.
    fn freq(x: &[i16], rate: u32) -> f64 {
        let ups = x.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        ups as f64 * f64::from(rate) / x.len() as f64
    }

    fn stretched(speed: f32, ch: usize) -> Vec<i16> {
        let src = tone(440.0, 32_000, ch, 16_000, 9000.0);
        let mut s = Stretch::new(16_000, ch, speed);
        let mut out: Vec<i16> = src.chunks(1000 * ch).flat_map(|p| s.push(p)).collect();
        out.extend(s.flush());
        out
    }

    #[test]
    fn faster_and_slower_keep_the_pitch() {
        for speed in [0.75f32, 1.25, 1.5, 2.0] {
            let out = stretched(speed, 1);
            let want = 32_000.0 / f64::from(speed);
            assert!(
                (out.len() as f64 - want).abs() < 1200.0,
                "{speed}×: {} frames, wanted {want}",
                out.len()
            );
            let body = &out[800..out.len() - 800];
            let f = freq(body, 16_000);
            assert!((f - 440.0).abs() < 440.0 * 0.03, "{speed}×: {f} Hz");
            // no clicks: no step bigger than the tone's own steepest
            let steepest = 2.0 * PI * 440.0 / 16_000.0 * 9000.0;
            let worst = body
                .windows(2)
                .map(|w| (i32::from(w[1]) - i32::from(w[0])).abs())
                .max()
                .unwrap();
            assert!(
                f64::from(worst) < steepest * 1.5,
                "{speed}×: a step of {worst}"
            );
        }
    }

    #[test]
    fn stereo_stays_in_step_and_one_times_passes_through() {
        let out = stretched(2.0, 2);
        assert!((out.len() as f64 / 2.0 - 16_000.0).abs() < 1200.0);
        let left: Vec<i16> = out.iter().step_by(2).copied().collect();
        let right: Vec<i16> = out.iter().skip(1).step_by(2).copied().collect();
        assert_eq!(left, right, "the same sound both sides stays the same");
        let src = tone(440.0, 1000, 1, 16_000, 9000.0);
        let mut s = Stretch::new(16_000, 1, 1.0);
        assert_eq!(s.push(&src), src);
        assert!(s.flush().is_empty());
        assert_eq!(Stretch::new(16_000, 1, 9.0).speed(), FASTEST);
    }
}
