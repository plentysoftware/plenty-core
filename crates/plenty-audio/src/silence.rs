//! Skip silence while playing (the file is never changed): quiet stretches are shortened to a short gap, so a long
//! pause doesn't make the person wait. The sound is looked at ten milliseconds at a time; a window is quiet when its
//! loudest sample is under 1024 (about -30 dB). Of each quiet stretch, the first and last 70 ms are kept and the rest
//! skipped, so a pause over 140 ms becomes 140 ms. Each piece given back says where in the file it starts, so the
//! player's position (and the waveform under it) stays true.

/// A window is quiet below this loudest sample.
pub const QUIET: i32 = 1024;
/// Window length, ms.
pub const WINDOW_MS: u32 = 10;
/// Quiet kept at each end of a pause, in windows.
pub const KEEP_WINDOWS: usize = 7;

/// Sound to play, from this frame of the file on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The file's frame it starts at.
    pub from_frame: u64,
    /// The samples (channels interleaved).
    pub samples: Vec<i16>,
}

/// The skipper, for sound with `channels` at `rate`.
pub struct SkipSilence {
    channels: usize,
    win: usize,
    partial: Vec<i16>,
    /// The frame `partial` starts at.
    at: u64,
    /// Quiet windows seen in this stretch.
    quiet_run: usize,
    /// Quiet windows held back (the newest few), each with its frame.
    held: std::collections::VecDeque<(u64, Vec<i16>)>,
    skipped: u64,
}

impl SkipSilence {
    /// A skipper starting at `from_frame` of the file (0, or where the player sought to).
    pub fn new(rate: u32, channels: usize, from_frame: u64) -> SkipSilence {
        SkipSilence {
            channels: channels.max(1),
            win: (rate * WINDOW_MS / 1000).max(1) as usize,
            partial: Vec::new(),
            at: from_frame,
            quiet_run: 0,
            held: std::collections::VecDeque::new(),
            skipped: 0,
        }
    }

    /// Frames skipped so far.
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    fn emit(out: &mut Vec<Piece>, from: u64, samples: Vec<i16>) {
        out.push(Piece {
            from_frame: from,
            samples,
        });
    }

    /// Adds sound from the file; gives back what to play.
    pub fn push(&mut self, pcm: &[i16]) -> Vec<Piece> {
        let mut out = Vec::new();
        self.partial.extend_from_slice(pcm);
        let size = self.win * self.channels;
        while self.partial.len() >= size {
            let rest = self.partial.split_off(size);
            let w = std::mem::replace(&mut self.partial, rest);
            let from = self.at;
            self.at += self.win as u64;
            let loud = w.iter().any(|&s| i32::from(s).abs() >= QUIET);
            if loud {
                // the stretch's last quiet windows play, then this
                for (f, s) in self.held.drain(..) {
                    Self::emit(&mut out, f, s);
                }
                self.quiet_run = 0;
                Self::emit(&mut out, from, w);
            } else {
                self.quiet_run += 1;
                if self.quiet_run <= KEEP_WINDOWS {
                    Self::emit(&mut out, from, w);
                } else {
                    self.held.push_back((from, w));
                    if self.held.len() > KEEP_WINDOWS {
                        self.held.pop_front();
                        self.skipped += self.win as u64;
                    }
                }
            }
        }
        out
    }

    /// The end of the file: what's held back plays.
    pub fn flush(&mut self) -> Vec<Piece> {
        let mut out = Vec::new();
        for (f, s) in self.held.drain(..) {
            Self::emit(&mut out, f, s);
        }
        if !self.partial.is_empty() {
            let rest = std::mem::take(&mut self.partial);
            out.push(Piece {
                from_frame: self.at,
                samples: rest,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::tone;

    #[test]
    fn long_pauses_shrink_short_ones_stay() {
        let rate = 16_000;
        let mut sound = tone(300.0, 8000, 1, rate, 9000.0); // half a second of talk
        sound.extend(vec![0i16; 16_000]); // a second of quiet
        sound.extend(tone(300.0, 8000, 1, rate, 9000.0));
        sound.extend(vec![0i16; 1600]); // a tenth of a second: kept whole
        sound.extend(tone(300.0, 8000, 1, rate, 9000.0));
        let mut s = SkipSilence::new(rate, 1, 0);
        let mut pieces = Vec::new();
        for p in sound.chunks(1000) {
            pieces.extend(s.push(p));
        }
        pieces.extend(s.flush());
        let played: usize = pieces.iter().map(|p| p.samples.len()).sum();
        let skipped = 16_000 - 14 * 160;
        assert_eq!(s.skipped(), skipped as u64);
        assert_eq!(played, sound.len() - skipped);
        // each piece knows where it is in the file, in order
        assert!(pieces.windows(2).all(|w| w[0].from_frame < w[1].from_frame));
        let after_pause = pieces
            .iter()
            .find(|p| p.from_frame > 8000 + 7 * 160)
            .unwrap();
        assert_eq!(
            after_pause.from_frame,
            8000 + 16_000 - 7 * 160,
            "the pause's last 70 ms play"
        );
        // a quiet file: nothing much to play
        let mut q = SkipSilence::new(rate, 2, 500);
        let mut got: Vec<Piece> = q.push(&vec![3i16; 2 * 16_000]);
        got.extend(q.flush());
        assert_eq!(got.first().unwrap().from_frame, 500);
        assert_eq!(
            got.iter().map(|p| p.samples.len()).sum::<usize>(),
            2 * 14 * 160
        );
    }
}
