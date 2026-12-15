//! The sample's "Voice Recorder pieces" screen (Settings › Sample checks): Plenty Voice Recorder's Plenty Core pieces.
//! Record five seconds in each format (WAV, FLAC and MP3 written in Rust; M4A and 3GP by the phone's own encoder)
//! with the recording's notification and its three buttons; play the last one at 0.75× to 2× with skip silence
//! (our own time-stretch, AAudio out); see its waveform bars; download FUTO's English-39 (pinned by SHA-256) and write
//! down the last recording with whisper.cpp. Part 2's screen pieces: the waveform (live while recording, then
//! seekable with the marks made, then trim handles), the player card, the Record action tab showing the time while
//! recording (hold it for a quick five seconds), and round buttons with words.

use std::sync::Mutex;

use plenty_ui::waveform;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::SampleWindow;

/// The last recording's bars, length and marks (ms), for the waveform.
pub static LAST_WAVE: Mutex<(Vec<u8>, u64, Vec<i64>)> = Mutex::new((Vec::new(), 0, Vec::new()));

fn floats(v: Vec<f32>) -> ModelRc<f32> {
    ModelRc::new(VecModel::from(v))
}

/// Shows the last recording's waveform at `at_ms`.
pub fn show_wave(w: &SampleWindow, at_ms: u64) {
    let Ok(last) = LAST_WAVE.lock() else { return };
    let (bars, of, marks) = &*last;
    w.set_vr_live(false);
    w.set_vr_bars(floats(waveform::fit(bars, 80)));
    w.set_vr_marks(floats(waveform::markers(marks, *of)));
    w.set_vr_at(waveform::fraction(at_ms, *of));
    w.set_vr_time(waveform::of(at_ms, *of).into());
    w.set_vr_wave_spoken(waveform::spoken(at_ms, *of).into());
}

fn last_len() -> u64 {
    LAST_WAVE.lock().map(|l| l.1).unwrap_or(0)
}

/// The formats tried, in the buttons' order.
pub const FORMATS: [&str; 5] = ["wav", "flac", "mp3", "m4a", "3gp"];

/// Opens the Voice Recorder pieces screen.
pub fn open(w: &SampleWindow) {
    w.set_vr_status("".into());
    w.set_vr_speed("1×".into());
    let weak = w.as_weak();
    w.on_vr_record(move |i| {
        if let Some(w) = weak.upgrade() {
            let fmt = FORMATS.get(i.max(0) as usize).copied().unwrap_or("wav");
            phone::record(&w, fmt);
        }
    });
    let weak = w.as_weak();
    w.on_vr_play(move || {
        if let Some(w) = weak.upgrade() {
            phone::play(&w);
        }
    });
    let weak = w.as_weak();
    w.on_vr_next_speed(move || {
        if let Some(w) = weak.upgrade() {
            let speeds = [1.0f32, 1.25, 1.5, 1.75, 2.0, 0.75];
            let now = w.get_vr_speed_value();
            let i = speeds.iter().position(|s| (s - now).abs() < 0.01).unwrap_or(0);
            let next = speeds.get((i + 1) % speeds.len()).copied().unwrap_or(1.0);
            w.set_vr_speed_value(next);
            let t = format!("{next:.2}");
            w.set_vr_speed(format!("{}×", t.trim_end_matches('0').trim_end_matches('.')).into());
        }
    });
    let weak = w.as_weak();
    w.on_vr_download(move || {
        if let Some(w) = weak.upgrade() {
            phone::download(&w);
        }
    });
    let weak = w.as_weak();
    w.on_vr_transcribe(move || {
        if let Some(w) = weak.upgrade() {
            phone::transcribe(&w);
        }
    });
    let weak = w.as_weak();
    w.on_vr_seek(move |f| {
        if let Some(w) = weak.upgrade() {
            show_wave(&w, waveform::ms_at(f, last_len()));
        }
    });
    let weak = w.as_weak();
    w.on_vr_nudge(move |by| {
        if let Some(w) = weak.upgrade() {
            let of = last_len();
            let at = waveform::ms_at(w.get_vr_at(), of);
            let step = if by.abs() > 1 { waveform::SKIP_MS } else { waveform::NUDGE_MS };
            show_wave(&w, waveform::moved(at, of, i64::from(by.signum()), step));
        }
    });
    let weak = w.as_weak();
    w.on_vr_mark(move || {
        if let Some(w) = weak.upgrade() {
            let of = last_len();
            let at = waveform::ms_at(w.get_vr_at(), of);
            if let Ok(mut l) = LAST_WAVE.lock() {
                l.2.push(at as i64);
            }
            show_wave(&w, at);
        }
    });
    let weak = w.as_weak();
    w.on_vr_quick(move || {
        if let Some(w) = weak.upgrade() {
            phone::record(&w, "m4a");
        }
    });
    show_wave(w, 0);
    w.set_screen(27);
}

