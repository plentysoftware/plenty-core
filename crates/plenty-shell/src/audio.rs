//! Recording and playing (docs/SHELL.md "Recording and playing"; Plenty Core's `recorder-core`, for Plenty Voice
//! Recorder; Music, Notes' voice notes and Talk can use it). Playing is Rust's, through Android's AAudio (the `ndk`
//! crate): [`Output`]. The microphone is read by the Java half (`PlentyRecorder`, with Android's `AudioRecord`) and
//! each 20 ms reaches Rust through [`start_mic`]'s sink: AAudio's input preset and session, which Android's noise and
//! volume effects and the Bluetooth headset need, only came in Android 9, and the family runs on Android 8. The
//! Java half also keeps what Android allows only in Java: the recording's foreground service and its notification with up to three buttons (each
//! reaching the app's notification hook), the events that pause a recording or playing ([`Event`]), Android's noise
//! and volume effects on a stream's session, the microphone list and the Bluetooth headset as the call device. The
//! phone's own AAC and AMR-WB encoders and MP4 writer, and its decoders for what `plenty-audio` can't read, are in
//! [`crate::codec`].
//!
//! ```
//! use plenty_shell::audio::{Event, Mic, MicKind};
//! assert_eq!(Event::parse("call"), Some(Event::Call));
//! let mics = Mic::parse_list(r#"[{"id":7,"kind":"bluetooth","name":"Buds","channels":1}]"#);
//! assert_eq!(mics[0].kind, MicKind::Bluetooth);
//! assert_eq!(mics[0].most(), (16_000, 1));
//! ```

use serde::{Deserialize, Serialize};
use serde_json::json;

/// What kind of microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MicKind {
    /// The phone's own.
    Builtin,
    /// A wired headset.
    Wired,
    /// A USB microphone or headset.
    Usb,
    /// A Bluetooth headset (works like a call: 16 kHz mono at most).
    Bluetooth,
}

impl MicKind {
    /// Its id in settings (`builtin`, `wired`, `usb`, `bluetooth`).
    pub fn id(self) -> &'static str {
        match self {
            MicKind::Builtin => "builtin",
            MicKind::Wired => "wired",
            MicKind::Usb => "usb",
            MicKind::Bluetooth => "bluetooth",
        }
    }
}

/// A microphone connected now.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Mic {
    /// Android's device id (for AAudio).
    pub id: i32,
    /// Its kind.
    pub kind: MicKind,
    /// Its name as the phone gives it.
    #[serde(default)]
    pub name: String,
    /// The most channels it has (0: not said).
    #[serde(default)]
    pub channels: i32,
}

impl Mic {
    /// The list `PlentyRecorder.mics` gives (anything odd is left out).
    pub fn parse_list(json: &str) -> Vec<Mic> {
        serde_json::from_str::<Vec<serde_json::Value>>(json)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect()
    }

    /// The most it records: a Bluetooth headset 16 kHz mono; one with a single channel, mono.
    pub fn most(&self) -> (u32, u16) {
        match self.kind {
            MicKind::Bluetooth => (16_000, 1),
            _ if self.channels == 1 => (48_000, 1),
            _ => (48_000, 2),
        }
    }

    /// The microphone to use for a choice in settings (`auto` or a kind): the first of that kind, or None for the
    /// phone to choose.
    pub fn pick<'a>(mics: &'a [Mic], want: &str) -> Option<&'a Mic> {
        mics.iter().find(|m| m.kind.id() == want)
    }
}

/// Something that pauses a recording or playing, from Android.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A phone call started (or the microphone was taken by one).
    Call,
    /// The call ended.
    CallOver,
    /// Another app took the microphone.
    MicTaken,
    /// The microphone is free again.
    MicFree,
    /// Another app took the sound (playing pauses).
    FocusLost,
    /// The sound is back.
    FocusBack,
    /// Headphones unplugged (playing pauses).
    Noisy,
    /// The app is being closed mid-recording: save what's there.
    Closing,
    /// Android wouldn't let the recording go to the foreground (it can't carry on with the screen off).
    NoForeground,
    /// The microphone stopped giving sound (it failed or was taken away for good).
    MicFailed,
}

