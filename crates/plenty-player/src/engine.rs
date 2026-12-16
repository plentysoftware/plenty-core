//! The player: one song playing, the next one opened and decoded before it's needed, joined with no gap (or
//! crossfaded, never inside one album), each at its own levelling, through the equaliser, out to the speaker at one
//! rate. The app's audio thread calls [`Engine::fill`]; everything else (play, pause, seek, the next song) is a call
//! on the engine between fills, and what happened comes back as [`Event`]s.

use crate::eq::{db_to_gain, Equaliser};
use crate::gapless::{Trim, Trimmer};

/// A decoded song: interleaved samples (−1 to 1) a piece at a time.
pub trait Song: Send {
    /// Samples a second.
    fn rate(&self) -> u32;
    /// Channels (1 or 2; more are folded to two).
    fn channels(&self) -> usize;
    /// Its length in frames, when known.
    fn frames(&self) -> Option<u64>;
    /// The next piece; None at the end.
    fn next_piece(&mut self) -> Result<Option<Vec<f32>>, String>;
    /// Moves to a moment.
    fn seek_ms(&mut self, ms: u64) -> Result<(), String>;
}

/// What the app tells the engine about a song when it hands it over.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SongInfo {
    /// The app's id for it (Music: `sourceId|itemId`).
    pub id: String,
    /// Its album, so crossfade never splits one ("" for none).
    pub album: String,
    /// Levelling, dB.
    pub gain_db: f64,
    /// The encoder's delay and padding.
    pub trim: Trim,
}

/// What happened while filling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A song started (the next one took over, gapless or crossfaded).
    Started(String),
    /// A song came to its end by itself, after being heard for this many ms.
    Ended(String, u64),
    /// Time to hand over the next song (the one playing has started).
    WantNext,
    /// Nothing more to play.
    Finished,
    /// A song couldn't be decoded (its id, and why); the next one plays.
    Failed(String, String),
    /// The fade (sleep timer) ended: playing has stopped.
    FadedOut,
}

struct Loaded {
    song: Box<dyn Song>,
    info: SongInfo,
    trimmer: Trimmer,
    // stereo samples at the output rate, waiting to play
    buf: Vec<f32>,
    // where the resampler is between the song's frames
    phase: f64,
    last: [f32; 2],
    played: u64,
    total: Option<u64>,
    ended: bool,
}

impl Loaded {
    fn new(song: Box<dyn Song>, info: SongInfo, out_rate: u32) -> Loaded {
        let ch = song.channels().max(1);
        let total = song.frames().map(|f| {
            let real = info
                .trim
                .frames
                .unwrap_or_else(|| f.saturating_sub(info.trim.delay + info.trim.padding));
            real * u64::from(out_rate) / u64::from(song.rate().max(1))
        });
        Loaded {
            trimmer: Trimmer::new(info.trim, ch),
            song,
            info,
            buf: Vec::new(),
            phase: 0.0,
            last: [0.0; 2],
            played: 0,
            total,
            ended: false,
        }
    }

    fn remaining(&self) -> Option<u64> {
        self.total.map(|t| t.saturating_sub(self.played))
    }

    /// Fills `buf` with at least `frames` stereo frames (fewer at the end).
    fn ensure(&mut self, frames: usize, out_rate: u32) -> Result<(), String> {
        let ch = self.song.channels().max(1);
        let step = f64::from(self.song.rate().max(1)) / f64::from(out_rate.max(1));
        while !self.ended && self.buf.len() < frames * 2 {
            let Some(piece) = self.song.next_piece()? else {
                self.trimmer.finish();
                self.ended = true;
                break;
            };
            let piece = self.trimmer.push(&piece);
            // to stereo
            let stereo: Vec<[f32; 2]> = piece
                .chunks_exact(ch)
                .map(|f| match f {
                    [m] => [*m, *m],
                    [l, r, ..] => [*l, *r],
                    _ => [0.0, 0.0],
                })
                .collect();
            if (step - 1.0).abs() < 1e-9 {
                for s in stereo {
                    self.buf.extend_from_slice(&s);
                }
                continue;
            }
            // to the output rate: straight lines between frames (the song's own rate is kept by most phones'
            // speakers; this is for the odd song at 44.1 kHz on a 48 kHz speaker)
            let mut prev = self.last;
            for s in stereo {
                while self.phase < 1.0 {
                    let t = self.phase as f32;
                    self.buf.push(prev[0] + (s[0] - prev[0]) * t);
                    self.buf.push(prev[1] + (s[1] - prev[1]) * t);
                    self.phase += step;
                }
                self.phase -= 1.0;
                prev = s;
            }
            self.last = prev;
        }
        Ok(())
    }

