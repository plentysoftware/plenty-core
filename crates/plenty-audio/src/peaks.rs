//! A recording's waveform: 20 bars a second, each the loudest moment in its twentieth of a second, on a log scale
//! (0 silent to 255 as loud as it goes) so speech shows up well. One byte a bar, cached once per recording.

/// Bars a second.
pub const PER_SECOND: u32 = 20;

/// 0 (silent) to 255 (as loud as it goes) for the loudest sample in a bar.
pub fn level(peak: i32) -> u8 {
    let p = f64::from(peak.unsigned_abs().min(32768));
    ((1.0 + p).log10() / 32768f64.log10())
        .clamp(0.0, 1.0)
        .mul_add(255.0, 0.0) as u8
}

/// Makes bars as the sound comes in.
pub struct Peaks {
    channels: usize,
    per: usize,
    in_bar: usize,
    peak: i32,
    bars: Vec<u8>,
}

impl Peaks {
    /// For sound at `rate` with `channels`.
    pub fn new(rate: u32, channels: usize) -> Peaks {
        Peaks {
            channels: channels.max(1),
            per: (rate / PER_SECOND).max(1) as usize,
            in_bar: 0,
            peak: 0,
            bars: Vec::new(),
        }
    }

    /// Adds sound (channels interleaved).
    pub fn push(&mut self, pcm: &[i16]) {
        for f in pcm.chunks_exact(self.channels) {
            let m = f.iter().map(|&s| i32::from(s).abs()).max().unwrap_or(0);
            self.peak = self.peak.max(m);
            self.in_bar += 1;
            if self.in_bar >= self.per {
                self.bars.push(level(self.peak));
                self.in_bar = 0;
                self.peak = 0;
            }
        }
    }

    /// The bars so far.
    pub fn bars(&self) -> &[u8] {
        &self.bars
    }

    /// The bars, with a last part-bar if there is one.
    pub fn finish(mut self) -> Vec<u8> {
        if self.in_bar > 0 {
            self.bars.push(level(self.peak));
        }
        self.bars
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::tone;

    #[test]
    fn bars_twenty_a_second() {
        assert_eq!(level(0), 0);
        assert_eq!(level(32767), 255);
        assert_eq!(level(-32768), 255);
        assert_eq!(level(100), 113);
        let mut p = Peaks::new(16_000, 2);
        let mut sound = tone(200.0, 16_000, 2, 16_000, 16_000.0);
        sound.extend(vec![0i16; 2 * 800 + 2 * 10]);
        p.push(&sound);
        assert_eq!(p.bars().len(), 21);
        assert!(p.bars()[..20].iter().all(|&b| b > 230));
        assert_eq!(p.bars()[20], 0);
        assert_eq!(p.finish().len(), 22);
    }
}
