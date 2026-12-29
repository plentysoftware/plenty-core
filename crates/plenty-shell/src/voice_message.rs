//! A voice message to send in a text (Plenty Core 0.35.1, C-T1; Talk's voice messages, T11's other half): the
//! microphone ([`crate::audio`]) straight into the phone's own encoder ([`crate::codec`]), cut off at the carrier's
//! picture-message limit so it always goes. AMR-WB in a 3GPP file (what every carrier's MMS takes, about 3 KB a
//! second), or AAC in an MP4 file (better sound, as large) when the app asks for it.
//!
//! The planning is plain Rust: [`Plan::for_limit`] gives the format and how long a message fits under a limit (the
//! file's own headers and a margin kept back); [`Plan::cut_at`] says when the samples read reach it. On Android,
//! [`VoiceRecorder`] records one: [`VoiceRecorder::start`] opens the microphone, writes as it hears, stops writing by
//! itself once the message is as long as fits (the app sees [`VoiceRecorder::full`] and says so), and
//! [`VoiceRecorder::finish`] closes the file and says how long it is.
//!
//! ```
//! use plenty_shell::voice_message::{Kind, Plan};
//! // a carrier taking 300 KB picture messages: AMR-WB, well over a minute
//! let p = Plan::for_limit(300 * 1024, Kind::Amr);
//! assert_eq!((p.rate, p.channels), (16_000, 1));
//! assert!(p.most_ms > 60_000 && p.most_ms < 110_000);
//! // a tiny limit still leaves a few seconds, and no limit at all is the longest a voice message may be
//! assert!(Plan::for_limit(10 * 1024, Kind::Amr).most_ms >= 1_000);
//! assert_eq!(Plan::for_limit(0, Kind::Aac).most_ms, plenty_shell::voice_message::LONGEST_MS);
//! ```

use crate::codec::{Container, MIME_AAC, MIME_AMR_WB};

/// The longest a voice message may be, whatever the limit (5 minutes).
pub const LONGEST_MS: u64 = 5 * 60 * 1000;
/// The shortest a plan ever gives, however small the limit (1 second).
pub const SHORTEST_MS: u64 = 1000;
/// Bytes kept back for the file's own headers and the encoder's last frames.
pub const HEADROOM: u64 = 4 * 1024;

/// Which encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// AMR-WB in a 3GPP file (`.3gp`, `audio/3gpp`): what every carrier takes.
    Amr,
    /// AAC-LC in an MP4 file (`.m4a`, `audio/mp4`).
    Aac,
}

/// How a voice message is made: the format, and how long it may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Which encoder.
    pub kind: Kind,
    /// The file.
    pub container: Container,
    /// The encoder's type ([`MIME_AMR_WB`] or [`MIME_AAC`]).
    pub mime: &'static str,
    /// What the file is, for the message's part (`audio/3gpp` or `audio/mp4`).
    pub file_type: &'static str,
    /// The file's ending, without the dot.
    pub ending: &'static str,
    /// Samples a second.
    pub rate: u32,
    /// Always 1: a voice.
    pub channels: u16,
    /// Bits a second.
    pub bitrate: u32,
    /// The longest it may be, in milliseconds.
    pub most_ms: u64,
}

impl Plan {
    /// The plan for a carrier's limit in bytes (0: none known, [`LONGEST_MS`]).
    pub fn for_limit(limit_bytes: u64, kind: Kind) -> Plan {
        let (container, mime, file_type, ending, bitrate) = match kind {
            // AMR-WB's highest mode, 23.85 kbit/s
            Kind::Amr => (
                Container::ThreeGpp,
                MIME_AMR_WB,
                "audio/3gpp",
                "3gp",
                23_850,
            ),
            Kind::Aac => (Container::Mp4, MIME_AAC, "audio/mp4", "m4a", 24_000),
        };
        let most_ms = if limit_bytes == 0 {
            LONGEST_MS
        } else {
            let room = limit_bytes.saturating_sub(HEADROOM);
            (room * 8 * 1000 / u64::from(bitrate)).clamp(SHORTEST_MS, LONGEST_MS)
        };
        Plan {
            kind,
            container,
            mime,
            file_type,
            ending,
            rate: 16_000,
            channels: 1,
            bitrate,
            most_ms,
        }
    }

    /// How many samples (each channel's together) fit: what's read past this isn't written.
    ///
    /// ```
    /// use plenty_shell::voice_message::{Kind, Plan};
    /// let mut p = Plan::for_limit(0, Kind::Amr);
    /// p.most_ms = 2_000;
    /// assert_eq!(p.cut_at(), 32_000);
    /// ```
    pub fn cut_at(&self) -> u64 {
        self.most_ms * u64::from(self.rate) / 1000 * u64::from(self.channels)
    }
}

/// How much of a piece read still fits, when `written` samples are in already: all of it, part, or none.
///
/// ```
/// use plenty_shell::voice_message::fits;
/// assert_eq!(fits(0, 320, 1000), 320);
/// assert_eq!(fits(900, 320, 1000), 100);
/// assert_eq!(fits(1000, 320, 1000), 0);
/// ```
pub fn fits(written: u64, piece: usize, cut_at: u64) -> usize {
    let left = cut_at.saturating_sub(written);
    usize::try_from(left).map_or(piece, |l| l.min(piece))
}

