//! Reading aloud (docs/SHELL.md "Speech"): Android's text-to-speech, through the shell's foreground service
//! `PlentySpeak`, which shows a quiet "Stop reading" notification while it reads, so the reading carries on with the
//! app's screen closed (Clock's morning read-out). The voice is the phone's own: its name is this phone's and isn't
//! synced. When the reading ends or is stopped, the app's `alarm` hook gets [`crate::alarm::Event::SpeechDone`].

use serde::Deserialize;

/// One of the phone's voices.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Voice {
    /// Its name on this phone (what [`Reading::voice`] takes).
    pub name: String,
    /// Its language, as a tag ("en-AU").
    #[serde(default)]
    pub locale: String,
    /// It needs the internet to speak.
    #[serde(default)]
    pub network: bool,
    /// It's on the phone (else it would be downloaded first).
    #[serde(default)]
    pub installed: bool,
    /// Android's quality score (higher is better: 100 low, 300 normal, 400 high, 500 very high).
    #[serde(default)]
    pub quality: i32,
}

/// The voices from what the shell's Java hands over (a JSON list); anything unreadable is left out, never a crash.
pub fn parse_voices(json: &str) -> Vec<Voice> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let mut out: Vec<Voice> = list
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Voice>(v).ok())
        .filter(|v| !v.name.is_empty())
        .collect();
    out.sort_by(|a, b| a.locale.cmp(&b.locale).then(a.name.cmp(&b.name)));
    out
}

/// The best voice for a language ("en-AU", or just "en"): the asked one if it's there, else installed before not,
/// on-phone before needing the internet, the same region before another, then the higher quality (as the Kotlin
/// Clock's `bestVoice`).
pub fn best_voice<'a>(voices: &'a [Voice], wanted: &str, language: &str) -> Option<&'a Voice> {
    if let Some(v) = voices.iter().find(|v| v.name == wanted) {
        return Some(v);
    }
    let lang = language.split(['-', '_']).next().unwrap_or("");
    voices
        .iter()
        .filter(|v| v.locale.split(['-', '_']).next().unwrap_or("") == lang && v.installed)
        .min_by_key(|v| {
            (
                v.network,
                !v.locale.eq_ignore_ascii_case(language),
                -v.quality,
            )
        })
}

/// What to read and how.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The lines, read one after another with a short pause between.
    pub lines: Vec<String>,
    /// The voice's name ([`Voice::name`]); empty for the phone's language.
    pub voice: String,
    /// Speed, 0.5 (slow) to 2 (fast); 1 is normal.
    pub speed: f32,
    /// The pause between lines, in milliseconds.
    pub pause_ms: u32,
    /// The notification channel (made by the app, with the Kotlin's id: Clock's `readout`).
    pub channel: String,
    /// The notification's title while it reads.
    pub title: String,
    /// The notification's button words ("Stop reading").
    pub stop: String,
}

impl Reading {
    /// The speed as the shell uses it: 0.5 to 2, and 1 for anything that isn't a number.
    pub fn speed(&self) -> f32 {
        if self.speed.is_finite() {
            self.speed.clamp(0.5, 2.0)
        } else {
            1.0
        }
    }

