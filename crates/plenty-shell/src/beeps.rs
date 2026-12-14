//! Beeps at planned times (docs/SHELL.md "beeps"), for Plenty Clock's interval timer: a foreground service
//! (`PlentyBeeps`) holds the phone awake, beeps each step's number of beeps on the alarm stream when its time comes,
//! and shows a notification that counts down to the step's end, with a Stop button. It keeps going with the app
//! closed and the screen off. When the last step has beeped, or Stop is tapped, it ends and the app's `alarm` hook is
//! handed [`crate::alarm::Event::BeepsEnded`].
//!
//! ```
//! use plenty_shell::beeps::{Beeps, Step};
//! let b = Beeps {
//!     channel: "intervals".into(),
//!     title: "Interval timer".into(),
//!     stop: "Stop".into(),
//!     open: "timer".into(),
//!     steps: vec![Step { at: 1_000, beeps: 1, text: "Work · round 1 of 8".into(), until: 41_000 }],
//! };
//! assert!(b.checked().is_ok());
//! ```

use serde::{Deserialize, Serialize};

/// The most steps one run may have.
pub const STEPS_MAX: usize = 1000;

/// One step: at this time, beep this many times, and show these words counting down to `until`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Step {
    /// When it beeps (ms since 1970).
    pub at: i64,
    /// How many beeps (1 to 5; 0 for none).
    pub beeps: u8,
    /// The notification's words from then ("Rest · round 2 of 8").
    pub text: String,
    /// The notification counts down to this (ms since 1970); 0 for no countdown.
    pub until: i64,
}

/// A run of beeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Beeps {
    /// The notification channel (made by the app, with its own id: Clock's `intervals`).
    pub channel: String,
    /// The notification's title.
    pub title: String,
    /// The Stop button's words.
    pub stop: String,
    /// The place a tap on the notification opens the app at.
    pub open: String,
    /// The steps, soonest first. The last one ends the run (its beeps, then it stops).
    pub steps: Vec<Step>,
}

impl Beeps {
    /// The run as the shell keeps it, or why it can't run: at least one step, at most [`STEPS_MAX`], each with a time;
    /// beeps at most 5; steps sorted soonest first; words without control characters.
    pub fn checked(&self) -> Result<Beeps, String> {
        let mut b = self.clone();
        if b.steps.is_empty() || b.steps.len() > STEPS_MAX {
            return Err("beeps need between 1 and 1000 steps".into());
        }
        if b.steps.iter().any(|s| s.at <= 0) {
            return Err("each step needs a time".into());
        }
        let clean = |s: &str| -> String {
            s.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .take(200)
                .collect()
        };
        for s in &mut b.steps {
            s.beeps = s.beeps.min(5);
            s.text = clean(&s.text);
        }
        b.steps.sort_by_key(|s| s.at);
        b.title = clean(&b.title);
        b.stop = clean(&b.stop);
        if b.stop.trim().is_empty() {
            b.stop = "Stop".into();
        }
        if b.channel.is_empty() {
            b.channel = "beeps".into();
        }
        Ok(b)
    }

    /// As the shell's Java reads it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The step showing at `now` (the last one whose time has come), if any.
    pub fn step_at(&self, now: i64) -> Option<&Step> {
        self.steps
            .iter()
            .filter(|s| s.at <= now)
            .max_by_key(|s| s.at)
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use super::Beeps;
    use crate::phone::{class, Phone};

    const BEEPS: &str = "org.plentysoftware.shell.PlentyBeeps";

    /// Starts the run (replacing any run going). The app's manifest declares `PlentyBeeps` (docs/SHELL.md).
    pub fn start(phone: &Phone, beeps: &Beeps) -> Result<(), String> {
        let json = beeps.checked()?.to_json();
        phone.with("the beeps couldn't start", |env, c| {
            let cls = class(env, c, BEEPS)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "begin",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Stops the run (the app's hook isn't told: the app stopped it).
    pub fn stop(phone: &Phone) -> Result<(), String> {
        phone.with("the beeps couldn't be stopped", |env, c| {
            let cls = class(env, c, BEEPS)?;
            env.call_static_method(
                &cls,
                "end",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }
}

#[cfg(target_os = "android")]
pub use android::{start, stop};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn step(at: i64, beeps: u8) -> Step {
        Step {
            at,
            beeps,
            text: "Work".into(),
            until: at + 10,
        }
    }

    #[test]
    fn a_run_is_checked_and_sorted() {
        let b = Beeps {
            steps: vec![step(30, 9), step(10, 1)],
            ..Beeps::default()
        };
        let c = b.checked().unwrap();
        assert_eq!(c.steps[0].at, 10);
        assert_eq!(c.steps[1].beeps, 5);
        assert_eq!(c.stop, "Stop");
        assert_eq!(c.channel, "beeps");
        assert!(Beeps::default().checked().is_err());
        assert!(Beeps {
            steps: vec![step(0, 1)],
            ..Beeps::default()
        }
        .checked()
        .is_err());
    }

    #[test]
    fn the_step_showing_is_the_last_whose_time_came() {
        let b = Beeps {
            steps: vec![step(10, 1), step(20, 2), step(30, 3)],
            ..Beeps::default()
        };
        assert!(b.step_at(5).is_none());
        assert_eq!(b.step_at(25).map(|s| s.at), Some(20));
        assert_eq!(b.step_at(99).map(|s| s.at), Some(30));
        let back: Beeps = serde_json::from_str(&b.to_json()).unwrap();
        assert_eq!(back, b);
    }
}
