//! whisper.cpp on a real clip with a real model (run by Check's native job, which downloads FUTO's English-39 and
//! whisper.cpp's JFK sample, as Plenty Voice Recorder 0.20.3's Native check did): the words come out, with the full
//! window and FUTO's quick one. Skipped when `PLENTY_WHISPER_MODEL` and `PLENTY_WHISPER_CLIP` aren't set.
#![cfg(feature = "whisper")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use plenty_audio::decode::Decoder;
use plenty_audio::resample::Resampler;
use plenty_transcribe::runner::{quick_ctx, Engine, Options};
use plenty_transcribe::whisper::Whisper;

fn words(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn futos_model_writes_down_the_clip() {
    let (Ok(model), Ok(clip)) = (
        std::env::var("PLENTY_WHISPER_MODEL"),
        std::env::var("PLENTY_WHISPER_CLIP"),
    ) else {
        eprintln!("skipped: no model or clip given");
        return;
    };
    let mut d = Decoder::open(std::path::Path::new(&clip)).unwrap();
    let mut rs = Resampler::new(d.rate(), d.channels().max(1), 16_000);
    let mut samples = Vec::new();
    while let Some(p) = d.next_piece().unwrap() {
        samples.extend(rs.push(&p));
    }
    let mut w = Whisper::default();
    assert_eq!(w.language(), None);
    w.load(std::path::Path::new(&model)).unwrap();
    assert_eq!(
        w.language(),
        Some(plenty_transcribe::runner::Language::EnglishOnly),
        "FUTO's English-39 is English only"
    );
    for ctx in [0, quick_ctx(samples.len())] {
        let o = Options {
            threads: 4,
            audio_ctx: ctx,
            prompt: String::new(),
        };
        let started = std::time::Instant::now();
        let lines = w
            .transcribe(&samples, &o, Arc::new(AtomicBool::new(false)))
            .unwrap();
        let text: String = lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        println!(
            "audio_ctx {ctx}: {:.1} s: {text}",
            started.elapsed().as_secs_f32()
        );
        assert!(
            words(&text).contains("ask not what your country can do for you"),
            "{text}"
        );
        assert!(lines.windows(2).all(|p| p[0].start_ms <= p[1].start_ms));
        // how sure the model was (TALK-07): given for every line, and a clear clip is read surely
        assert!(lines.iter().all(|l| l.confidence.is_some()), "{lines:?}");
        let sure: Vec<u16> = lines.iter().filter_map(|l| l.confidence).collect();
        let mean = sure.iter().map(|c| u32::from(*c)).sum::<u32>() / sure.len().max(1) as u32;
        assert!(
            mean >= u32::from(plenty_transcribe::runner::SHOW_FLOOR),
            "{lines:?}"
        );
    }
    assert!(w.load(std::path::Path::new("/no/such/model.bin")).is_err());
}