    /// As the shell's Java reads it.
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "lines": self.lines,
            "voice": self.voice,
            "speed": self.speed(),
            "pause_ms": self.pause_ms.min(5_000),
            "channel": if self.channel.is_empty() { "readout" } else { self.channel.as_str() },
            "title": self.title,
            "stop": if self.stop.trim().is_empty() { "Stop" } else { self.stop.as_str() },
        })
        .to_string()
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::{parse_voices, Reading, Voice};
    use crate::phone::{class, Phone};

    const SPEAK: &str = "org.plentysoftware.shell.PlentySpeak";

    /// The phone's voices. Waits (up to five seconds) for Android's speech engine to start, which answers on
    /// Android's main thread: call it on a thread of its own, never on Android's main thread (a receiver) or the
    /// app's screen thread (Android's main thread waits for that one while the app starts or comes back, so both
    /// would be held up: no voices, and "isn't responding"; found on the Pixel 9a, 14 December 2026).
    pub fn voices(phone: &Phone) -> Vec<Voice> {
        phone
            .with("the voices couldn't be listed", |env, c| {
                let cls = class(env, c, SPEAK)?;
                let s = env
                    .call_static_method(
                        &cls,
                        "voices",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                if s.is_null() {
                    return Ok(String::new());
                }
                let s: String = env.get_string(&JString::from(s))?.into();
                Ok(s)
            })
            .map(|j| parse_voices(&j))
            .unwrap_or_default()
    }

    /// Reads `reading` aloud, replacing anything being read.
    pub fn speak(phone: &Phone, reading: &Reading) -> Result<(), String> {
        let json = reading.to_json();
        phone.with("reading aloud couldn't start", |env, c| {
            let cls = class(env, c, SPEAK)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "speak",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Reads `reading` over the ringing call's ring (Plenty Core 0.35.3, Talk's T14: who's calling): on the ring's
    /// stream, so it follows the ring's volume and silent mode; no notification and no Stop reading button (the
    /// reading's `channel`, `title` and `stop` aren't used); the ringtone ducked where Android lets it; and it stops
    /// by itself when the call is answered, declined, silenced or ends. The app hears "spoken" when it's done or
    /// stopped, as for [`speak`]. An error when no call rings (only the default phone app's calls count).
    pub fn speak_over_ring(phone: &Phone, reading: &Reading) -> Result<(), String> {
        let json = reading.to_json();
        if crate::jcall::yes(
            phone,
            "org.plentysoftware.shell.PlentyRinging",
            "speak",
            true,
            &[crate::jcall::Arg::S(&json)],
        ) {
            Ok(())
        } else {
            Err("no call is ringing".into())
        }
    }

    /// Stops reading (a reading over the ring too).
    pub fn stop(phone: &Phone) -> Result<(), String> {
        phone.with("reading aloud couldn't be stopped", |env, c| {
            let cls = class(env, c, SPEAK)?;
            env.call_static_method(
                &cls,
                "stopReading",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// Whether it's reading now (over the ring too).
    pub fn speaking(phone: &Phone) -> bool {
        phone
            .with("reading aloud couldn't be checked", |env, c| {
                let cls = class(env, c, SPEAK)?;
                env.call_static_method(&cls, "isSpeaking", "()Z", &[])?.z()
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "android")]
pub use android::{speak, speak_over_ring, speaking, stop, voices};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
        {"name":"en-us-x-tpf-local","locale":"en-US","network":false,"installed":true,"quality":400},
        {"name":"en-au-x-aub-network","locale":"en-AU","network":true,"installed":true,"quality":500},
        {"name":"en-au-x-aua-local","locale":"en-AU","network":false,"installed":true,"quality":400},
        {"name":"en-au-x-auc-local","locale":"en-AU","network":false,"installed":false,"quality":500},
        {"name":"fr-fr-x-frc-local","locale":"fr-FR","network":false,"installed":true,"quality":300},
        {"name":"","locale":"de-DE"},
        {"locale":"de-DE"},
        7
    ]"#;

    #[test]
    fn voices_from_the_java() {
        let v = parse_voices(LIST);
        assert_eq!(v.len(), 5);
        assert_eq!(v[0].locale, "en-AU", "sorted by language");
        assert!(parse_voices("not json").is_empty());
        assert!(parse_voices("{}").is_empty());
    }

    #[test]
    fn the_best_voice_as_the_kotlin() {
        let v = parse_voices(LIST);
        assert_eq!(
            best_voice(&v, "fr-fr-x-frc-local", "en-AU").unwrap().name,
            "fr-fr-x-frc-local",
            "the one asked for"
        );
        assert_eq!(
            best_voice(&v, "", "en-AU").unwrap().name,
            "en-au-x-aua-local",
            "on the phone, installed, this region"
        );
        assert_eq!(
            best_voice(&v, "gone", "en-GB").unwrap().name,
            "en-au-x-aua-local"
        );
        assert!(best_voice(&v, "", "ja-JP").is_none());
    }

    #[test]
    fn readings_are_made_safe() {
        let r = Reading {
            lines: vec!["Good morning.".into(), "It's 7 o'clock.".into()],
            voice: String::new(),
            speed: 9.0,
            pause_ms: 99_999,
            channel: String::new(),
            title: "Morning read-out".into(),
            stop: " ".into(),
        };
        assert_eq!(r.speed(), 2.0);
        let j: serde_json::Value = serde_json::from_str(&r.to_json()).unwrap();
        assert_eq!(j["speed"], 2.0);
        assert_eq!(j["pause_ms"], 5000);
        assert_eq!(j["channel"], "readout");
        assert_eq!(j["stop"], "Stop");
        assert_eq!(j["lines"][1], "It's 7 o'clock.");
        let slow = Reading {
            speed: f32::NAN,
            ..r
        };
        assert_eq!(slow.speed(), 1.0);
    }
}