    /// Takes up to `frames` frames, at its levelling.
    fn take(&mut self, frames: usize) -> Vec<f32> {
        let n = (frames * 2).min(self.buf.len());
        let g = db_to_gain(self.info.gain_db) as f32;
        let out: Vec<f32> = self.buf.drain(..n).map(|x| x * g).collect();
        self.played += (out.len() / 2) as u64;
        out
    }

    fn done(&self) -> bool {
        self.ended && self.buf.is_empty()
    }
}

/// The player.
pub struct Engine {
    rate: u32,
    current: Option<Loaded>,
    next: Option<Loaded>,
    eq: Equaliser,
    crossfade_ms: u64,
    playing: bool,
    volume: f32,
    // the fade: per frame change, and whether it ends in a stop
    fade_step: f32,
    fade_to: f32,
    stop_after_fade: bool,
    events: Vec<Event>,
}

impl Engine {
    /// A player for a speaker at `rate`, two channels.
    pub fn new(rate: u32) -> Engine {
        Engine {
            rate,
            current: None,
            next: None,
            eq: Equaliser::new(rate, 2),
            crossfade_ms: 0,
            playing: false,
            volume: 1.0,
            fade_step: 0.0,
            fade_to: 1.0,
            stop_after_fade: false,
            events: Vec::new(),
        }
    }

    /// The speaker's rate.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The equaliser (its levels change straight away).
    pub fn equaliser(&mut self) -> &mut Equaliser {
        &mut self.eq
    }

    /// Crossfade, seconds (0: off).
    pub fn set_crossfade(&mut self, secs: u64) {
        self.crossfade_ms = secs.min(12) * 1000;
    }

    /// Plays this song now (what was playing and what was next are let go).
    pub fn play_now(&mut self, song: Box<dyn Song>, info: SongInfo) {
        self.eq.reset();
        let id = info.id.clone();
        self.current = Some(Loaded::new(song, info, self.rate));
        self.next = None;
        self.playing = true;
        self.volume = 1.0;
        self.fade_step = 0.0;
        self.events.push(Event::Started(id));
        self.events.push(Event::WantNext);
    }

    /// The song to play after this one, opened ahead of time.
    pub fn set_next(&mut self, song: Option<(Box<dyn Song>, SongInfo)>) {
        self.next = song.map(|(s, i)| Loaded::new(s, i, self.rate));
    }

    /// Whether a next song is waiting.
    pub fn has_next(&self) -> bool {
        self.next.is_some()
    }

    /// Play or pause (a short fade either way, so there's no click).
    pub fn set_playing(&mut self, on: bool) {
        if on {
            self.playing = true;
            self.stop_after_fade = false;
            self.fade(1.0, 80);
        } else {
            self.fade(0.0, 80);
            self.stop_after_fade = true;
        }
    }

    /// Fades out over `ms`, then stops (the sleep timer: 10 seconds).
    pub fn fade_out_and_stop(&mut self, ms: u64) {
        self.fade(0.0, ms);
        self.stop_after_fade = true;
    }

