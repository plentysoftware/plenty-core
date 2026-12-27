//! The runner: one worker takes the queue's pieces in order with one model loaded, and hands back each piece's lines
//! with their times in the recording. The model is loaded once and again only when it changes; a piece of a
//! recording that's gone is dropped; with no model (or one that won't load) the pieces wait. The end of each piece's
//! words (200 letters) is the hint for the next piece of the same recording (names, spelling), as 0.20.3 did.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::queue::{Job, Queue};

/// How a piece is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Threads (Plenty Voice Recorder: cores − 1, 1 to 4).
    pub threads: i32,
    /// The window (`audio_ctx`): 0 for the full one; FUTO's models read short pieces with a smaller one.
    pub audio_ctx: i32,
    /// The hint: the end of the last piece's words, or "".
    pub prompt: String,
}

/// One line the model heard: from and to (ms into the piece), the words, and how sure the model was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// Start, ms into the piece.
    pub start_ms: u64,
    /// End, ms into the piece.
    pub end_ms: u64,
    /// What was said (one line).
    pub text: String,
    /// How sure the model was of these words, in thousandths (Plenty Core 0.35.0, TALK-07): the mean probability
    /// of the line's word tokens (whisper.cpp's own, special tokens left out). `None` when the model didn't say.
    pub confidence: Option<u16>,
}

/// Below this (in thousandths) a line's words aren't shown on their own, only that something was said (TALK-07:
/// no words at low confidence, so a made-up line never reads as what someone said).
pub const SHOW_FLOOR: u16 = 500;

impl Segment {
    /// Whether the words are sure enough to show: at or over `floor`, or the model didn't say.
    ///
    /// ```
    /// use plenty_transcribe::runner::{Segment, SHOW_FLOOR};
    /// let s = |c| Segment { start_ms: 0, end_ms: 1, text: "Hello".into(), confidence: c };
    /// assert!(s(Some(900)).sure(SHOW_FLOOR));
    /// assert!(!s(Some(320)).sure(SHOW_FLOOR));
    /// assert!(s(None).sure(SHOW_FLOOR));
    /// ```
    pub fn sure(&self, floor: u16) -> bool {
        self.confidence.is_none_or(|c| c >= floor)
    }
}

/// The mean of token probabilities (0 to 1) as thousandths, or `None` for no tokens.
///
/// ```
/// assert_eq!(plenty_transcribe::runner::confidence(&[0.9, 0.7]), Some(800));
/// assert_eq!(plenty_transcribe::runner::confidence(&[]), None);
/// ```
pub fn confidence(probabilities: &[f32]) -> Option<u16> {
    if probabilities.is_empty() {
        return None;
    }
    let sum: f64 = probabilities
        .iter()
        .map(|p| f64::from(p.clamp(0.0, 1.0)))
        .sum();
    let mean = sum / probabilities.len() as f64;
    // 0 to 1000 always fits a u16
    Some((mean * 1000.0).round().clamp(0.0, 1000.0) as u16)
}

/// Which language a model writes down (TALK-07: the label says "English only" for an English-only model).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// An English-only model (FUTO's English-39 and English-74, whisper.cpp's `.en` models).
    EnglishOnly,
    /// A model that knows more languages (it guesses which).
    Many,
}

impl Language {
    /// The shared word for the label (`plenty_ui::words::word` of it): "English only" or "Many languages".
    pub fn word_key(self) -> &'static str {
        match self {
            Language::EnglishOnly => "plenty_core_transcribe_english_only",
            Language::Many => "plenty_core_transcribe_many_languages",
        }
    }
}

/// A speech model.
pub trait Engine {
    /// Loads the model in this file (replacing any loaded). An error in plain words when it won't load.
    fn load(&mut self, model: &Path) -> Result<(), String>;
    /// Writes down one piece (16 kHz mono, -1 to 1). `stop` is checked as it goes; stopped gives no lines.
    fn transcribe(
        &mut self,
        samples: &[f32],
        options: &Options,
        stop: Arc<AtomicBool>,
    ) -> Result<Vec<Segment>, String>;
}

