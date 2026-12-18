//! Ringing (docs/SHELL.md "Alarms and ringing"): the shell's foreground service `PlentyRing` plays a [`Ring`] on the
//! alarm stream at the alarm volume (through Do Not Disturb, whatever the media volume), fading in from a level
//! that's never 0, falling back to the phone's alarm sound (and then any sound it has) so it's never silent. It
//! vibrates the ring's waveform, holds a wake lock, and shows the ringing screen over the lock screen through a
//! full-screen notification. Volume keys, a flip and shakes go to the app's `alarm` hook. It works with the app's
//! screen closed, and before the first unlock.
//!
//! Planned rings start by themselves ([`crate::alarm`]); [`start`] rings one now (a timer, a test).

use crate::alarm::Ring;

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::Ring;
    use crate::phone::{class, Phone};

    const RING: &str = "org.plentysoftware.shell.PlentyRing";

    /// Rings `ring` now (it needn't be in the plan). A ring already ringing gives way to it.
    pub fn start(phone: &Phone, ring: &Ring) -> Result<(), String> {
        let json = ring.checked()?.to_json();
        phone.with("the ringing couldn't start", |env, c| {
            let cls = class(env, c, RING)?;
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

    /// Stops whatever is ringing: the sound, the vibration, the screen and the notification.
    pub fn stop(phone: &Phone) -> Result<(), String> {
        phone.with("the ringing couldn't be stopped", |env, c| {
            let cls = class(env, c, RING)?;
            env.call_static_method(
                &cls,
                "stopRinging",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// The id of the ring ringing now, if one is.
    pub fn ringing(phone: &Phone) -> Option<String> {
        phone
            .with("the ringing couldn't be checked", |env, c| {
                let cls = class(env, c, RING)?;
                let s = env
                    .call_static_method(&cls, "ringingId", "()Ljava/lang/String;", &[])?
                    .l()?;
                if s.is_null() {
                    return Ok(None);
                }
                let s: String = env.get_string(&JString::from(s))?.into();
                Ok(Some(s))
            })
            .ok()
            .flatten()
    }

    /// The app's own ringing screen is showing (Plenty Clock's, [`Ring::app_screen`]): asks the app the ring's sound
    /// was handed to ([`Ring::hand_over`], Plenty Music's wake-up music) to play now, once for each ring. The
    /// shell's plain ringing screen asks by itself; with neither, the ring's own sound plays after
    /// [`crate::alarm::HAND_OVER_WAIT_SECS`].
    pub fn hand_over(phone: &Phone) -> Result<(), String> {
        phone.with_screen("the other app couldn't be asked to play", |env, a| {
            let cls = class(env, a, RING)?;
            env.call_static_method(
                &cls,
                "handOverNow",
                "(Landroid/content/Context;)V",
                &[JValue::Object(a)],
            )?;
            Ok(())
        })
    }

    /// Whether Android lets this app fill the screen with a ringing alarm over the lock screen (full-screen
    /// notifications; Android 14 and newer ask, before that always).
    pub fn full_screen_allowed(phone: &Phone) -> bool {
        if crate::phone::sdk(phone) < 34 {
            return true;
        }
        phone
            .with("full-screen alarms couldn't be checked", |env, c| {
                let name = env.new_string("notification")?;
                let nm = env
                    .call_method(
                        c,
                        "getSystemService",
                        "(Ljava/lang/String;)Ljava/lang/Object;",
                        &[(&name).into()],
                    )?
                    .l()?;
                env.call_method(&nm, "canUseFullScreenIntent", "()Z", &[])?
                    .z()
            })
            .unwrap_or(false)
    }

    /// Opens Android's page for this app's full-screen alarms ("Alarms over the lock screen"). Needs the app open.
    pub fn open_full_screen_page(phone: &Phone) -> Result<(), String> {
        crate::files::open_system(phone, "full_screen")
    }
}

#[cfg(target_os = "android")]
pub use android::{full_screen_allowed, hand_over, open_full_screen_page, ringing, start, stop};

/// The words a ring is started with must be safe for the screen and the notification; [`Ring::checked`] does that.
/// This is the one place the shell decides how loud a moment of the ring is ([`Ring::volume_at`]), so the Java's
/// fade can be checked against it: the steps the Java takes each second, from the start to full.
pub fn fade_steps(ring: &Ring) -> Vec<f32> {
    let secs = ring.fade_secs.min(crate::alarm::FADE_SECS_MAX);
    (0..=secs).map(|s| ring.volume_at(s as f32)).collect()
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;
    use crate::alarm::FADE_FROM_MIN;

    #[test]
    fn the_fade_table() {
        let mut r = Ring::new("a", 5);
        assert_eq!(fade_steps(&r), vec![1.0], "no fade: full from the start");
        r.fade_secs = 4;
        r.fade_from = 0.0;
        let steps = fade_steps(&r);
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0], FADE_FROM_MIN);
        assert_eq!(steps[4], 1.0);
        assert!(steps.windows(2).all(|w| w[0] <= w[1]));
        assert!(steps.iter().all(|v| *v > 0.0));
    }
}