    /// Starts from silence and comes up over `ms` (Plenty Clock's wake-up music).
    pub fn fade_in(&mut self, ms: u64) {
        self.playing = true;
        self.stop_after_fade = false;
        self.volume = 0.0;
        self.fade(1.0, ms);
    }

    fn fade(&mut self, to: f32, ms: u64) {
        let frames = (ms * u64::from(self.rate) / 1000).max(1) as f32;
        self.fade_to = to;
        self.fade_step = (to - self.volume) / frames;
    }

    /// Whether it's playing.
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// The song playing.
    pub fn current(&self) -> Option<&str> {
        self.current.as_ref().map(|c| c.info.id.as_str())
    }

    /// Where in the song, ms.
    pub fn position_ms(&self) -> u64 {
        self.current
            .as_ref()
            .map(|c| c.played * 1000 / u64::from(self.rate.max(1)))
            .unwrap_or(0)
    }

    /// The song's length, ms, when known.
    pub fn length_ms(&self) -> Option<u64> {
        self.current
            .as_ref()
            .and_then(|c| c.total)
            .map(|t| t * 1000 / u64::from(self.rate.max(1)))
    }

    /// Moves within the song.
    pub fn seek_ms(&mut self, ms: u64) -> Result<(), String> {
        let rate = self.rate;
        if let Some(c) = self.current.as_mut() {
            c.song.seek_ms(ms)?;
            c.buf.clear();
            c.trimmer.seeked();
            c.ended = false;
            c.played = ms * u64::from(rate) / 1000;
            self.eq.reset();
        }
        Ok(())
    }

    /// Stops and lets everything go.
    pub fn stop(&mut self) {
        self.current = None;
        self.next = None;
        self.playing = false;
    }

    /// What happened since last asked.
    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn crossfading_with_next(&self) -> bool {
        let (Some(c), Some(n)) = (&self.current, &self.next) else {
            return false;
        };
        if self.crossfade_ms == 0 || (!c.info.album.is_empty() && c.info.album == n.info.album) {
            return false;
        }
        let window = self.crossfade_ms * u64::from(self.rate) / 1000;
        c.remaining().map(|r| r <= window).unwrap_or(false)
    }

    fn advance(&mut self) {
        if let Some(c) = self.current.take() {
            let ms = c.played * 1000 / u64::from(self.rate.max(1));
            self.events.push(Event::Ended(c.info.id, ms));
        }
        match self.next.take() {
            Some(n) => {
                self.events.push(Event::Started(n.info.id.clone()));
                self.events.push(Event::WantNext);
                self.current = Some(n);
            }
            None => {
                self.playing = false;
                self.events.push(Event::Finished);
            }
        }
    }