/// A finished voice message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// How long it is, in milliseconds.
    pub ms: u64,
    /// The file's size.
    pub bytes: u64,
    /// It reached the longest that fits, and stopped there.
    pub cut: bool,
}

#[cfg(target_os = "android")]
mod android {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use plenty_audio::SoundWriter;

    use super::{fits, Plan, Recorded};
    use crate::audio::{start_mic, stop_mic, MicSpec};
    use crate::codec::PlatformWriter;
    use crate::phone::Phone;

    /// A voice message being recorded (see the module).
    pub struct VoiceRecorder {
        plan: Plan,
        writer: Arc<Mutex<Option<PlatformWriter>>>,
        written: Arc<AtomicU64>,
        full: Arc<AtomicBool>,
        failed: Arc<AtomicBool>,
    }

    impl VoiceRecorder {
        /// Opens the microphone and starts the file at `path`. The app holds the microphone permission already and
        /// shows that it's recording. An error in Android's words when the microphone or the encoder won't start.
        pub fn start(phone: &Phone, path: &Path, plan: Plan) -> Result<VoiceRecorder, String> {
            let w = PlatformWriter::create(
                path,
                plan.container,
                plan.mime,
                plan.rate,
                plan.channels,
                plan.bitrate,
            )
            .map_err(|e| format!("the voice message couldn't be started ({e})"))?;
            let writer = Arc::new(Mutex::new(Some(w)));
            let written = Arc::new(AtomicU64::new(0));
            let full = Arc::new(AtomicBool::new(false));
            let failed = Arc::new(AtomicBool::new(false));
            let (sink_w, sink_n, sink_full, sink_failed) = (
                writer.clone(),
                written.clone(),
                full.clone(),
                failed.clone(),
            );
            let cut_at = plan.cut_at();
            let spec = MicSpec {
                rate: plan.rate,
                channels: plan.channels,
                device: 0,
                call: false,
                noise: true,
                agc: true,
            };
            start_mic(phone, spec, move |pcm| {
                let n = fits(sink_n.load(Ordering::SeqCst), pcm.len(), cut_at);
                if n == 0 {
                    sink_full.store(true, Ordering::SeqCst);
                    return;
                }
                if let Ok(mut g) = sink_w.lock() {
                    if let Some(w) = g.as_mut() {
                        if w.write(pcm.get(..n).unwrap_or(pcm)).is_err() {
                            sink_failed.store(true, Ordering::SeqCst);
                        }
                    }
                }
                let now = sink_n.fetch_add(n as u64, Ordering::SeqCst) + n as u64;
                if now >= cut_at {
                    sink_full.store(true, Ordering::SeqCst);
                }
            })?;
            Ok(VoiceRecorder {
                plan,
                writer,
                written,
                full,
                failed,
            })
        }

        /// How long it is so far, in milliseconds.
        pub fn ms(&self) -> u64 {
            self.written.load(Ordering::SeqCst) * 1000
                / u64::from(self.plan.rate.max(1))
                / u64::from(self.plan.channels.max(1))
        }

        /// It's as long as fits under the limit: nothing more is written (the app stops it and says so).
        pub fn full(&self) -> bool {
            self.full.load(Ordering::SeqCst)
        }

        /// Lets go of the microphone and closes the file: how long it is and its size, or why it couldn't be made.
        pub fn finish(self, phone: &Phone) -> Result<Recorded, String> {
            let stopped = stop_mic(phone);
            let w = self.writer.lock().ok().and_then(|mut g| g.take());
            let Some(w) = w else {
                return Err("the voice message couldn't be finished".into());
            };
            let bytes = w.bytes();
            Box::new(w)
                .finish()
                .map_err(|e| format!("the voice message couldn't be finished ({e})"))?;
            stopped?;
            if self.failed.load(Ordering::SeqCst) {
                return Err("the voice message couldn't be written".into());
            }
            Ok(Recorded {
                ms: self.ms(),
                bytes,
                cut: self.full(),
            })
        }
    }
}

#[cfg(target_os = "android")]
pub use android::VoiceRecorder;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_fit_the_limit() {
        for kind in [Kind::Amr, Kind::Aac] {
            for limit in [100 * 1024, 300 * 1024, 600 * 1024, 1024 * 1024] {
                let p = Plan::for_limit(limit, kind);
                let bytes = p.most_ms * u64::from(p.bitrate) / 8 / 1000 + HEADROOM;
                assert!(bytes <= limit, "{kind:?} at {limit}: {bytes} bytes");
                assert!(p.most_ms >= SHORTEST_MS && p.most_ms <= LONGEST_MS);
            }
        }
        let amr = Plan::for_limit(300 * 1024, Kind::Amr);
        assert_eq!(
            (amr.file_type, amr.ending, amr.mime),
            ("audio/3gpp", "3gp", MIME_AMR_WB)
        );
        let aac = Plan::for_limit(300 * 1024, Kind::Aac);
        assert_eq!((aac.file_type, aac.ending), ("audio/mp4", "m4a"));
    }

    #[test]
    fn writing_stops_at_the_cut() {
        let mut p = Plan::for_limit(0, Kind::Amr);
        p.most_ms = 100;
        let cut = p.cut_at();
        assert_eq!(cut, 1600);
        let (mut written, mut pieces) = (0u64, 0);
        while fits(written, 320, cut) > 0 {
            written += fits(written, 320, cut) as u64;
            pieces += 1;
        }
        assert_eq!((written, pieces), (1600, 5));
    }
}
