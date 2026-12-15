//! The sums behind the `Waveform` and `PlayerCard` pieces (Plenty Voice Recorder first; Music and Talk's voicemail
//! can use them): a recording's bars fitted to the width, the newest bars while recording, where a tap lands, the
//! markers' places, the times as a clock ("12:04", "1:02:03"), and the words a screen reader says.
//!
//! ```
//! use plenty_ui::waveform::{clock, fit, spoken};
//! assert_eq!(fit(&[0, 255, 0, 0], 2), vec![1.0, 0.0]);
//! assert_eq!(clock(724_000), "12:04");
//! assert_eq!(spoken(724_000, 2_538_000), "At 12:04 of 42:18");
//! ```

use crate::words::fill;

/// How far a screen reader's swipe moves (five seconds).
pub const NUDGE_MS: u64 = 5_000;
/// How far Back and Forward move (ten seconds).
pub const SKIP_MS: u64 = 10_000;

fn level(b: u8) -> f32 {
    f32::from(b) / 255.0
}

/// A recording's bars (0 to 255, as `plenty_audio::peaks` makes them) as `n` bars from 0 to 1, each the loudest of
/// its part, so a short loud word never disappears. Fewer bars than `n` are spread out as they are.
pub fn fit(bars: &[u8], n: usize) -> Vec<f32> {
    if n == 0 || bars.is_empty() {
        return Vec::new();
    }
    if bars.len() <= n {
        return bars.iter().copied().map(level).collect();
    }
    (0..n)
        .map(|i| {
            let from = i * bars.len() / n;
            let to = ((i + 1) * bars.len() / n).max(from + 1);
            bars.get(from..to.min(bars.len()))
                .and_then(|part| part.iter().copied().max())
                .map(level)
                .unwrap_or(0.0)
        })
        .collect()
}

/// While recording: the newest `n` bars, oldest first, with silence before them until there are `n`.
pub fn latest(bars: &[u8], n: usize) -> Vec<f32> {
    let from = bars.len().saturating_sub(n);
    let mut out = vec![0.0; n.saturating_sub(bars.len() - from)];
    out.extend(bars.iter().skip(from).copied().map(level));
    out
}

/// Where `at` is, from 0 to 1, in a sound `of` long.
pub fn fraction(at_ms: u64, of_ms: u64) -> f32 {
    if of_ms == 0 {
        return 0.0;
    }
    (at_ms.min(of_ms) as f64 / of_ms as f64) as f32
}

/// The time a tap at `f` (0 to 1) lands on.
pub fn ms_at(f: f32, of_ms: u64) -> u64 {
    let f = if f.is_finite() {
        f.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (f64::from(f) * of_ms as f64).round() as u64
}

/// The markers (ms from the start) as places from 0 to 1, leaving out any past the end.
pub fn markers(marks: &[i64], of_ms: u64) -> Vec<f32> {
    marks
        .iter()
        .filter(|&&m| m >= 0 && (m as u64) <= of_ms)
        .map(|&m| fraction(m as u64, of_ms))
        .collect()
}

/// A time as a clock: "0:07", "12:04", "1:02:03".
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// "12:04 of 42:18", for the player card's line.
pub fn of(at_ms: u64, of_ms: u64) -> String {
    fill("plenty_core_wave_of", &[&clock(at_ms), &clock(of_ms)])
}

/// What a screen reader says for the waveform: "At 12:04 of 42:18".
pub fn spoken(at_ms: u64, of_ms: u64) -> String {
    fill("plenty_core_wave_at", &[&clock(at_ms), &clock(of_ms)])
}

/// Where a move of `by` steps of `step_ms` lands (a swipe: [`NUDGE_MS`]; Back and Forward: [`SKIP_MS`]), kept inside
/// the sound.
pub fn moved(at_ms: u64, of_ms: u64, by: i64, step_ms: u64) -> u64 {
    let to = at_ms as i128 + i128::from(by) * i128::from(step_ms);
    to.clamp(0, i128::from(of_ms)) as u64
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn fitting_keeps_the_loudest_of_each_part() {
        let bars: Vec<u8> = (0..1000).map(|i| if i == 503 { 255 } else { 10 }).collect();
        let f = fit(&bars, 100);
        assert_eq!(f.len(), 100);
        assert_eq!(
            f.iter().filter(|&&b| b == 1.0).count(),
            1,
            "one loud bar stays"
        );
        assert_eq!(fit(&[51, 102], 10), vec![0.2, 0.4]);
        assert!(fit(&[], 10).is_empty() && fit(&[1], 0).is_empty());
        // an odd number of bars still lands every one in a part
        let f = fit(&[1, 2, 3, 4, 5, 6, 7], 3);
        assert_eq!(f.len(), 3);
        assert_eq!(f[2], level(7));
    }

    #[test]
    fn the_newest_bars_while_recording() {
        assert_eq!(latest(&[255, 0], 4), vec![0.0, 0.0, 1.0, 0.0]);
        assert_eq!(latest(&[0, 0, 255, 255], 2), vec![1.0, 1.0]);
        assert_eq!(latest(&[], 3), vec![0.0; 3]);
    }

    #[test]
    fn places_and_times() {
        assert_eq!(fraction(500, 1000), 0.5);
        assert_eq!(fraction(5, 0), 0.0);
        assert_eq!(fraction(2000, 1000), 1.0);
        assert_eq!(ms_at(0.25, 2000), 500);
        assert_eq!(ms_at(-1.0, 2000), 0);
        assert_eq!(ms_at(f32::NAN, 2000), 0);
        assert_eq!(markers(&[0, 500, 3000, -4], 1000), vec![0.0, 0.5]);
        assert_eq!(clock(7_999), "0:07");
        assert_eq!(clock(3_723_000), "1:02:03");
        assert_eq!(of(724_000, 2_538_000), "12:04 of 42:18");
        assert_eq!(moved(3_000, 60_000, -1, SKIP_MS), 0);
        assert_eq!(moved(55_000, 60_000, 1, SKIP_MS), 60_000);
        assert_eq!(moved(20_000, 60_000, 1, NUDGE_MS), 25_000);
    }

    #[test]
    fn every_word_is_there() {
        for k in [
            "plenty_core_wave_at",
            "plenty_core_wave_hint",
            "plenty_core_wave_of",
            "plenty_core_back_10",
            "plenty_core_forward_10",
            "plenty_core_play",
            "plenty_core_pause",
            "plenty_core_play_named",
            "plenty_core_pause_named",
            "plenty_core_speed_spoken",
        ] {
            assert!(crate::words::has(k), "{k}");
        }
    }
}
