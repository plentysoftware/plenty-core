//! Listening in the background (Plenty Core, branch `joey-core`, for Little Joey's "Get Need a hand? straight away";
//! Plenty Find's live view later): a quiet foreground service ("Listening for Need a hand?") that keeps the app's
//! process alive, so the app's own Rust thread can hold Plenty Connect's live channel open (`plenty_sync::live`).
//! The service does no work itself. When Android starts it again by itself (after the app was closed, or after a
//! restart through the app's boot receiver `PlentyListen$Boot`), it loads the app's Rust and hands the app's
//! background hook the job [`JOB`], so the app starts listening again. The app declares the service (special use) and
//! the receiver in its manifest (docs/SHELL.md "Listening").
//!
//! ```
//! use plenty_shell::listen::Listening;
//! let l = Listening { channel: "listening".into(), channel_name: "Listening for Need a hand?".into(),
//!     title: "Listening for Need a hand?".into(), text: "So a call from Emily comes straight away".into(),
//!     open: "family".into() };
//! assert!(l.to_json().contains("\"channelName\""));
//! ```

use serde_json::json;

/// The background job the app's hook is handed when the service starts again by itself.
pub const JOB: &str = "plenty-listen";

/// What the quiet notification shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    /// Its channel (a quiet one, made the first time).
    pub channel: String,
    /// The channel's name in Android's settings.
    pub channel_name: String,
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
    /// The place in the app a tap opens (`plenty_open`), or "".
    pub open: String,
}

impl Listening {
    /// As the shell's Java reads it.
    pub fn to_json(&self) -> String {
        json!({
            "channel": self.channel,
            "channelName": self.channel_name,
            "title": self.title,
            "text": self.text,
            "open": self.open,
        })
        .to_string()
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JValue};
    use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
    use jni::JNIEnv;

    use super::{Listening, JOB};
    use crate::phone::{class, Phone};

    extern "Rust" {
        /// The app's background jobs (the same hook `PlentyWorker` calls, from the app's `app_hooks!`).
        fn plenty_background_job(job: &str, phone: &Phone) -> bool;
    }

    /// Called by `PlentyListen` when Android started it again by itself: hands [`JOB`] to the app's background hook,
    /// which starts listening on its own thread and returns.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "Listening"): takes only what JNI gives it, and never
    // panics.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyListen_started<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
    ) -> jboolean {
        let Ok(phone) = Phone::from_context(&mut env, &context) else {
            return JNI_FALSE;
        };
        // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
        if unsafe { plenty_background_job(JOB, &phone) } {
            JNI_TRUE
        } else {
            JNI_FALSE
        }
    }

    const LISTEN: &str = "org.plentysoftware.shell.PlentyListen";

    /// Starts listening (or changes the notification's words). It stays on, through restarts, until [`stop`].
    pub fn start(phone: &Phone, l: &Listening) -> Result<(), String> {
        let json = l.to_json();
        phone.with("listening couldn't start", |env, c| {
            let cls = class(env, c, LISTEN)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "start",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Stops listening: the notification and the service go, and it won't start again after a restart.
    pub fn stop(phone: &Phone) -> Result<(), String> {
        phone.with("listening couldn't stop", |env, c| {
            let cls = class(env, c, LISTEN)?;
            env.call_static_method(
                &cls,
                "stop",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// Whether listening is on (it was started and not stopped; kept across restarts).
    pub fn is_on(phone: &Phone) -> bool {
        phone
            .with("listening couldn't be checked", |env, c| {
                let cls = class(env, c, LISTEN)?;
                env.call_static_method(
                    &cls,
                    "isOn",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "android")]
pub use android::{is_on, start, stop};
