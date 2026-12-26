//! The screen (docs/SHELL.md "Screen saver and the screen"): keep it on, set the app window's brightness, and show
//! the app over the lock screen (Clock's nightstand and its own ringing screen), and keep one screen out of
//! screenshots whatever Hide from screenshots says (Wallet's ID card: [`secure_while`]). Window settings change only on the
//! screen's own thread, so each goes through the shell's small `PlentyScreen`. The phone's screen saver is the
//! shell's `PlentyDream`, which opens the app at its nightstand place.

/// Android's window brightness for `level`: None follows the phone's own setting (-1); a level is kept between 0.01
/// (darkest that still shows) and 1.
pub fn brightness_value(level: Option<f32>) -> f32 {
    match level {
        Some(l) if l.is_finite() => l.clamp(0.01, 1.0),
        Some(_) => 0.01,
        None => -1.0,
    }
}

use std::sync::atomic::{AtomicBool, Ordering};

// Hide from screenshots as the person set it, and whether a screen open now asks for it anyway
static SETTING: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);
// a screen open now where screenshots are allowed whatever Hide from screenshots says (Code Scanner's full-screen code)
static ALLOWED: AtomicBool = AtomicBool::new(false);

fn now_wanted() -> bool {
    secure_wanted(
        SETTING.load(Ordering::SeqCst) && !ALLOWED.load(Ordering::SeqCst),
        HELD.load(Ordering::SeqCst),
    )
}

/// Whether the window is kept out of screenshots: when the person's Hide from screenshots is on, or while a screen
/// that must never be captured (an ID card) is open, whatever the setting says.
pub fn secure_wanted(setting: bool, held: bool) -> bool {
    setting || held
}

/// Notes Hide from screenshots as set (`files::secure_screen` calls this), giving what the window should be now.
pub fn note_setting(on: bool) -> bool {
    SETTING.store(on, Ordering::SeqCst);
    now_wanted()
}

/// Notes a screen asking to be kept out of screenshots (or no longer), giving what the window should be now.
pub fn note_held(on: bool) -> bool {
    HELD.store(on, Ordering::SeqCst);
    now_wanted()
}

/// Notes a screen where screenshots are allowed even with Hide from screenshots on (Plenty Code Scanner's Show full
/// screen and My card, Declan's answer C1 of 16 December 2026), or no longer, giving what the window should be now. A
/// screen that must never be captured ([`note_held`]) still wins.
pub fn note_allowed(on: bool) -> bool {
    ALLOWED.store(on, Ordering::SeqCst);
    now_wanted()
}

/// A volume key a screen asked for (Plenty Recipes' Cooking: volume down is next, up is back), from
/// [`take_volume_key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeKey {
    /// Volume up.
    Up,
    /// Volume down.
    Down,
}