impl Event {
    /// From the word the Java half sends.
    pub fn parse(word: &str) -> Option<Event> {
        Some(match word {
            "call" => Event::Call,
            "call-over" => Event::CallOver,
            "mic-taken" => Event::MicTaken,
            "mic-free" => Event::MicFree,
            "focus-lost" => Event::FocusLost,
            "focus-back" => Event::FocusBack,
            "noisy" => Event::Noisy,
            "closing" => Event::Closing,
            "no-foreground" => Event::NoForeground,
            "mic-failed" => Event::MicFailed,
            _ => return None,
        })
    }
}

/// The recording's notification (the app's words; the shell holds none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingNotice {
    /// The channel's id (kept from the old app: Voice Recorder's `recording`).
    pub channel: String,
    /// The channel's name in Android's settings.
    pub channel_name: String,
    /// Shown as quietly as Android allows (the person turned this kind off: Android still needs it).
    pub quiet: bool,
    /// Its title ("Recording").
    pub title: String,
    /// Its words ("Recording 4 · M4A").
    pub text: String,
    /// When the recording's clock started (ms since 1970), so the notification counts by itself; 0 for no clock
    /// (paused).
    pub since_ms: i64,
    /// Up to three buttons, each (its id for the app's notification hook, its words).
    pub buttons: Vec<(String, String)>,
    /// The place in the app a tap opens (`plenty_open`), or "".
    pub open: String,
}

impl RecordingNotice {
    /// As the Java half reads it.
    pub fn to_json(&self) -> String {
        json!({
            "channel": self.channel,
            "channelName": self.channel_name,
            "quiet": self.quiet,
            "title": self.title,
            "text": self.text,
            "since": self.since_ms,
            "buttons": self.buttons.iter().take(3).map(|(id, words)| json!({"id": id, "words": words})).collect::<Vec<_>>(),
            "open": self.open,
        })
        .to_string()
    }
}

/// The notification number the recording's buttons come back with (to the app's notification hook).
pub const RECORDING_NOTE: i32 = 0x504c52;

/// Which of Android's effects the phone has (from `PlentyRecorder.effects`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Effects {
    /// Reduce background noise.
    pub noise: bool,
    /// Keep the volume steady.
    pub agc: bool,
}