    /// Fills the speaker's buffer (stereo, interleaved). Silence while paused or with nothing to play.
    pub fn fill(&mut self, out: &mut [f32]) {
        out.iter_mut().for_each(|x| *x = 0.0);
        if !self.playing {
            return;
        }
        let frames = out.len() / 2;
        let mut at = 0usize;
        while at < frames {
            let want = frames - at;
            let rate = self.rate;
            // the song playing
            let piece = match self.current.as_mut() {
                None => break,
                Some(c) => {
                    if let Err(e) = c.ensure(want, rate) {
                        let id = c.info.id.clone();
                        self.events.push(Event::Failed(id, e));
                        c.ended = true;
                        c.buf.clear();
                    }
                    c.take(want)
                }
            };
            let got = piece.len() / 2;
            if let Some(dst) = out.get_mut(at * 2..at * 2 + piece.len()) {
                dst.copy_from_slice(&piece);
            }
            // crossfade: the next song comes in under the end of this one
            if self.crossfading_with_next() && got > 0 {
                let window = (self.crossfade_ms * u64::from(rate) / 1000).max(1) as f32;
                let remaining = self
                    .current
                    .as_ref()
                    .and_then(Loaded::remaining)
                    .unwrap_or(0) as f32;
                if let Some(n) = self.next.as_mut() {
                    if n.ensure(got, rate).is_ok() {
                        let incoming = n.take(got);
                        for (i, pair) in incoming.as_chunks::<2>().0.iter().enumerate() {
                            let t = ((remaining + (got - i) as f32) / window).clamp(0.0, 1.0);
                            // equal-power: the outgoing at cos, the incoming at sin
                            let (go, come) = (
                                (t * std::f32::consts::FRAC_PI_2).sin(),
                                (t * std::f32::consts::FRAC_PI_2).cos(),
                            );
                            for (k, v) in pair.iter().enumerate() {
                                if let Some(o) = out.get_mut((at + i) * 2 + k) {
                                    *o = *o * go + v * come;
                                }
                            }
                        }
                    }
                }
            }
            at += got;
            let done = self.current.as_ref().map(Loaded::done).unwrap_or(true);
            if done {
                // with crossfade, the next song already played its start under this one, so it carries on from there
                self.advance();
                if self.current.is_none() {
                    break;
                }
            } else if got == 0 {
                break;
            }
        }
        // the equaliser on everything, then play/pause and sleep fades
        let (pcm, _) = out.split_at_mut(at * 2);
        self.eq.process(pcm);
        // a pause or the sleep timer's fade silences what follows it; a song list that simply ended keeps its last
        // frames (beyond them is silence already)
        let mut faded = false;
        for pair in out.as_chunks_mut::<2>().0.iter_mut() {
            if self.fade_step != 0.0 {
                self.volume += self.fade_step;
                let reached = (self.fade_step > 0.0 && self.volume >= self.fade_to)
                    || (self.fade_step < 0.0 && self.volume <= self.fade_to);
                if reached {
                    self.volume = self.fade_to;
                    self.fade_step = 0.0;
                    if self.stop_after_fade && self.fade_to == 0.0 {
                        self.playing = false;
                        self.stop_after_fade = false;
                        self.volume = 1.0;
                        self.events.push(Event::FadedOut);
                        faded = true;
                        for x in pair.iter_mut() {
                            *x = 0.0;
                        }
                        continue;
                    }
                }
            }
            if faded {
                pair.iter_mut().for_each(|x| *x = 0.0);
            } else {
                pair.iter_mut().for_each(|x| *x *= self.volume);
            }
        }
    }
}

/// A song made of samples already in memory (tests, short sounds).
pub struct Samples {
    /// Rate.
    pub rate: u32,
    /// Channels.
    pub channels: usize,
    /// The samples.
    pub pcm: Vec<f32>,
    /// Where it's at.
    pub at: usize,
    /// Piece size, frames.
    pub piece: usize,
}

