//! A long job with a progress notification and Stop (Plenty Core, branch `recipes-core`, for Plenty Recipes'
//! "Reading page 3 of 12"; Voice Recorder's transcription later): the shell keeps a foreground service (special use)
//! showing the app's words and a progress bar, so the work carries on with the app in the background. The work
//! itself is the app's Rust, on its own thread: it calls [`show`] after each step, asks [`stop_asked`] between steps
//! (the notification's Stop button), and calls [`finish`] at the end. The app declares the service and
//! `FOREGROUND_SERVICE_SPECIAL_USE` in its manifest (docs/SHELL.md "Long jobs").

use serde_json::json;

/// What the progress notification shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// The job's name in the app (told back nowhere; for the app's own records).
    pub job: String,
    /// The notification channel's id (kept from the old app: Recipes' `scan`).
    pub channel: String,
    /// The channel's name in Android's settings ("Reading scanned pages").
    pub channel_name: String,
    /// Its title ("Reading your scanned pages").
    pub title: String,
    /// Its words ("Reading page 3 of 12").
    pub text: String,
    /// Steps done.
    pub done: u32,
    /// Steps in all (0: no bar, just the words).
    pub of: u32,
    /// The Stop button's words.
    pub stop: String,
    /// The place in the app a tap opens (`plenty_open`), or "" for the app as it was.
    pub open: String,
}

impl Progress {
    /// As the shell's Java reads it.
    pub fn to_json(&self) -> String {
        json!({
            "job": self.job,
            "channel": self.channel,
            "channelName": self.channel_name,
            "title": self.title,
            "text": self.text,
            "done": self.done.min(self.of.max(self.done)),
            "of": self.of,
            "stop": self.stop,
            "open": self.open,
        })
        .to_string()
    }

    /// How far along, 0 to 100 (0 when there are no steps).
    ///
    /// ```
    /// let mut p = plenty_shell::job::Progress { job: String::new(), channel: "scan".into(), channel_name: String::new(),
    ///     title: String::new(), text: String::new(), done: 3, of: 12, stop: "Stop".into(), open: String::new() };
    /// assert_eq!(p.percent(), 25);
    /// p.of = 0;
    /// assert_eq!(p.percent(), 0);
    /// ```
    pub fn percent(&self) -> u32 {
        (self.done.min(self.of).saturating_mul(100))
            .checked_div(self.of)
            .unwrap_or(0)
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use super::Progress;
    use crate::phone::{class, Phone};

    const JOB: &str = "org.plentysoftware.shell.PlentyJob";

    /// Starts the job's notification, or changes it (call after each step). Starting forgets an earlier Stop.
    pub fn show(phone: &Phone, p: &Progress) -> Result<(), String> {
        let json = p.to_json();
        phone.with("the progress couldn't be shown", |env, c| {
            let cls = class(env, c, JOB)?;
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

    /// Whether the person tapped Stop since the job started.
    pub fn stop_asked(phone: &Phone) -> bool {
        phone
            .with("the job couldn't be checked", |env, c| {
                let cls = class(env, c, JOB)?;
                env.call_static_method(&cls, "stopAsked", "()Z", &[])?.z()
            })
            .unwrap_or(false)
    }

    /// The job is over: its notification and service go (show a "done" notification with `notify` if wanted).
    pub fn finish(phone: &Phone) -> Result<(), String> {
        phone.with("the job couldn't be finished", |env, c| {
            let cls = class(env, c, JOB)?;
            env.call_static_method(
                &cls,
                "finish",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }
}

#[cfg(target_os = "android")]
pub use android::{finish, show, stop_asked};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_words_for_java() {
        let p = Progress {
            job: "scan".into(),
            channel: "scan".into(),
            channel_name: "Reading scanned pages".into(),
            title: "Reading your scanned pages".into(),
            text: "Reading page 3 of 12".into(),
            done: 3,
            of: 12,
            stop: "Stop".into(),
            open: "scan".into(),
        };
        let v: serde_json::Value = serde_json::from_str(&p.to_json()).unwrap();
        assert_eq!(v["channelName"], "Reading scanned pages");
        assert_eq!((v["done"].as_u64(), v["of"].as_u64()), (Some(3), Some(12)));
        assert_eq!(
            Progress {
                done: 20,
                ..p.clone()
            }
            .percent(),
            100
        );
    }
}