impl Effects {
    /// From the Java half's bits.
    pub fn from_bits(b: i32) -> Effects {
        Effects {
            noise: b & 1 != 0,
            agc: b & 2 != 0,
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use jni::objects::{JClass, JShortArray, JString, JValue};
    use jni::sys::jint;
    use jni::JNIEnv;
    use ndk::audio::{AudioDirection, AudioFormat, AudioStream, AudioStreamBuilder};

    use super::{Effects, Event, Mic, RecordingNotice};
    use crate::phone::{class, Phone};

    const REC: &str = "org.plentysoftware.shell.PlentyRecorder";

    type Handler = Box<dyn Fn(Event) + Send + Sync>;

    fn handler() -> &'static Mutex<Option<Handler>> {
        static H: OnceLock<Mutex<Option<Handler>>> = OnceLock::new();
        H.get_or_init(|| Mutex::new(None))
    }

    /// Where [`Event`]s go (the app's recording or player): set before recording or playing starts.
    pub fn on_event(f: impl Fn(Event) + Send + Sync + 'static) {
        if let Ok(mut h) = handler().lock() {
            *h = Some(Box::new(f));
        }
    }

    fn call_void(
        phone: &Phone,
        what: &str,
        method: &str,
        sig: &str,
        args: &[JValue<'_, '_>],
    ) -> Result<(), String> {
        phone.with(what, |env, c| {
            let cls = class(env, c, REC)?;
            env.call_static_method(&cls, method, sig, args)?;
            Ok(())
        })
    }

    /// Starts the recording's foreground service with its notification, or changes the notification.
    pub fn show(phone: &Phone, notice: &RecordingNotice) -> Result<(), String> {
        let json = notice.to_json();
        phone.with("the recording notification couldn't be shown", |env, c| {
            let cls = class(env, c, REC)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "show",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// The recording is over: its service and notification go.
    pub fn stop(phone: &Phone) -> Result<(), String> {
        phone.with("the recording service couldn't be stopped", |env, c| {
            let cls = class(env, c, REC)?;
            env.call_static_method(
                &cls,
                "stop",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// The microphones connected now.
    pub fn mics(phone: &Phone) -> Vec<Mic> {
        let json = phone
            .with("the microphones couldn't be listed", |env, c| {
                let cls = class(env, c, REC)?;
                let o = env
                    .call_static_method(
                        &cls,
                        "mics",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                let s: String = env.get_string(&JString::from(o))?.into();
                Ok(s)
            })
            .unwrap_or_default();
        Mic::parse_list(&json)
    }

    /// Which of Android's effects this phone has.
    pub fn effects(phone: &Phone) -> Effects {
        let b = phone
            .with("the effects couldn't be checked", |env, c| {
                let cls = class(env, c, REC)?;
                env.call_static_method(&cls, "effects", "()I", &[])?.i()
            })
            .unwrap_or(0);
        Effects::from_bits(b)
    }

    /// Turns Android's effects on for a stream's session.
    pub fn attach_effects(
        phone: &Phone,
        session: i32,
        noise: bool,
        agc: bool,
    ) -> Result<(), String> {
        call_void(
            phone,
            "the effects couldn't be turned on",
            "attachEffects",
            "(IZZ)V",
            &[
                JValue::Int(session),
                JValue::Bool(noise.into()),
                JValue::Bool(agc.into()),
            ],
        )
    }

    /// Lets go of the effects.
    pub fn release_effects(phone: &Phone) -> Result<(), String> {
        call_void(
            phone,
            "the effects couldn't be let go",
            "releaseEffects",
            "()V",
            &[],
        )
    }

    /// Makes a Bluetooth headset the call device (on) or lets it go (off). True when it worked.
    pub fn bluetooth(phone: &Phone, device: i32, on: bool) -> bool {
        phone
            .with("the headset couldn't be used", |env, c| {
                let cls = class(env, c, REC)?;
                env.call_static_method(
                    &cls,
                    "bluetooth",
                    "(Landroid/content/Context;IZ)Z",
                    &[
                        JValue::Object(c),
                        JValue::Int(device),
                        JValue::Bool(on.into()),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Starts (or stops) listening for a call or the microphone being taken.
    pub fn watch_recording(phone: &Phone, on: bool) -> Result<(), String> {
        phone.with("the recording's events couldn't be watched", |env, c| {
            let cls = class(env, c, REC)?;
            env.call_static_method(
                &cls,
                "watchRecording",
                "(Landroid/content/Context;Z)V",
                &[JValue::Object(c), JValue::Bool(on.into())],
            )?;
            Ok(())
        })
    }

    /// Whether a phone call is on now.
    pub fn in_call(phone: &Phone) -> bool {
        phone
            .with("the call couldn't be checked", |env, c| {
                let cls = class(env, c, REC)?;
                env.call_static_method(
                    &cls,
                    "inCallNow",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Playing starts (asks for audio focus, listens for headphones unplugged) or stops. True when focus was given.
    pub fn playing(phone: &Phone, on: bool) -> bool {
        phone
            .with("audio focus couldn't be changed", |env, c| {
                let cls = class(env, c, REC)?;
                env.call_static_method(
                    &cls,
                    "playing",
                    "(Landroid/content/Context;Z)Z",
                    &[JValue::Object(c), JValue::Bool(on.into())],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Called by `PlentyRecorder` with each event's word: hands it to the app's handler.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyRecorder.event"): only reads the word JNI
    // hands it.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyRecorder_event<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        kind: JString<'a>,
    ) {
        if kind.is_null() {
            return;
        }
        let Ok(word) = env.get_string(&kind).map(String::from) else {
            return;
        };
        let Some(e) = Event::parse(&word) else { return };
        if let Ok(h) = handler().lock() {
            if let Some(f) = h.as_ref() {
                f(e);
            }
        }
    }

    fn err(what: &str, e: impl std::fmt::Display) -> String {
        format!("{what} ({e})")
    }

    type Sink = Box<dyn FnMut(&[i16]) + Send>;

    fn sink() -> &'static Mutex<Option<Sink>> {
        static S: OnceLock<Mutex<Option<Sink>>> = OnceLock::new();
        S.get_or_init(|| Mutex::new(None))
    }

    /// How the microphone is opened.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct MicSpec {
        /// Samples a second.
        pub rate: u32,
        /// 1 or 2.
        pub channels: u16,
        /// Android's device id ([`mics`]), or 0 for the phone's choice.
        pub device: i32,
        /// A Bluetooth headset: the call source.
        pub call: bool,
        /// Android's noise reduction.
        pub noise: bool,
        /// Android's steady volume.
        pub agc: bool,
    }

    /// Opens the microphone; each piece of sound (16-bit, channels interleaved, about 20 ms) goes to `each` on the
    /// microphone's own thread (keep it quick: hand it on). An error in Android's words when it won't open (busy,
    /// that rate or those channels refused).
    pub fn start_mic(
        phone: &Phone,
        spec: MicSpec,
        each: impl FnMut(&[i16]) + Send + 'static,
    ) -> Result<(), String> {
        if let Ok(mut s) = sink().lock() {
            *s = Some(Box::new(each));
        }
        let why = phone.with("the microphone couldn't be opened", |env, c| {
            let cls = class(env, c, REC)?;
            let o = env
                .call_static_method(
                    &cls,
                    "startMic",
                    "(IIIZZZLandroid/content/Context;)Ljava/lang/String;",
                    &[
                        JValue::Int(spec.rate as i32),
                        JValue::Int(i32::from(spec.channels)),
                        JValue::Int(spec.device),
                        JValue::Bool(spec.call.into()),
                        JValue::Bool(spec.noise.into()),
                        JValue::Bool(spec.agc.into()),
                        JValue::Object(c),
                    ],
                )?
                .l()?;
            let s: String = env.get_string(&JString::from(o))?.into();
            Ok(s)
        })?;
        if why.is_empty() {
            Ok(())
        } else {
            if let Ok(mut s) = sink().lock() {
                *s = None;
            }
            Err(format!("the microphone couldn't be opened ({why})"))
        }
    }

    /// Pauses (on) or carries on reading the microphone.
    pub fn pause_mic(phone: &Phone, on: bool) -> Result<(), String> {
        call_void(
            phone,
            "the microphone couldn't be paused",
            "pauseMic",
            "(Z)V",
            &[JValue::Bool(on.into())],
        )
    }

    /// Lets go of the microphone; every piece read has reached the sink when this returns.
    pub fn stop_mic(phone: &Phone) -> Result<(), String> {
        let r = call_void(
            phone,
            "the microphone couldn't be let go",
            "stopMic",
            "()V",
            &[],
        );
        if let Ok(mut s) = sink().lock() {
            *s = None;
        }
        r
    }

    /// Called by `PlentyRecorder`'s microphone thread with each piece: hands it to the sink.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyRecorder.pcm"): copies at most the array's
    // own length out of the array JNI hands it.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyRecorder_pcm<'a>(
        env: JNIEnv<'a>,
        _class: JClass<'a>,
        samples: JShortArray<'a>,
        count: jint,
    ) {
        if samples.is_null() || count <= 0 {
            return;
        }
        let len = env.get_array_length(&samples).unwrap_or(0).min(count);
        let mut buf = vec![0i16; len.max(0) as usize];
        if env.get_short_array_region(&samples, 0, &mut buf).is_err() {
            return;
        }
        if let Ok(mut s) = sink().lock() {
            if let Some(f) = s.as_mut() {
                f(&buf);
            }
        }
    }

    /// The speaker, played through AAudio (16-bit).
    pub struct Output {
        stream: AudioStream,
        channels: usize,
    }

    impl Output {
        /// Opens the speaker for sound at `rate` with `channels`.
        pub fn open(rate: u32, channels: u16) -> Result<Output, String> {
            let stream = AudioStreamBuilder::new()
                .map_err(|e| err("the sound couldn't be played", e))?
                .direction(AudioDirection::Output)
                .format(AudioFormat::PCM_I16)
                .sample_rate(rate as i32)
                .channel_count(i32::from(channels))
                .open_stream()
                .map_err(|e| err("the sound couldn't be played", e))?;
            Ok(Output {
                stream,
                channels: usize::from(channels),
            })
        }

        /// The rate the speaker really plays at (Android may pick its own when asked for one it hasn't).
        pub fn rate(&self) -> u32 {
            self.stream.sample_rate().max(0) as u32
        }

        /// Starts playing.
        pub fn start(&self) -> Result<(), String> {
            self.stream
                .request_start()
                .map_err(|e| err("the sound couldn't start", e))
        }

        /// Pauses.
        pub fn pause(&self) -> Result<(), String> {
            self.stream
                .request_pause()
                .map_err(|e| err("the sound couldn't pause", e))
        }

        /// Drops what's waiting to play (after a pause, for a seek).
        pub fn flush(&self) -> Result<(), String> {
            self.stream
                .request_flush()
                .map_err(|e| err("the sound couldn't be cleared", e))
        }

        /// Frames played so far (for the position under the waveform).
        pub fn played(&self) -> i64 {
            self.stream.frames_read()
        }

        /// Plays `pcm` (whole frames), waiting at most `wait` for room. Returns the samples taken.
        pub fn write(&self, pcm: &[i16], wait: Duration) -> Result<usize, String> {
            let frames = pcm.len() / self.channels;
            // SAFETY (reviewed, docs/SHELL.md "AAudio"): `pcm` holds `frames` whole frames of 16-bit samples, the
            // stream's own format, only read, and outlives the call.
            #[allow(unsafe_code)]
            let n = unsafe {
                self.stream.write(
                    pcm.as_ptr().cast(),
                    frames as i32,
                    wait.as_nanos().min(i64::MAX as u128) as i64,
                )
            }
            // `ndk` 0.9 turns AAudio's frame count (a positive result) into an error carrying that count: a write that
            // took frames is a success; the Err of a real fault is a negative code
            .or_else(|e| match i32::from(e) {
                taken if taken > 0 => Ok(taken as u32),
                _ => Err(err("the sound couldn't be played", e)),
            })?;
            Ok(n as usize * self.channels)
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{
    attach_effects, bluetooth, effects, in_call, mics, on_event, pause_mic, playing,
    release_effects, show, start_mic, stop, stop_mic, watch_recording, MicSpec, Output,
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn microphones_from_java() {
        let m = Mic::parse_list(
            r#"[{"id":1,"kind":"builtin","name":"","channels":2},{"id":9,"kind":"usb","name":"Blue Yeti","channels":1},{"id":3,"kind":"hdmi"},"x"]"#,
        );
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].most(), (48_000, 2));
        assert_eq!(m[1].most(), (48_000, 1));
        assert_eq!(Mic::pick(&m, "usb").unwrap().id, 9);
        assert!(Mic::pick(&m, "auto").is_none());
        assert!(Mic::parse_list("nope").is_empty());
    }

    #[test]
    fn events_and_the_notice() {
        for w in [
            "call",
            "call-over",
            "mic-taken",
            "mic-free",
            "focus-lost",
            "focus-back",
            "noisy",
            "closing",
            "no-foreground",
            "mic-failed",
        ] {
            assert!(Event::parse(w).is_some(), "{w}");
        }
        assert_eq!(Event::parse("other"), None);
        let n = RecordingNotice {
            channel: "recording".into(),
            channel_name: "While recording".into(),
            quiet: false,
            title: "Recording".into(),
            text: "Recording 4 · M4A".into(),
            since_ms: 5,
            buttons: vec![
                ("pause".into(), "Pause".into()),
                ("mark".into(), "Mark".into()),
                ("save".into(), "Save".into()),
                ("x".into(), "X".into()),
            ],
            open: "recording".into(),
        };
        let v: serde_json::Value = serde_json::from_str(&n.to_json()).unwrap();
        assert_eq!(v["buttons"].as_array().unwrap().len(), 3, "three at most");
        assert_eq!(v["buttons"][1]["words"], "Mark");
        assert_eq!(v["channelName"], "While recording");
        assert_eq!(v["since"], 5);
        assert_eq!(
            Effects::from_bits(3),
            Effects {
                noise: true,
                agc: true
            }
        );
        assert_eq!(
            Effects::from_bits(2),
            Effects {
                noise: false,
                agc: true
            }
        );
    }
}