#[cfg(target_os = "android")]
mod phone {
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use plenty_audio::decode::Decoder;
    use plenty_audio::peaks::Peaks;
    use plenty_audio::resample::Resampler;
    use plenty_audio::silence::SkipSilence;
    use plenty_audio::stretch::Stretch;
    use plenty_audio::{flac::FlacWriter, mp3::Mp3Writer, wav::WavWriter, SoundWriter};
    use plenty_shell::audio::{self, MicSpec, RecordingNotice};
    use plenty_shell::codec::{self, Container, PlatformWriter, MIME_AAC, MIME_AMR_WB};
    use slint::ComponentHandle;

    use crate::SampleWindow;

    static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);
    const ENGLISH_39: plenty_transcribe::model::Pinned<'static> = plenty_transcribe::model::Pinned {
        url: "https://keyboard.futo.org/voice-input-english-39.bin",
        bytes: 43_550_795,
        sha256: "4b5480aa1b14a7efc5b578ef176510970a898049671c3cd237285b3e3f6bfbfc",
    };

    fn say(w: &slint::Weak<SampleWindow>, text: String) {
        let _ = w.upgrade_in_event_loop(move |w| w.set_vr_status(text.into()));
    }

    fn writer(fmt: &str, path: &std::path::Path, rate: u32) -> Result<Box<dyn SoundWriter>, String> {
        let file = || std::fs::File::create(path).map_err(|e| e.to_string());
        Ok(match fmt {
            "wav" => Box::new(WavWriter::new(file()?, rate, 1).map_err(|e| e.to_string())?),
            "flac" => Box::new(FlacWriter::new(file()?, rate, 1).map_err(|e| e.to_string())?),
            "mp3" => Box::new(Mp3Writer::new(file()?, rate, 1, 128_000).map_err(|e| e.to_string())?),
            "m4a" => Box::new(PlatformWriter::create(path, Container::Mp4, MIME_AAC, rate, 1, 128_000).map_err(|e| e.to_string())?),
            _ => Box::new(PlatformWriter::create(path, Container::ThreeGpp, MIME_AMR_WB, 16_000, 1, 23_850).map_err(|e| e.to_string())?),
        })
    }

    pub fn record(w: &SampleWindow, fmt: &str) {
        let Some(phone) = crate::system::phone() else {
            w.set_vr_status("No phone".into());
            return;
        };
        let weak = w.as_weak();
        let fmt = fmt.to_string();
        w.set_vr_status(format!("Recording five seconds as {}…", fmt.to_uppercase()).into());
        std::thread::spawn(move || {
            let rate = if fmt == "3gp" { 16_000 } else { 44_100 };
            let Some(dir) = phone.cache() else { return say(&weak, "No cache folder".into()) };
            let path = dir.join(format!("sample.{fmt}"));
            let mut out = match writer(&fmt, &path, rate) {
                Ok(o) => o,
                Err(e) => return say(&weak, e),
            };
            let notice = RecordingNotice {
                channel: "sample-recording".into(),
                channel_name: "Sample recording".into(),
                quiet: false,
                title: "Recording".into(),
                text: format!("Five seconds as {}", fmt.to_uppercase()),
                since_ms: 0,
                buttons: vec![("sample-pause".into(), "Pause".into()), ("sample-mark".into(), "Mark".into()), ("sample-save".into(), "Save".into())],
                open: String::new(),
            };
            if let Err(e) = audio::show(phone, &notice) {
                return say(&weak, e);
            }
            let (tx, rx) = mpsc::channel::<Vec<i16>>();
            let spec = MicSpec { rate, channels: 1, device: 0, call: false, noise: false, agc: false };
            if let Err(e) = audio::start_mic(phone, spec, move |p| {
                let _ = tx.send(p.to_vec());
            }) {
                let _ = audio::stop(phone);
                return say(&weak, e);
            }
            let mut peaks = Peaks::new(rate, 1);
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(5) {
                if let Ok(p) = rx.recv_timeout(Duration::from_millis(200)) {
                    peaks.push(&p);
                    if out.write(&p).is_err() {
                        break;
                    }
                }
                let live = plenty_ui::waveform::latest(peaks.bars(), 60);
                let time = plenty_ui::waveform::clock(started.elapsed().as_millis() as u64);
                let _ = weak.upgrade_in_event_loop(move |w| {
                    w.set_vr_live(true);
                    w.set_vr_bars(slint::ModelRc::new(slint::VecModel::from(live)));
                    w.set_vr_time(time.into());
                });
            }
            let _ = audio::stop_mic(phone);
            while let Ok(p) = rx.try_recv() {
                peaks.push(&p);
                let _ = out.write(&p);
            }
            let _ = audio::stop(phone);
            if let Err(e) = out.finish() {
                return say(&weak, e.to_string());
            }
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let ms = if fmt == "3gp" {
                let mut frames = 0u64;
                let r = codec::decode(&path, |p, _, ch| {
                    frames += (p.len() / usize::from(ch.max(1))) as u64;
                    true
                });
                r.map(|_| frames * 1000 / 16_000).unwrap_or(0)
            } else {
                plenty_audio::decode::info(&path).map(|i| i.ms).unwrap_or(0)
            };
            let bars = peaks.finish();
            let loudest = bars.iter().copied().max().unwrap_or(0);
            if let Ok(mut l) = LAST.lock() {
                *l = Some(path);
            }
            if let Ok(mut l) = super::LAST_WAVE.lock() {
                *l = (bars.clone(), ms, Vec::new());
            }
            let _ = weak.upgrade_in_event_loop(|w| super::show_wave(&w, 0));
            say(&weak, format!("{}: {size} bytes, {:.1} s. {} waveform bars, the loudest {loudest} of 255.", fmt.to_uppercase(), ms as f64 / 1000.0, bars.len()));
        });
    }

    /// The last recording's sound, rate and channels (whole: it's five seconds).
    fn last_sound() -> Result<(Vec<i16>, u32, u16), String> {
        let path = LAST.lock().ok().and_then(|l| l.clone()).ok_or_else(|| "Record something first".to_string())?;
        if path.extension().is_some_and(|e| e == "3gp") {
            let mut all = Vec::new();
            let mut spec = (16_000, 1);
            codec::decode(&path, |p, r, c| {
                all.extend_from_slice(p);
                spec = (r, c);
                true
            })
            .map_err(|e| e.to_string())?;
            return Ok((all, spec.0, spec.1));
        }
        let mut d = Decoder::open(&path).map_err(|e| e.to_string())?;
        let mut all = Vec::new();
        while let Some(p) = d.next_piece().map_err(|e| e.to_string())? {
            all.extend(p);
        }
        Ok((all, d.rate(), d.channels().max(1) as u16))
    }

    pub fn play(w: &SampleWindow) {
        let Some(phone) = crate::system::phone() else { return };
        let weak = w.as_weak();
        let speed = w.get_vr_speed_value();
        let skip = w.get_vr_skip_silence();
        std::thread::spawn(move || {
            let (sound, rate, ch) = match last_sound() {
                Ok(s) => s,
                Err(e) => return say(&weak, e),
            };
            let mut pieces = Vec::new();
            if skip {
                let mut s = SkipSilence::new(rate, usize::from(ch), 0);
                pieces.extend(s.push(&sound).into_iter().flat_map(|p| p.samples));
                pieces.extend(s.flush().into_iter().flat_map(|p| p.samples));
            } else {
                pieces = sound;
            }
            let mut st = Stretch::new(rate, usize::from(ch), speed);
            let mut out = st.push(&pieces);
            out.extend(st.flush());
            let _ = audio::playing(phone, true);
            let speaker = match audio::Output::open(rate, ch) {
                Ok(o) => o,
                Err(e) => return say(&weak, e),
            };
            let _ = speaker.start();
            let _ = weak.upgrade_in_event_loop(|w| w.set_vr_playing(true));
            let mut at = 0;
            while at < out.len() {
                match speaker.write(out.get(at..).unwrap_or(&[]), Duration::from_millis(500)) {
                    Ok(n) => at += n,
                    Err(e) => return say(&weak, e),
                }
            }
            std::thread::sleep(Duration::from_millis(300));
            let _ = speaker.pause();
            let _ = audio::playing(phone, false);
            let _ = weak.upgrade_in_event_loop(|w| w.set_vr_playing(false));
            say(&weak, format!("Played {:.1} s of sound in {:.1} s", pieces.len() as f64 / f64::from(rate) / f64::from(ch), out.len() as f64 / f64::from(rate) / f64::from(ch)));
        });
        w.set_vr_status("Playing…".into());
    }

    fn model_path() -> Option<PathBuf> {
        crate::system::phone().and_then(|p| p.files()).map(|f| f.join("models").join("english-39.bin"))
    }

    pub fn download(w: &SampleWindow) {
        let weak = w.as_weak();
        std::thread::spawn(move || {
            let Some(dest) = model_path() else { return };
            if dest.exists() {
                return say(&weak, "English-39 is already on this phone".into());
            }
            let _ = std::fs::create_dir_all(dest.parent().unwrap_or(&dest));
            let part = dest.with_extension("bin.part");
            let http = plenty_sync::http::UreqHttp::new();
            let stop = AtomicBool::new(false);
            let w2 = weak.clone();
            let mut last = 0u64;
            let r = plenty_transcribe::model::download(&http, &ENGLISH_39, &part, &dest, &stop, &mut |n| {
                if n - last > 2_000_000 {
                    last = n;
                    say(&w2, format!("Downloading… {}%", n * 100 / ENGLISH_39.bytes));
                }
            }, &std::thread::sleep);
            say(&weak, match r {
                Ok(()) => "English-39 downloaded and checked".into(),
                Err(e) => e.to_string(),
            });
        });
        w.set_vr_status("Downloading English-39 (44 MB) from FUTO…".into());
    }

    pub fn transcribe(w: &SampleWindow) {
        let weak = w.as_weak();
        std::thread::spawn(move || {
            use plenty_transcribe::runner::{quick_ctx, Engine, Options};
            let Some(model) = model_path().filter(|p| p.exists()) else {
                return say(&weak, "Download English-39 first".into());
            };
            let (sound, rate, ch) = match last_sound() {
                Ok(s) => s,
                Err(e) => return say(&weak, e),
            };
            let mut rs = Resampler::new(rate, usize::from(ch), 16_000);
            let samples = rs.push(&sound);
            let mut whisper = plenty_transcribe::whisper::Whisper::default();
            if let Err(e) = whisper.load(&model) {
                return say(&weak, e);
            }
            let started = Instant::now();
            let o = Options { threads: 3, audio_ctx: quick_ctx(samples.len()), prompt: String::new() };
            let text = match whisper.transcribe(&samples, &o, std::sync::Arc::new(AtomicBool::new(false))) {
                Ok(lines) => lines.into_iter().map(|l| l.text).collect::<Vec<_>>().join(" "),
                Err(e) => e,
            };
            say(&weak, format!("{:.1} s: {text}", started.elapsed().as_secs_f32()));
        });
        w.set_vr_status("Writing it down…".into());
    }
}

#[cfg(not(target_os = "android"))]
mod phone {
    use crate::SampleWindow;

    pub fn record(w: &SampleWindow, _fmt: &str) {
        w.set_vr_status("Only on a phone".into());
    }
    pub fn play(w: &SampleWindow) {
        w.set_vr_status("Only on a phone".into());
    }
    pub fn download(w: &SampleWindow) {
        w.set_vr_status("Only on a phone".into());
    }
    pub fn transcribe(w: &SampleWindow) {
        w.set_vr_status("Only on a phone".into());
    }
}
