//! A ten-band equaliser and volume levelling, done inside the app so it sounds the same on every phone (Android's own
//! has five bands on most phones, different ones on each): peaking filters at the usual ten frequencies (Q about 1.1,
//! the RBJ cookbook's), the levelling gain before them, then a soft limiter so a boost never crackles.

/// The bands, Hz.
pub const BANDS: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
/// Each band's width.
pub const Q: f64 = 1.1;
/// The most channels filtered.
pub const MAX_CHANNELS: usize = 8;

/// One peaking filter's coefficients, normalised so a0 = 1: b0, b1, b2, a1, a2.
pub fn peaking(rate: u32, freq: f32, gain_db: f32, q: f64) -> [f64; 5] {
    let a = 10f64.powf(f64::from(gain_db) / 40.0);
    let f = f64::from(freq.min(rate as f32 / 2.0 * 0.95));
    let w0 = 2.0 * std::f64::consts::PI * f / f64::from(rate.max(1));
    let alpha = w0.sin() / (2.0 * q);
    let cos = w0.cos();
    let a0 = 1.0 + alpha / a;
    [
        (1.0 + alpha * a) / a0,
        -2.0 * cos / a0,
        (1.0 - alpha * a) / a0,
        -2.0 * cos / a0,
        (1.0 - alpha / a) / a0,
    ]
}

/// Below 0.9 untouched; above it eased towards 1, so peaks never clip harshly.
pub fn limit(x: f64) -> f64 {
    let ax = x.abs();
    if ax <= 0.9 {
        return x;
    }
    let over = ax - 0.9;
    let y = 0.9 + 0.1 * (over / (over + 0.1));
    if x < 0.0 {
        -y
    } else {
        y
    }
}

/// Decibels as a multiplier.
pub fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Volume levelling: the gain to use, from the setting ("album", "track" or "off") and the song's tags, kept between
/// −15 and +12 dB.
pub fn levelling_db(mode: &str, track_db: Option<f64>, album_db: Option<f64>) -> f64 {
    let db = match mode {
        "off" => None,
        "album" => album_db.or(track_db),
        _ => track_db.or(album_db),
    };
    db.unwrap_or(0.0).clamp(-15.0, 12.0)
}

/// The equaliser for one stream of sound.
#[derive(Debug, Clone)]
pub struct Equaliser {
    rate: u32,
    channels: usize,
    on: bool,
    gains: [f32; 10],
    pre: f64,
    coeffs: [[f64; 5]; 10],
    // per band, per channel: x1, x2, y1, y2
    state: Vec<[[f64; 4]; MAX_CHANNELS]>,
}

impl Equaliser {
    /// A flat equaliser for sound at `rate` with `channels`.
    pub fn new(rate: u32, channels: usize) -> Equaliser {
        let mut e = Equaliser {
            rate,
            channels: channels.clamp(1, MAX_CHANNELS),
            on: false,
            gains: [0.0; 10],
            pre: 1.0,
            coeffs: [[1.0, 0.0, 0.0, 0.0, 0.0]; 10],
            state: vec![[[0.0; 4]; MAX_CHANNELS]; 10],
        };
        e.rebuild();
        e
    }

    fn rebuild(&mut self) {
        for (c, (f, g)) in self
            .coeffs
            .iter_mut()
            .zip(BANDS.iter().zip(self.gains.iter()))
        {
            *c = peaking(self.rate, *f, *g, Q);
        }
    }

    /// Turns it on or off with ten levels in dB (picked up straight away).
    pub fn set(&mut self, on: bool, gains: [f32; 10]) {
        self.on = on;
        self.gains = gains.map(|g| g.clamp(-12.0, 12.0));
        self.rebuild();
    }

    /// The levelling gain, dB.
    pub fn set_levelling(&mut self, db: f64) {
        self.pre = db_to_gain(db.clamp(-15.0, 12.0));
    }

