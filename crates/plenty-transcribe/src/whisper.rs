//! whisper.cpp through `whisper-rs` (feature `whisper`): Plenty Voice Recorder 0.20.3's settings exactly. Greedy;
//! English for English-only models, the model's own guess for ones that know more; each piece read on its own with
//! the hint; blank and non-speech tokens suppressed; the window given; lines the model thinks are silence (over
//! 0.85) left out; times in ms.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::runner::{confidence, one_line, Engine, Language, Options, Segment};

/// A line the model is this sure is silence is left out (a made-up line is worse than none).
pub const NO_SPEECH: f32 = 0.85;

/// whisper.cpp with one model loaded.
#[derive(Default)]
pub struct Whisper {
    ctx: Option<WhisperContext>,
}

impl Whisper {
    /// Which language the loaded model writes down (TALK-07's label), or `None` with no model loaded.
    pub fn language(&self) -> Option<Language> {
        self.ctx.as_ref().map(|c| {
            if c.is_multilingual() {
                Language::Many
            } else {
                Language::EnglishOnly
            }
        })
    }
}

impl Engine for Whisper {
    fn load(&mut self, model: &Path) -> Result<(), String> {
        self.ctx = None;
        let ctx = WhisperContext::new_with_params(model, WhisperContextParameters::default())
            .map_err(|_| {
                "The model wouldn't load. It may be damaged, or too big for this phone's memory."
                    .to_string()
            })?;
        self.ctx = Some(ctx);
        Ok(())
    }

    fn transcribe(
        &mut self,
        samples: &[f32],
        o: &Options,
        stop: Arc<AtomicBool>,
    ) -> Result<Vec<Segment>, String> {
        let ctx = self
            .ctx
            .as_ref()
            .ok_or_else(|| "No model is loaded.".to_string())?;
        if samples.is_empty() {
            return Ok(Vec::new());
        }
        let mut state = ctx
            .create_state()
            .map_err(|_| "Transcription couldn't start.".to_string())?;
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 5 });
        p.set_n_threads(o.threads.max(1));
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        p.set_translate(false);
        p.set_language(Some(if ctx.is_multilingual() { "auto" } else { "en" }));
        p.set_detect_language(false);
        p.set_no_context(true);
        if !o.prompt.is_empty() {
            p.set_initial_prompt(&o.prompt);
        }
        p.set_single_segment(false);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        p.set_audio_ctx(o.audio_ctx.max(0));
        // whisper-rs 0.16's safe abort callback reads its closure as the wrong type (it aborted every piece), so a
        // stop takes effect when the piece in hand is done (25 seconds of sound at most); its lines are then dropped
        if stop.load(Ordering::SeqCst) {
            return Ok(Vec::new());
        }
        state
            .full(p, samples)
            .map_err(|e| format!("Transcription didn't finish ({e:?})."))?;
        // a line the model gave no end to runs to the end of whisper's 30 second window: it ends with the piece
        let piece_ms = samples.len() as u64 * 1000 / 16_000;
        let mut out = Vec::new();
        for i in 0..state.full_n_segments() {
            let Some(seg) = state.get_segment(i) else {
                continue;
            };
            if seg.no_speech_probability() > NO_SPEECH {
                continue;
            }
            let text = seg.to_str_lossy().map(|t| one_line(&t)).unwrap_or_default();
            let end_ms = ((seg.end_timestamp().max(0) as u64) * 10).min(piece_ms);
            // how sure: the mean probability of the line's word tokens (ids under end-of-text are words; the rest
            // are whisper's own markers and times)
            let eot = ctx.token_eot();
            let probabilities: Vec<f32> = (0..seg.n_tokens())
                .filter_map(|t| seg.get_token(t))
                .filter(|t| t.token_id() < eot)
                .map(|t| t.token_probability())
                .collect();
            out.push(Segment {
                start_ms: ((seg.start_timestamp().max(0) as u64) * 10).min(end_ms),
                end_ms,
                text,
                confidence: confidence(&probabilities),
            });
        }
        Ok(out)
    }
}
