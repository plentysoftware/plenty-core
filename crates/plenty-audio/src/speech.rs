//! Cutting the 16 kHz sound being transcribed into pieces at natural pauses: each piece at least 8 seconds (so a
//! sentence isn't cut short) and at most 25 (Whisper reads up to 30 at a time). It cuts at the quietest tenth of a
//! second past the least, when that's under a quarter of the level (or nearly silent), else at the most. A piece
//! that's only quiet is dropped: transcribing silence makes up words ("Thank you."). Plenty Voice Recorder 0.20.3's
//! rules and numbers.

/// A piece ready to transcribe.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Where it starts in the recording, ms.
    pub start_ms: u64,
    /// The sound, 16 kHz mono, -1 to 1.
    pub samples: Vec<f32>,
}

/// The root-mean-square level of some sound.
pub fn rms(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    let s: f64 = x.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
    (s / x.len() as f64).sqrt()
}

/// Whether there's anything louder than a quiet room in it (three tenths of a second over 0.01).
pub fn has_speech(x: &[f32], rate: u32) -> bool {
    let win = (rate / 10).max(1) as usize;
    x.chunks_exact(win)
        .filter(|w| rms(w) > 0.01)
        .nth(2)
        .is_some()
}

/// The cutter. `at` counts the recording's time even while transcription is off, so each piece knows where it is.
pub struct SpeechChunker {
    rate: u32,
    min: usize,
    max: usize,
    buf: Vec<f32>,
    start: u64,
    at: u64,
}

impl Default for SpeechChunker {
    fn default() -> Self {
        SpeechChunker::new(16_000, 8_000, 25_000)
    }
}

impl SpeechChunker {
    /// Pieces between `min_ms` and `max_ms` at `rate`.
    pub fn new(rate: u32, min_ms: u32, max_ms: u32) -> SpeechChunker {
        SpeechChunker {
            rate,
            min: (u64::from(rate) * u64::from(min_ms) / 1000) as usize,
            max: (u64::from(rate) * u64::from(max_ms) / 1000) as usize,
            buf: Vec::new(),
            start: 0,
            at: 0,
        }
    }

    /// Samples since the recording started.
    pub fn at(&self) -> u64 {
        self.at
    }

    fn ms(&self, sample: u64) -> u64 {
        sample * 1000 / u64::from(self.rate.max(1))
    }

    /// Time passing without being transcribed (transcription is off): what's waiting goes first.
    pub fn skip(&mut self, samples: u64) -> Option<Piece> {
        let p = self.flush();
        self.at += samples;
        self.start = self.at;
        p
    }

    /// Adds sound; gives back the pieces now ready.
    pub fn push(&mut self, x: &[f32]) -> Vec<Piece> {
        let mut out = Vec::new();
        // a tenth of a second at a time, so a piece is never longer than the most
        for part in x.chunks((self.rate / 10).max(1) as usize) {
            self.buf.extend_from_slice(part);
            self.at += part.len() as u64;
            while let Some(p) = self.cut() {
                out.extend(p);
            }
        }
        out
    }

    /// What's left, as the last piece (None if it's under half a second or only quiet).
    pub fn flush(&mut self) -> Option<Piece> {
        let len = self.buf.len();
        let p =
            (len >= (self.rate / 2) as usize && has_speech(&self.buf, self.rate)).then(|| Piece {
                start_ms: self.ms(self.start),
                samples: std::mem::take(&mut self.buf),
            });
        self.start += len as u64;
        self.buf.clear();
        p
    }

    /// One cut, if it's time: Some(Some(piece)), Some(None) for a quiet piece dropped, None for not yet.
    fn cut(&mut self) -> Option<Option<Piece>> {
        let len = self.buf.len();
        if len < self.min {
            return None;
        }
        let win = (self.rate / 10).max(1) as usize;
        let mut cut_at = None;
        if len >= self.min + win {
            let mut quietest = f64::MAX;
            let mut place = 0;
            let mut w = self.min;
            while w + win <= len {
                let e = rms(self.buf.get(w..w + win).unwrap_or(&[]));
                if e < quietest {
                    quietest = e;
                    place = w + win / 2;
                }
                w += win / 2;
            }
            let level = rms(&self.buf);
            if place > 0 && (quietest < level * 0.25 || quietest < 0.004) {
                cut_at = Some(place);
            }
        }
        let cut_at = match cut_at {
            Some(c) => c,
            None if len < self.max => return None,
            None => len.min(self.max),
        };
        let rest = self.buf.split_off(cut_at);
        let piece = std::mem::replace(&mut self.buf, rest);
        let start = self.start;
        self.start += cut_at as u64;
        Some(has_speech(&piece, self.rate).then(|| Piece {
            start_ms: self.ms(start),
            samples: piece,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    // 0.20.3's AudioTest.speechIsCutAtPauses, the same sound and answers
    #[test]
    fn speech_is_cut_at_pauses() {
        let mut ck = SpeechChunker::default();
        let total = 16_000 * 45;
        let sig: Vec<f32> = (0..total)
            .map(|i| {
                let t = i as f64 / 16_000.0;
                if (12.0..=13.0).contains(&t) || t > 40.0 {
                    0.0005 * (i as f32).sin()
                } else {
                    (0.3 * (2.0 * PI * 200.0 * t).sin()) as f32
                }
            })
            .collect();
        let mut pieces = Vec::new();
        for p in sig.chunks(1600) {
            pieces.extend(ck.push(p));
        }
        pieces.extend(ck.flush());
        assert_eq!(pieces.len(), 3);
        assert_eq!(pieces[0].start_ms, 0);
        assert!(
            (pieces[0].samples.len() as f64 / 16.0 - 12_050.0).abs() <= 200.0,
            "at the pause"
        );
        assert_eq!(
            pieces[1].samples.len() / 16,
            25_000,
            "the longest a piece can be"
        );
        assert_eq!(pieces[1].start_ms, pieces[0].samples.len() as u64 / 16);
        assert!(pieces.iter().all(|p| p.samples.len() <= 16_000 * 25));
    }

    #[test]
    fn quiet_isnt_transcribed() {
        let mut ck = SpeechChunker::default();
        let quiet: Vec<f32> = (0..16_000 * 30).map(|i| 0.001 * (i as f32).sin()).collect();
        assert!(ck.push(&quiet).is_empty());
        assert_eq!(ck.flush(), None);
    }

    #[test]
    fn time_off_is_counted_but_not_transcribed() {
        let mut ck = SpeechChunker::default();
        let talk = |n: usize| {
            (0..n)
                .map(|i| 0.3 * (i as f32 / 5.0).sin())
                .collect::<Vec<f32>>()
        };
        ck.push(&talk(16_000 * 3));
        let first = ck.skip(16_000 * 10).unwrap();
        assert_eq!(first.start_ms, 0);
        assert_eq!(first.samples.len() / 16, 3000);
        ck.push(&talk(16_000 * 4));
        assert_eq!(ck.flush().unwrap().start_ms, 13_000);
        assert_eq!(ck.at(), 16_000 * 17);
    }
}