impl Song for Samples {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn channels(&self) -> usize {
        self.channels
    }
    fn frames(&self) -> Option<u64> {
        Some((self.pcm.len() / self.channels.max(1)) as u64)
    }
    fn next_piece(&mut self) -> Result<Option<Vec<f32>>, String> {
        if self.at >= self.pcm.len() {
            return Ok(None);
        }
        let end = (self.at + self.piece * self.channels).min(self.pcm.len());
        let p = self.pcm.get(self.at..end).map(<[f32]>::to_vec);
        self.at = end;
        Ok(p)
    }
    fn seek_ms(&mut self, ms: u64) -> Result<(), String> {
        self.at = ((ms * u64::from(self.rate) / 1000) as usize * self.channels).min(self.pcm.len());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(value: f32, frames: usize) -> Box<dyn Song> {
        Box::new(Samples {
            rate: 1000,
            channels: 2,
            pcm: vec![value; frames * 2],
            at: 0,
            piece: 7,
        })
    }

    fn info(id: &str, album: &str) -> SongInfo {
        SongInfo {
            id: id.into(),
            album: album.into(),
            ..SongInfo::default()
        }
    }

    #[test]
    fn gapless_join_has_no_gap() {
        let mut e = Engine::new(1000);
        e.play_now(song(0.25, 100), info("a", "x"));
        e.set_next(Some((song(0.5, 100), info("b", "x"))));
        let mut out = vec![0.0f32; 400];
        e.fill(&mut out);
        // 100 frames of a, then b straight on: never a zero between them
        assert!(out.iter().all(|x| *x > 0.2), "a gap");
        assert!((out[198] - 0.25).abs() < 1e-6 && (out[200] - 0.5).abs() < 1e-6);
        let ev = e.events();
        assert!(ev.contains(&Event::Ended("a".into(), 100)));
        assert!(ev.contains(&Event::Started("b".into())));
    }

    #[test]
    fn trimmed_delay_and_padding() {
        let mut e = Engine::new(1000);
        let mut pcm = vec![0.0f32; 10 * 2];
        pcm.extend(vec![0.5f32; 80 * 2]);
        pcm.extend(vec![0.0f32; 10 * 2]);
        let s = Box::new(Samples {
            rate: 1000,
            channels: 2,
            pcm,
            at: 0,
            piece: 16,
        });
        e.play_now(
            s,
            SongInfo {
                id: "a".into(),
                trim: Trim {
                    delay: 10,
                    padding: 10,
                    frames: None,
                },
                ..SongInfo::default()
            },
        );
        e.set_next(Some((song(0.25, 50), info("b", ""))));
        let mut out = vec![0.0f32; 200];
        e.fill(&mut out);
        assert!(out[..160].iter().all(|x| (*x - 0.5).abs() < 1e-6));
        assert!(out[160..].iter().all(|x| (*x - 0.25).abs() < 1e-6));
        assert_eq!(e.length_ms(), Some(50));
    }

    #[test]
    fn crossfade_but_never_inside_an_album() {
        let mut e = Engine::new(1000);
        e.set_crossfade(1);
        e.play_now(song(1.0, 3000), info("a", "x"));
        e.set_next(Some((song(0.0, 3000), info("b", "y"))));
        let mut out = vec![0.0f32; 2 * 2500];
        e.fill(&mut out);
        // half way through the last second the two are mixed
        let mid = out[2 * 2500 - 2];
        assert!(mid > 0.6 && mid < 0.8, "{mid}");
        let mut e = Engine::new(1000);
        e.set_crossfade(1);
        e.play_now(song(1.0, 3000), info("a", "x"));
        e.set_next(Some((song(0.0, 3000), info("b", "x"))));
        let mut out = vec![0.0f32; 2 * 2500];
        e.fill(&mut out);
        assert!((out[2 * 2500 - 2] - 0.9).abs() < 0.11, "the limiter only");
    }

    #[test]
    fn the_last_song_ending_keeps_its_last_frames() {
        let mut e = Engine::new(1000);
        e.play_now(song(0.5, 100), info("a", ""));
        let mut out = vec![0.0f32; 400];
        e.fill(&mut out);
        assert_eq!(out[198], 0.5);
        assert_eq!(out[200], 0.0);
        assert!(e.events().contains(&Event::Finished));
    }

    #[test]
    fn sleep_fade_stops() {
        let mut e = Engine::new(1000);
        e.play_now(song(0.5, 5000), info("a", ""));
        e.fade_out_and_stop(100);
        let mut out = vec![0.0f32; 400];
        e.fill(&mut out);
        assert!(out[0] > out[150]);
        assert!(!e.playing());
        assert!(e.events().contains(&Event::FadedOut));
    }

    #[test]
    fn resampled_and_seek() {
        let mut e = Engine::new(2000);
        e.play_now(song(0.5, 1000), info("a", ""));
        let mut out = vec![0.0f32; 2 * 1000];
        e.fill(&mut out);
        assert_eq!(e.position_ms(), 500);
        e.seek_ms(900).unwrap();
        assert_eq!(e.position_ms(), 900);
        let mut out = vec![0.0f32; 2 * 1000];
        e.fill(&mut out);
        assert!(e.events().contains(&Event::Finished));
    }
}