    /// A new rate or channel count (a song at another rate): the filters start again.
    pub fn configure(&mut self, rate: u32, channels: usize) {
        if rate != self.rate || channels.clamp(1, MAX_CHANNELS) != self.channels {
            self.rate = rate;
            self.channels = channels.clamp(1, MAX_CHANNELS);
            self.rebuild();
            self.reset();
        }
    }

    /// Forgets what came before (after a seek).
    pub fn reset(&mut self) {
        for s in self.state.iter_mut() {
            *s = [[0.0; 4]; MAX_CHANNELS];
        }
    }

    /// Runs interleaved samples (−1 to 1) through: levelling, the bands, the limiter.
    pub fn process(&mut self, pcm: &mut [f32]) {
        let active = self.on && self.gains.iter().any(|g| *g != 0.0);
        let ch = self.channels;
        for (i, x) in pcm.iter_mut().enumerate() {
            let k = i % ch;
            let mut v = f64::from(*x) * self.pre;
            if active {
                for (b, c) in self.coeffs.iter().enumerate() {
                    if self.gains.get(b).copied().unwrap_or(0.0) == 0.0 {
                        continue;
                    }
                    if let Some(s) = self.state.get_mut(b).and_then(|s| s.get_mut(k)) {
                        let y = c[0] * v + c[1] * s[0] + c[2] * s[1] - c[3] * s[2] - c[4] * s[3];
                        s[1] = s[0];
                        s[0] = v;
                        s[3] = s[2];
                        s[2] = y;
                        v = y;
                    }
                }
            }
            *x = limit(v) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_filter_is_identity() {
        let c = peaking(44100, 1000.0, 0.0, Q);
        assert!((c[0] - 1.0).abs() < 1e-9);
        assert!((c[1] - c[3]).abs() < 1e-9);
        assert!((c[2] - c[4]).abs() < 1e-9);
    }

    #[test]
    fn limiter_never_clips() {
        for x in [-5.0, -1.0, 0.95, 1.5, 10.0] {
            assert!(limit(x).abs() <= 1.0);
        }
        assert_eq!(limit(0.5), 0.5);
    }

    fn tone_level(freq: f32, gains: [f32; 10]) -> f64 {
        let mut e = Equaliser::new(48_000, 1);
        e.set(true, gains);
        let mut pcm: Vec<f32> = (0..48_000)
            .map(|i| {
                (0.1 * (2.0 * std::f64::consts::PI * f64::from(freq) * i as f64 / 48_000.0).sin())
                    as f32
            })
            .collect();
        e.process(&mut pcm);
        let tail = &pcm[24_000..];
        (tail.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / tail.len() as f64).sqrt()
    }

    #[test]
    fn a_boost_boosts_its_band_only() {
        let mut g = [0.0; 10];
        g[5] = 6.0; // 1 kHz
        let flat = tone_level(1000.0, [0.0; 10]);
        let boosted = tone_level(1000.0, g);
        assert!(
            (boosted / flat - db_to_gain(6.0)).abs() < 0.05,
            "{}",
            boosted / flat
        );
        let far = tone_level(8000.0, g) / tone_level(8000.0, [0.0; 10]);
        assert!((far - 1.0).abs() < 0.05, "{far}");
    }

    #[test]
    fn levelling() {
        assert_eq!(levelling_db("album", Some(-3.0), Some(-6.0)), -6.0);
        assert_eq!(levelling_db("track", Some(-3.0), Some(-6.0)), -3.0);
        assert_eq!(levelling_db("album", Some(-3.0), None), -3.0);
        assert_eq!(levelling_db("off", Some(-3.0), None), 0.0);
        assert_eq!(levelling_db("track", Some(-30.0), None), -15.0);
        let mut e = Equaliser::new(48_000, 2);
        e.set_levelling(-6.0);
        let mut pcm = [0.5f32, 0.5];
        e.process(&mut pcm);
        assert!((f64::from(pcm[0]) - 0.5 * db_to_gain(-6.0)).abs() < 1e-6);
    }
}