impl VolumeKey {
    /// From the shell's Java (1 up, 0 down, anything else none).
    ///
    /// ```
    /// use plenty_shell::screen::VolumeKey;
    /// assert_eq!(VolumeKey::from_java(0), Some(VolumeKey::Down));
    /// assert_eq!(VolumeKey::from_java(-1), None);
    /// ```
    pub fn from_java(n: i32) -> Option<VolumeKey> {
        match n {
            1 => Some(VolumeKey::Up),
            0 => Some(VolumeKey::Down),
            _ => None,
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use super::brightness_value;
    use crate::phone::{class, Phone};

    const SCREEN: &str = "org.plentysoftware.shell.PlentyScreen";
    const ACTIVITY: &str = "org.plentysoftware.shell.PlentyActivity";

    fn call(
        phone: &Phone,
        what: &str,
        method: &str,
        sig: &str,
        arg: JValue<'_, '_>,
    ) -> Result<(), String> {
        phone.with_screen(what, |env, a| {
            let cls = class(env, a, SCREEN)?;
            env.call_static_method(&cls, method, sig, &[JValue::Object(a), arg])?;
            Ok(())
        })
    }

    /// Keeps the screen on while the app shows (`FLAG_KEEP_SCREEN_ON`), or lets it sleep again.
    pub fn keep_on(phone: &Phone, on: bool) -> Result<(), String> {
        call(
            phone,
            "the screen couldn't be kept on",
            "keepOn",
            "(Landroid/app/Activity;Z)V",
            JValue::Bool(u8::from(on)),
        )
    }

    /// Hides the status and navigation bars while the app shows (the nightstand: a swipe shows them for a moment),
    /// or shows them again.
    pub fn bars(phone: &Phone, hidden: bool) -> Result<(), String> {
        call(
            phone,
            "the bars couldn't be hidden",
            "bars",
            "(Landroid/app/Activity;Z)V",
            JValue::Bool(u8::from(hidden)),
        )
    }

    /// The app window's brightness, 0.01 to 1, while it shows; None to follow the phone again.
    pub fn brightness(phone: &Phone, level: Option<f32>) -> Result<(), String> {
        call(
            phone,
            "the brightness couldn't be set",
            "brightness",
            "(Landroid/app/Activity;F)V",
            JValue::Float(brightness_value(level)),
        )
    }

    /// Keeps the window out of screenshots and the recent apps view while one screen is open (Wallet's ID card),
    /// whatever Hide from screenshots says (`FLAG_SECURE`, the same flag as [`crate::files::secure_screen`]); `false`
    /// when that screen closes puts the window back to the person's own setting. Call it again after
    /// `secure_screen` changes nothing: the two are kept together.
    pub fn secure_while(phone: &Phone, on: bool) -> Result<(), String> {
        let wanted = super::note_held(on);
        call(
            phone,
            "the screen couldn't be kept out of screenshots",
            "secure",
            "(Landroid/app/Activity;Z)V",
            JValue::Bool(u8::from(wanted)),
        )
    }

    /// Lets screenshots be taken while one screen is open, whatever Hide from screenshots says (Plenty Code Scanner's
    /// Show full screen and My card, answer C1); `false` when it closes puts the window back to the person's setting.
    pub fn allow_while(phone: &Phone, on: bool) -> Result<(), String> {
        let wanted = super::note_allowed(on);
        call(
            phone,
            "screenshots couldn't be allowed",
            "secure",
            "(Landroid/app/Activity;Z)V",
            JValue::Bool(u8::from(wanted)),
        )
    }

    /// Shows the app over the lock screen and turns the screen on (`setShowWhenLocked`, `setTurnScreenOn`), or
    /// stops. For the nightstand and a ringing screen only: turn it off again when they close.
    pub fn over_lock(phone: &Phone, on: bool) -> Result<(), String> {
        call(
            phone,
            "the app couldn't show over the lock screen",
            "overLock",
            "(Landroid/app/Activity;Z)V",
            JValue::Bool(u8::from(on)),
        )
    }

    /// Hands the volume keys to the app while one screen asks (Plenty Recipes' Cooking), or gives them back to
    /// Android. While something rings they stay the ringing's (they quieten it, as always); the volume itself isn't
    /// changed while the screen has them. Read each press with [`take_volume_key`]; turn it off when the screen
    /// closes or the app goes to the background.
    pub fn volume_keys(phone: &Phone, on: bool) -> Result<(), String> {
        phone.with("the volume keys couldn't be handed over", |env, c| {
            let a = class(env, c, ACTIVITY)?;
            env.call_static_method(&a, "volumeKeys", "(Z)V", &[JValue::Bool(u8::from(on))])?;
            Ok(())
        })
    }

    /// Starts counting the times the screen turns off (once per process; again does nothing).
    pub fn listen_off(phone: &Phone) -> Result<(), String> {
        phone.with_screen("the screen couldn't be watched", |env, a| {
            let cls = class(env, a, SCREEN)?;
            env.call_static_method(
                &cls,
                "listenOff",
                "(Landroid/app/Activity;)V",
                &[JValue::Object(a)],
            )?;
            Ok(())
        })
    }

    /// The next volume key pressed since the screen asked for them ([`volume_keys`]), oldest first; `None` when there
    /// are no more. Call it from a short timer while the screen is open.
    pub fn take_volume_key(phone: &Phone) -> Option<super::VolumeKey> {
        phone
            .with("the volume keys couldn't be read", |env, c| {
                let a = class(env, c, ACTIVITY)?;
                env.call_static_method(&a, "takeVolumeKey", "()I", &[])?.i()
            })
            .ok()
            .and_then(super::VolumeKey::from_java)
    }

    /// How many times the screen has turned off since [`listen_off`] (0 before; only ever goes up).
    pub fn off_count(phone: &Phone) -> i32 {
        phone
            .with_screen("the screen couldn't be watched", |env, a| {
                let cls = class(env, a, SCREEN)?;
                env.call_static_method(&cls, "offCount", "()I", &[])?.i()
            })
            .unwrap_or(0)
    }
}

#[cfg(target_os = "android")]
pub use android::{
    allow_while, bars, brightness, keep_on, listen_off, off_count, over_lock, secure_while,
    take_volume_key, volume_keys,
};

/// Whether the screen turned off since a count was taken from [`off_count`] (Plenty Notes: open locked notes close
/// when the screen turns off). The count only goes up, so any change means at least one.
///
/// ```
/// assert!(!plenty_shell::screen::went_off(3, 3));
/// assert!(plenty_shell::screen::went_off(3, 4));
/// ```
pub fn went_off(then: i32, now: i32) -> bool {
    now != then
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_levels() {
        assert_eq!(brightness_value(None), -1.0);
        assert_eq!(brightness_value(Some(0.0)), 0.01);
        assert_eq!(brightness_value(Some(0.4)), 0.4);
        assert_eq!(brightness_value(Some(3.0)), 1.0);
        assert_eq!(brightness_value(Some(f32::NAN)), 0.01);
    }

    #[test]
    fn a_held_screen_stays_secure_whatever_the_setting() {
        assert!(!secure_wanted(false, false));
        assert!(secure_wanted(true, false));
        assert!(secure_wanted(false, true));
        // the setting off while an ID card is open: still secure; the card closes: back to the setting
        assert!(note_held(true));
        assert!(note_setting(false));
        assert!(!note_held(false));
        assert!(note_setting(true));
        assert!(note_held(false));
        assert!(!note_setting(false));
    }
}

/// The phone's own dark mode (Plenty Core branch `joey-core`, for Little Joey's night look "Also when the phone goes
/// dark"): whether it's on now, and when it came on while the app's screen was open (`PlentyActivity` notes the
/// change; the app reads it on its own tick, so no hook is needed).
#[cfg(target_os = "android")]
mod dark {
    use jni::objects::JValue;

    use crate::phone::{class, Phone};

    const ACTIVITY: &str = "org.plentysoftware.shell.PlentyActivity";

    /// Whether the phone's own dark mode is on.
    pub fn phone_dark(phone: &Phone) -> bool {
        phone
            .with("dark mode couldn't be read", |env, c| {
                let cls = class(env, c, ACTIVITY)?;
                env.call_static_method(
                    &cls,
                    "isDark",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(true)
    }

    /// The shell's reading of the phone's connection (`PlentyNetwork`).
    const NETWORK: &str = "org.plentysoftware.shell.PlentyNetwork";

    /// The phone's connection now, for choosing a server's home or away address (Plenty Core 0.34.9,
    /// `plenty_sync::addresses`), registered by `Phone::kept`.
    pub fn network_kind() -> plenty_sync::addresses::Network {
        use plenty_sync::addresses::Network;
        let Some(phone) = crate::phone::kept_phone() else {
            return Network::Unknown;
        };
        let kind = phone
            .with("the phone's connection couldn't be read", |env, c| {
                let cls = class(env, c, NETWORK)?;
                env.call_static_method(
                    &cls,
                    "kind",
                    "(Landroid/content/Context;)I",
                    &[JValue::Object(c)],
                )?
                .i()
            })
            .unwrap_or(0);
        match kind {
            1 => Network::Wifi,
            2 => Network::Mobile,
            _ => Network::Unknown,
        }
    }

    /// The shell's count of the app going to the background and back (`PlentyAway`, any activity the manifest names).
    const AWAY: &str = "org.plentysoftware.shell.PlentyAway";

    /// Starts counting the app's comings and goings (`Phone::kept` does this once per process).
    pub fn count_away(phone: &Phone) {
        let _ = phone.with(
            "the app's comings and goings couldn't be counted",
            |env, c| {
                let cls = class(env, c, AWAY)?;
                env.call_static_method(
                    &cls,
                    "register",
                    "(Landroid/content/Context;)V",
                    &[JValue::Object(c)],
                )?;
                Ok(())
            },
        );
    }

    /// How many times the app has come back from the background, and when it last left (ms since 1970, 0 never):
    /// App lock's Lock again after (Plenty Core 0.34.8), registered with plenty_ui::lock by `Phone::kept`, so every
    /// app's lock follows Android's Stop and Start without its own android_main doing anything.
    pub fn away() -> Option<(u64, i64)> {
        let phone = crate::phone::kept_phone()?;
        phone
            .with("the app's comings and goings couldn't be read", |env, c| {
                let cls = class(env, c, AWAY)?;
                let back = env.call_static_method(&cls, "comebacks", "()J", &[])?.j()?;
                let left = env.call_static_method(&cls, "stoppedAt", "()J", &[])?.j()?;
                Ok((u64::try_from(back).unwrap_or(0), left))
            })
            .ok()
    }

    /// When the phone's dark mode came on while the screen was open (ms since 1970), if it did.
    pub fn dark_since(phone: &Phone) -> Option<i64> {
        phone
            .with("dark mode couldn't be read", |env, c| {
                let cls = class(env, c, ACTIVITY)?;
                env.call_static_method(&cls, "darkSince", "()J", &[])?.j()
            })
            .ok()
            .filter(|t| *t > 0)
    }
}

#[cfg(target_os = "android")]
pub use dark::{away, count_away, dark_since, network_kind, phone_dark};

/// Called by the shell's `PlentyAway` on Android's Start as the app comes back from the background, which it left at
/// `left` (ms since 1970): App lock locks then, before the screen is drawn again (Plenty Core 0.34.9).
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyAway.cameBack"): only reads the number JNI hands it.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyAway_cameBack<'a>(
    _env: jni::JNIEnv<'a>,
    _class: jni::objects::JClass<'a>,
    left: i64,
) {
    plenty_ui::lock::came_back_now(left);
}
