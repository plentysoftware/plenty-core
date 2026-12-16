//! The player running on its own thread: the [`Engine`] fills 20 ms at a time and hands it to a [`Speaker`] (the
//! shell's AAudio on the phone, a stand-in in tests), which waits for room, so the thread keeps time with the sound.
//! The app sends [`Deck`] calls from any thread; what happened comes back through the app's handler, on the deck's
//! thread (hand it on; never call back into the deck while holding a lock it needs). The speaker is opened at the
//! first play and let go after a minute paused, so a paused player holds nothing.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::engine::{Engine, Event, Song, SongInfo};

/// The rate asked of the speaker.
pub const RATE: u32 = 48_000;
/// Frames filled at a time (20 ms at 48 kHz).
pub const PIECE: usize = 960;
/// How long paused before the speaker is let go.
pub const LET_GO_AFTER: Duration = Duration::from_secs(60);

/// Where the sound goes (made and used on the deck's own thread only, so it needn't be Send: AAudio's stream isn't).
pub trait Speaker {
    /// The rate it really plays at.
    fn rate(&self) -> u32;
    /// Starts (or carries on) playing.
    fn start(&mut self) -> Result<(), String>;
    /// Pauses, dropping what's waiting.
    fn pause(&mut self) -> Result<(), String>;
    /// Plays stereo samples (−1 to 1, interleaved), waiting for room.
    fn write(&mut self, stereo: &[f32]) -> Result<(), String>;
}

/// Opens the speaker (at [`RATE`], two channels).
pub type OpenSpeaker = Box<dyn FnMut() -> Result<Box<dyn Speaker>, String> + Send>;
/// Hears what happened.
pub type Handler = Arc<dyn Fn(Event) + Send + Sync>;

enum Cmd {
    PlayNow(Box<dyn Song>, SongInfo, u64, u64),
    Next(Option<(Box<dyn Song>, SongInfo)>),
    Playing(bool),
    Seek(u64),
    FadeOut(u64),
    Stop,
    Crossfade(u64),
    Equaliser(bool, [f32; 10]),
    Quit,
}

/// What the deck is doing, as last seen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// The song playing (its id), if any.
    pub current: Option<String>,
    /// The song waiting to follow it.
    pub next: Option<String>,
    /// Playing, not paused.
    pub playing: bool,
    /// Where in the song, ms.
    pub position_ms: u64,
    /// The song's length, ms, when known.
    pub length_ms: Option<u64>,
    /// The speaker's problem, in Android's words, if it wouldn't play.
    pub problem: Option<String>,
}

/// The player on its thread.
pub struct Deck {
    tx: Mutex<Sender<Cmd>>,
    status: Arc<Mutex<Status>>,
}

impl Deck {
    /// Starts the deck's thread.
    pub fn start(open: OpenSpeaker, handler: Handler) -> Deck {
        let (tx, rx) = channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let s = status.clone();
        let _ = std::thread::Builder::new()
            .name("plenty-deck".into())
            .spawn(move || run(rx, open, handler, s));
        Deck {
            tx: Mutex::new(tx),
            status,
        }
    }

    fn send(&self, c: Cmd) {
        if let Ok(tx) = self.tx.lock() {
            let _ = tx.send(c);
        }
    }

    /// Plays this song now, from `from_ms`, coming up over `fade_ms` (0: straight away).
    pub fn play_now(&self, song: Box<dyn Song>, info: SongInfo, from_ms: u64, fade_ms: u64) {
        self.send(Cmd::PlayNow(song, info, from_ms, fade_ms));
    }

    /// The song to follow, opened ahead of time (None: nothing follows).
    pub fn set_next(&self, next: Option<(Box<dyn Song>, SongInfo)>) {
        self.send(Cmd::Next(next));
    }

    /// Play or pause.
    pub fn set_playing(&self, on: bool) {
        self.send(Cmd::Playing(on));
    }

    /// Moves within the song.
    pub fn seek_ms(&self, ms: u64) {
        self.send(Cmd::Seek(ms));
    }

    /// Fades out over `ms`, then pauses (the sleep timer).
    pub fn fade_out(&self, ms: u64) {
        self.send(Cmd::FadeOut(ms));
    }

    /// Stops and lets the songs go.
    pub fn stop(&self) {
        self.send(Cmd::Stop);
    }

    /// Crossfade, seconds.
    pub fn set_crossfade(&self, secs: u64) {
        self.send(Cmd::Crossfade(secs));
    }

    /// The equaliser: on, and its ten levels (dB).
    pub fn set_equaliser(&self, on: bool, levels: [f32; 10]) {
        self.send(Cmd::Equaliser(on, levels));
    }

