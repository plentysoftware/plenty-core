//! The phone's own step counter (branch `health-core`; Plenty Health on Android 8 to 13, where Health Connect
//! doesn't count the phone's steps): Android's `Sensor.TYPE_STEP_COUNTER`, the steps since the phone last started.
//! The shell's small `PlentySteps` listens on its own thread for the sensor's current count and stops again, so it
//! works from background work as well as with the app open. Keeping the differences (an hour's steps, a restart
//! starting the count again) is the app's plain Rust.
//!
//! From Android 10 the sensor needs the Physical activity permission ([`PERMISSION`], asked with
//! `permission::ask`); before that it needs none ([`needs_permission`]).

/// Android's Physical activity permission (Android 10 and newer).
pub const PERMISSION: &str = "android.permission.ACTIVITY_RECOGNITION";

/// Whether this Android version (`phone::sdk`) needs [`PERMISSION`] for the step counter.
///
/// ```
/// assert!(!plenty_shell::steps::needs_permission(28));
/// assert!(plenty_shell::steps::needs_permission(29));
/// ```
pub fn needs_permission(sdk: i32) -> bool {
    sdk >= 29
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use crate::phone::{class, Phone};

    const STEPS: &str = "org.plentysoftware.shell.PlentySteps";

    /// Whether the phone has a step counter.
    pub fn has(phone: &Phone) -> bool {
        phone
            .with("the step counter couldn't be found", |env, c| {
                let cls = class(env, c, STEPS)?;
                env.call_static_method(
                    &cls,
                    "has",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// The steps since the phone last started, waiting up to `wait_ms` for the sensor; None without a step counter,
    /// without the permission, or when the sensor didn't answer in time. Blocks the calling thread while it waits:
    /// call it off the screen's thread.
    pub fn count(phone: &Phone, wait_ms: i64) -> Option<i64> {
        phone
            .with("the step counter couldn't be read", |env, c| {
                let cls = class(env, c, STEPS)?;
                env.call_static_method(
                    &cls,
                    "count",
                    "(Landroid/content/Context;J)J",
                    &[JValue::Object(c), JValue::Long(wait_ms.max(0))],
                )?
                .j()
            })
            .ok()
            .filter(|n| *n >= 0)
    }
}

#[cfg(target_os = "android")]
pub use android::{count, has};