/// The model to use now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    /// Its file.
    pub file: PathBuf,
    /// FUTO's (read with the quick window).
    pub quick: bool,
}

/// What one step did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Nothing waits.
    Idle,
    /// No model: the pieces wait (the app says so).
    NoModel,
    /// The model wouldn't load: the pieces wait, with its words.
    WontLoad(String),
    /// A piece of a recording that's gone was dropped.
    Dropped(String),
    /// A piece was written down: the recording's queue id, and its lines in the recording's time (maybe none).
    Lines(String, Vec<Segment>),
    /// Stopped part of the way: the piece stays for next time.
    Stopped,
}

/// The worker's state.
pub struct Runner<E: Engine> {
    engine: E,
    loaded: Option<PathBuf>,
    prompts: HashMap<String, String>,
    stop: Arc<AtomicBool>,
    threads: i32,
}

/// The window FUTO's models read a piece with: a frame each 20 ms (320 samples) plus 128, at most 1500.
pub fn quick_ctx(samples: usize) -> i32 {
    (samples.div_ceil(320) + 128).min(1500) as i32
}

impl<E: Engine> Runner<E> {
    /// A runner with `threads` for the model.
    pub fn new(engine: E, threads: i32) -> Runner<E> {
        Runner {
            engine,
            loaded: None,
            prompts: HashMap::new(),
            stop: Arc::new(AtomicBool::new(false)),
            threads: threads.max(1),
        }
    }

    /// The flag that stops the piece being read (Stop transcribing, a recording deleted, the model changed).
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    /// The model changed or was deleted: it's loaded again for the next piece.
    pub fn model_changed(&mut self) {
        self.loaded = None;
    }

    /// Does the next piece. `known` says whether a recording (by its queue id) is still there; `model` is the model
    /// to use, if any.
    pub fn step(
        &mut self,
        queue: &Queue,
        model: Option<&ModelChoice>,
        known: &dyn Fn(&str) -> bool,
    ) -> Step {
        let Some(job) = queue.jobs().into_iter().next() else {
            return Step::Idle;
        };
        if !known(&job.id) {
            Queue::done(&job);
            return Step::Dropped(job.id);
        }
        let Some(model) = model else {
            return Step::NoModel;
        };
        if self.loaded.as_ref() != Some(&model.file) {
            self.loaded = None;
            if let Err(e) = self.engine.load(&model.file) {
                return Step::WontLoad(e);
            }
            self.loaded = Some(model.file.clone());
        }
        self.read(&job, model.quick)
    }

    fn read(&mut self, job: &Job, quick: bool) -> Step {
        let samples = Queue::read(job).unwrap_or_default();
        self.stop.store(false, Ordering::SeqCst);
        let options = Options {
            threads: self.threads,
            audio_ctx: if quick { quick_ctx(samples.len()) } else { 0 },
            prompt: self.prompts.get(&job.id).cloned().unwrap_or_default(),
        };
        let heard = self
            .engine
            .transcribe(&samples, &options, self.stop.clone());
        if self.stop.load(Ordering::SeqCst) {
            return Step::Stopped;
        }
        // a piece of something dropped meanwhile isn't used
        if !job.file.exists() {
            return Step::Dropped(job.id.clone());
        }
        Queue::done(job);
        let lines: Vec<Segment> = heard
            .unwrap_or_default()
            .into_iter()
            .map(|s| Segment {
                start_ms: job.start_ms + s.start_ms,
                end_ms: job.start_ms + s.end_ms,
                text: s.text,
                confidence: s.confidence,
            })
            .collect();
        if !lines.is_empty() {
            let all: String = lines
                .iter()
                .map(|l| l.text.trim())
                .collect::<Vec<_>>()
                .join("\n");
            let chars: Vec<char> = all.trim().chars().collect();
            let tail: String = chars
                .get(chars.len().saturating_sub(200)..)
                .unwrap_or(&[])
                .iter()
                .collect();
            self.prompts.insert(job.id.clone(), tail);
        }
        Step::Lines(job.id.clone(), lines)
    }
}