    /// What it's doing.
    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Drop for Deck {
    fn drop(&mut self) {
        self.send(Cmd::Quit);
    }
}

fn run(rx: Receiver<Cmd>, mut open: OpenSpeaker, handler: Handler, status: Arc<Mutex<Status>>) {
    let mut engine = Engine::new(RATE);
    let mut speaker: Option<Box<dyn Speaker>> = None;
    let mut started = false;
    let mut paused_at = Instant::now();
    let mut next_id: Option<String> = None;
    let mut buf = vec![0.0f32; PIECE * 2];
    loop {
        // calls first: wait for one while nothing plays
        let first = if engine.playing() {
            match rx.try_recv() {
                Ok(c) => Some(c),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
            }
        } else {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        };
        let mut problem = None;
        let mut calls: Vec<Cmd> = first.into_iter().collect();
        calls.extend(rx.try_iter());
        for c in calls {
            match c {
                Cmd::PlayNow(song, info, from, fade) => {
                    next_id = None;
                    engine.play_now(song, info);
                    if from > 0 {
                        let _ = engine.seek_ms(from);
                    }
                    if fade > 0 {
                        engine.fade_in(fade);
                    }
                }
                Cmd::Next(n) => {
                    next_id = n.as_ref().map(|(_, i)| i.id.clone());
                    engine.set_next(n);
                }
                Cmd::Playing(on) => {
                    if on && engine.current().is_some() {
                        engine.set_playing(true);
                    } else if !on {
                        engine.set_playing(false);
                    }
                }
                Cmd::Seek(ms) => {
                    let _ = engine.seek_ms(ms);
                }
                Cmd::FadeOut(ms) => engine.fade_out_and_stop(ms),
                Cmd::Stop => {
                    engine.stop();
                    next_id = None;
                }
                Cmd::Crossfade(s) => engine.set_crossfade(s),
                Cmd::Equaliser(on, levels) => engine.equaliser().set(on, levels),
                Cmd::Quit => return,
            }
        }
        let playing = engine.playing();
        if playing {
            if speaker.is_none() {
                match open() {
                    // asked for 48 kHz; Android resamples if the speaker runs at another rate
                    Ok(s) => speaker = Some(s),
                    Err(e) => {
                        problem = Some(e);
                        engine.set_playing(false);
                        engine.stop();
                    }
                }
            }
            if let Some(s) = speaker.as_mut() {
                if !started {
                    started = s.start().is_ok();
                }
                engine.fill(&mut buf);
                if let Err(e) = s.write(&buf) {
                    problem = Some(e);
                    speaker = None;
                    started = false;
                }
            }
        } else {
            if started {
                if let Some(s) = speaker.as_mut() {
                    let _ = s.pause();
                }
                started = false;
                paused_at = Instant::now();
            }
            if speaker.is_some() && paused_at.elapsed() >= LET_GO_AFTER {
                speaker = None;
            }
        }
        let events = engine.events();
        for e in &events {
            if matches!(e, Event::Started(id) if Some(id) == next_id.as_ref()) {
                next_id = None;
            }
        }
        if let Ok(mut st) = status.lock() {
            st.current = engine.current().map(str::to_string);
            st.next = next_id.clone();
            st.playing = engine.playing();
            st.position_ms = engine.position_ms();
            st.length_ms = engine.length_ms();
            if problem.is_some() {
                st.problem = problem;
            } else if engine.playing() {
                st.problem = None;
            }
        }
        for e in events {
            handler(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Samples;

    struct Fake {
        got: Arc<Mutex<Vec<f32>>>,
    }

    impl Speaker for Fake {
        fn rate(&self) -> u32 {
            RATE
        }
        fn start(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn pause(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn write(&mut self, stereo: &[f32]) -> Result<(), String> {
            self.got.lock().unwrap().extend_from_slice(stereo);
            // keeps time loosely, as a real speaker waits for room
            std::thread::sleep(Duration::from_millis(1));
            Ok(())
        }
    }

    fn song(v: f32, frames: usize) -> Box<dyn Song> {
        Box::new(Samples {
            rate: RATE,
            channels: 2,
            pcm: vec![v; frames * 2],
            at: 0,
            piece: 256,
        })
    }

    fn info(id: &str) -> SongInfo {
        SongInfo {
            id: id.into(),
            ..Default::default()
        }
    }

    fn wait_for(events: &Arc<Mutex<Vec<Event>>>, e: &Event) -> bool {
        for _ in 0..500 {
            if events.lock().unwrap().contains(e) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    #[test]
    fn plays_on_its_thread_and_joins_the_next() {
        let got = Arc::new(Mutex::new(Vec::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let g = got.clone();
        let ev = events.clone();
        let deck = Deck::start(
            Box::new(move || Ok(Box::new(Fake { got: g.clone() }) as Box<dyn Speaker>)),
            Arc::new(move |e| ev.lock().unwrap().push(e)),
        );
        deck.play_now(song(0.25, PIECE * 200), info("a"), 0, 0);
        assert!(wait_for(&events, &Event::WantNext));
        deck.set_next(Some((song(0.5, PIECE * 2), info("b"))));
        assert!(wait_for(&events, &Event::Started("b".into())));
        assert!(wait_for(&events, &Event::Finished));
        let all = got.lock().unwrap().clone();
        assert!(all.contains(&0.25) && all.contains(&0.5));
        // no gap: the first 0.5 comes straight after the last 0.25
        let last_a = all.iter().rposition(|x| *x == 0.25).unwrap();
        assert_eq!(all[last_a + 1], 0.5);
        let st = deck.status();
        assert!(!st.playing);
    }

    #[test]
    fn a_speaker_that_wont_open_is_said() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev = events.clone();
        let deck = Deck::start(
            Box::new(|| Err("busy".to_string())),
            Arc::new(move |e| ev.lock().unwrap().push(e)),
        );
        deck.play_now(song(0.25, PIECE), info("a"), 0, 0);
        for _ in 0..200 {
            if deck.status().problem.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(deck.status().problem.as_deref(), Some("busy"));
        assert!(!deck.status().playing);
    }
}