/// One line of whisper's text: tabs and new lines become spaces (0.20.3's `one_line`).
pub fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Fake {
        loads: Rc<RefCell<Vec<PathBuf>>>,
        seen: Rc<RefCell<Vec<Options>>>,
        refuse: bool,
    }

    impl Engine for Fake {
        fn load(&mut self, model: &Path) -> Result<(), String> {
            if self.refuse {
                return Err("The model wouldn't load.".into());
            }
            self.loads.borrow_mut().push(model.to_path_buf());
            Ok(())
        }
        fn transcribe(
            &mut self,
            samples: &[f32],
            o: &Options,
            _: Arc<AtomicBool>,
        ) -> Result<Vec<Segment>, String> {
            self.seen.borrow_mut().push(o.clone());
            Ok(vec![Segment {
                start_ms: 100,
                end_ms: 900,
                text: format!("{} samples", samples.len()),
                confidence: Some(870),
            }])
        }
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("plenty-runner-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn pieces_in_order_one_model_load() {
        let d = dir("order");
        let q = Queue::new(&d).unwrap();
        q.add(1, "a", 0, &vec![0.1; 16_000]).unwrap();
        q.add(2, "gone", 0, &[0.1]).unwrap();
        q.add(3, "a", 8000, &vec![0.1; 160_000]).unwrap();
        let fake = Fake::default();
        let loads = fake.loads.clone();
        let seen = fake.seen.clone();
        let mut r = Runner::new(fake, 3);
        let known = |id: &str| id == "a";
        assert_eq!(
            r.step(&q, None, &known),
            Step::NoModel,
            "no model: the pieces wait"
        );
        assert_eq!(q.jobs().len(), 3);
        let m = ModelChoice {
            file: d.join("english-39.bin"),
            quick: true,
        };
        assert_eq!(
            r.step(&q, Some(&m), &known),
            Step::Lines(
                "a".into(),
                vec![Segment {
                    start_ms: 100,
                    end_ms: 900,
                    text: "16000 samples".into(),
                    confidence: Some(870),
                }]
            )
        );
        assert_eq!(r.step(&q, Some(&m), &known), Step::Dropped("gone".into()));
        assert_eq!(
            r.step(&q, Some(&m), &known),
            Step::Lines(
                "a".into(),
                vec![Segment {
                    start_ms: 8100,
                    end_ms: 8900,
                    text: "160000 samples".into(),
                    confidence: Some(870),
                }]
            )
        );
        assert_eq!(r.step(&q, Some(&m), &known), Step::Idle);
        assert_eq!(loads.borrow().len(), 1, "loaded once");
        let seen = seen.borrow();
        assert_eq!(seen[0].audio_ctx, 178);
        assert_eq!(seen[1].audio_ctx, 628);
        assert_eq!(
            seen[1].prompt, "16000 samples",
            "the last piece's words as the hint"
        );
        assert_eq!(seen[0].threads, 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_model_that_wont_load_leaves_the_pieces() {
        let d = dir("refuse");
        let q = Queue::new(&d).unwrap();
        q.add(1, "a", 0, &[0.1]).unwrap();
        let mut r = Runner::new(
            Fake {
                refuse: true,
                ..Fake::default()
            },
            1,
        );
        let m = ModelChoice {
            file: d.join("x.bin"),
            quick: false,
        };
        assert_eq!(
            r.step(&q, Some(&m), &|_| true),
            Step::WontLoad("The model wouldn't load.".into())
        );
        assert_eq!(q.jobs().len(), 1);
        r.model_changed();
        assert_eq!(quick_ctx(16_000 * 30), 1500);
        assert_eq!(one_line("a\tb\nc"), "a b c");
        let _ = std::fs::remove_dir_all(&d);
    }
}
