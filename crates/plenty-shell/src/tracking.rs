//! Location all the time (Plenty Core branch `find-core`, for Plenty Find; Declan's yes, new apps answer A1): the
//! shell's `PlentyTracking`, a foreground service of type `location` with the app's notification words, listening
//! to what Rust asks for and nothing more:
//!
//! - fixes from the GPS and the network at a rate and distance, and the passive provider (other apps' fixes, free);
//! - Android's significant-motion sensor, one shot, to wake a still phone (GPS stays off while still);
//! - the accelerometer at 50 Hz, only while asked (driving), as total and sideways-and-forwards g;
//! - Android's proximity alerts around the app's places (`LocationManager.addProximityAlert`, no Google).
//!
//! Everything heard waits in the service as lines that Rust takes ([`Heard::from_line`]). When Android starts the
//! service again by itself, or after a restart (`PlentyTracking$Boot`), it loads the app's Rust and hands the app's
//! background hook the job [`JOB`], so the app carries on. Positions never go in the log. The app declares the
//! service (`foregroundServiceType="location"`), the receivers and the permissions (docs/SHELL.md "Tracking").
//!
//! ```
//! use plenty_shell::tracking::{Heard, Listen};
//! let l = Listen { gps_every_s: Some(15), passive: true, ..Listen::default() };
//! assert!(l.to_json().contains("\"gps\":15"));
//! assert_eq!(Heard::from_line("motion 1000"), Some(Heard::Motion { at_ms: 1000 }));
//! assert_eq!(Heard::from_line("near home 1 2000"), Some(Heard::Near { id: "home".into(), entering: true, at_ms: 2000 }));
//! ```

use serde_json::json;

/// The job the app's background hook gets when Android restarts the service.
pub const JOB: &str = "plenty-tracking";

/// A place to watch with Android's proximity alerts.
#[derive(Debug, Clone, PartialEq)]
pub struct Near {
    /// The app's id for it (letters, digits, `-` and `_`).
    pub id: String,
    /// Latitude.
    pub lat: f64,
    /// Longitude.
    pub lon: f64,
    /// Radius in metres.
    pub radius_m: f32,
}

/// What the service listens to now, and its notification's words.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Listen {
    /// GPS and network every this many seconds; `None` = off.
    pub gps_every_s: Option<u32>,
    /// …or after this many metres.
    pub min_distance_m: u32,
    /// The passive provider.
    pub passive: bool,
    /// The significant-motion one-shot.
    pub significant_motion: bool,
    /// The accelerometer at 50 Hz.
    pub accelerometer: bool,
    /// Places for proximity alerts.
    pub places: Vec<Near>,
    /// The notification's channel (made the first time, low importance).
    pub channel: String,
    /// The channel's name.
    pub channel_name: String,
    /// The notification's title.
    pub title: String,
    /// Its words.
    pub text: String,
    /// One action button's words ("Pause sharing"), handed back as `action` when tapped; "" for none.
    pub action: String,
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Listen {
    /// As the shell's Java reads it (places with a bad id or position are left out).
    pub fn to_json(&self) -> String {
        let places: Vec<_> = self
            .places
            .iter()
            .filter(|p| {
                safe_id(&p.id) && p.lat.abs() <= 90.0 && p.lon.abs() <= 180.0 && p.radius_m > 0.0
            })
            .map(|p| json!({"id": p.id, "lat": p.lat, "lon": p.lon, "r": p.radius_m}))
            .collect();
        json!({
            "gps": self.gps_every_s.unwrap_or(0),
            "dist": self.min_distance_m,
            "passive": self.passive,
            "motion": self.significant_motion,
            "accel": self.accelerometer,
            "places": places,
            "channel": self.channel,
            "channelName": self.channel_name,
            "title": self.title,
            "text": self.text,
            "action": self.action,
        })
        .to_string()
    }
}

/// Something the service heard.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// A fix, as `t lat lon accuracy speed heading source` (the app's engine reads it).
    Fix(String),
    /// The significant-motion sensor fired.
    Motion {
        /// When.
        at_ms: i64,
    },
    /// A proximity alert.
    Near {
        /// The place's id.
        id: String,
        /// Entering (else leaving).
        entering: bool,
        /// When.
        at_ms: i64,
    },
    /// Accelerometer readings: (ms, total g, g along the ground).
    Accel(Vec<(i64, f32, f32)>),
    /// The notification's button was tapped.
    Action {
        /// When.
        at_ms: i64,
    },
}

impl Heard {
    /// From one of the service's lines.
    pub fn from_line(line: &str) -> Option<Heard> {
        let (kind, rest) = line.split_once(' ')?;
        match kind {
            "fix" => Some(Heard::Fix(rest.to_string())),
            "motion" => Some(Heard::Motion {
                at_ms: rest.trim().parse().ok()?,
            }),
            "action" => Some(Heard::Action {
                at_ms: rest.trim().parse().ok()?,
            }),
            "near" => {
                let mut it = rest.split_whitespace();
                let id = it.next()?.to_string();
                let entering = it.next()? == "1";
                let at_ms = it.next()?.parse().ok()?;
                Some(Heard::Near {
                    id,
                    entering,
                    at_ms,
                })
            }
            "accel" => {
                // t0 step_ms then pairs "total,ground" for each reading
                let mut it = rest.split_whitespace();
                let t0: i64 = it.next()?.parse().ok()?;
                let step: i64 = it.next()?.parse().ok()?;
                let mut out = Vec::new();
                for (i, pair) in it.enumerate() {
                    let (a, b) = pair.split_once(',')?;
                    let (a, b): (f32, f32) = (a.parse().ok()?, b.parse().ok()?);
                    if a.is_finite() && b.is_finite() {
                        out.push((t0 + i as i64 * step, a, b));
                    }
                }
                Some(Heard::Accel(out))
            }
            _ => None,
        }
    }
}

#[cfg(target_os = "android")]
pub use android::*;

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
    use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
    use jni::JNIEnv;

    use super::{Heard, Listen, JOB};
    use crate::phone::{class, Phone};

    extern "Rust" {
        /// The app's background jobs (the same hook `PlentyWorker` calls, from the app's `app_hooks!`).
        fn plenty_background_job(job: &str, phone: &Phone) -> bool;
    }

    /// Called by `PlentyTracking` when Android started it again by itself: hands [`JOB`] to the app's background
    /// hook, which carries on on its own thread and returns.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "Tracking"): takes only what JNI gives it, and never
    // panics.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyTracking_started<'a>(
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

    const CLASS: &str = "org.plentysoftware.shell.PlentyTracking";
    /// Precise location (asked first, with rough).
    pub const FINE: &str = "android.permission.ACCESS_FINE_LOCATION";
    /// Location all the time (asked after, on Android's own page).
    pub const BACKGROUND: &str = "android.permission.ACCESS_BACKGROUND_LOCATION";

    fn call_json(phone: &Phone, method: &str, json: &str, why: &str) -> Result<(), String> {
        phone.with(why, |env, c| {
            let cls = class(env, c, CLASS)?;
            let j = env.new_string(json)?;
            env.call_static_method(
                &cls,
                method,
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Starts the service (or changes what it listens to and its words). It stays on, through restarts, until
    /// [`stop`].
    pub fn start(phone: &Phone, l: &Listen) -> Result<(), String> {
        call_json(
            phone,
            "start",
            &l.to_json(),
            "location sharing couldn't start",
        )
    }

    /// Stops it: the notification and the listening go, and it won't start again after a restart.
    pub fn stop(phone: &Phone) -> Result<(), String> {
        phone.with("location sharing couldn't stop", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                "stop",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    fn flag(phone: &Phone, method: &str) -> bool {
        phone
            .with("location sharing couldn't be checked", |env, c| {
                let cls = class(env, c, CLASS)?;
                env.call_static_method(
                    &cls,
                    method,
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Whether the service is meant to be on.
    pub fn is_on(phone: &Phone) -> bool {
        flag(phone, "isOn")
    }

    /// Whether the phone allows location all the time (Android 10 and newer ask separately).
    pub fn all_the_time(phone: &Phone) -> bool {
        flag(phone, "allTheTime")
    }

    /// Whether the phone allows precise location.
    pub fn precise(phone: &Phone) -> bool {
        crate::permission::has(phone, FINE)
    }

    /// Whether Android leaves the app out of battery optimisation.
    pub fn battery_ok(phone: &Phone) -> bool {
        flag(phone, "batteryOk")
    }

    /// Opens Android's page to leave the app out of battery optimisation.
    pub fn ask_battery(phone: &Phone) -> Result<(), String> {
        phone.with("the battery page couldn't open", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                "askBattery",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// Opens the app's own location permission page (where "Allow all the time" is).
    pub fn open_app_location(phone: &Phone) -> Result<(), String> {
        phone.with("the permission page couldn't open", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                "openAppPage",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// The phone's battery: (percent, charging).
    pub fn battery(phone: &Phone) -> Option<(u8, bool)> {
        let n = phone
            .with("the battery couldn't be read", |env, c| {
                let cls = class(env, c, CLASS)?;
                env.call_static_method(
                    &cls,
                    "battery",
                    "(Landroid/content/Context;)I",
                    &[JValue::Object(c)],
                )?
                .i()
            })
            .ok()?;
        // percent, plus 1000 while charging; -1 unknown
        (n >= 0).then(|| (((n % 1000).clamp(0, 100)) as u8, n >= 1000))
    }

    /// Takes everything heard since the last time.
    pub fn take(phone: &Phone) -> Vec<Heard> {
        phone
            .with("location couldn't be read", |env, c| {
                let cls = class(env, c, CLASS)?;
                let got = env
                    .call_static_method(
                        &cls,
                        "take",
                        "(Landroid/content/Context;)[Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                if got.is_null() {
                    return Ok(Vec::new());
                }
                let arr = JObjectArray::from(got);
                let n = env.get_array_length(&arr)?;
                let mut out = Vec::new();
                for i in 0..n {
                    let o = env.get_object_array_element(&arr, i)?;
                    if !o.is_null() {
                        let s: String = env.get_string(&JString::from(o))?.into();
                        if let Some(h) = Heard::from_line(&s) {
                            out.push(h);
                        }
                    }
                }
                Ok(out)
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(
            Heard::from_line("fix 1 2 3 4 - - gps"),
            Some(Heard::Fix("1 2 3 4 - - gps".into()))
        );
        assert_eq!(
            Heard::from_line("action 5"),
            Some(Heard::Action { at_ms: 5 })
        );
        assert_eq!(
            Heard::from_line("accel 1000 20 1.0,0.1 4.5,0.2"),
            Some(Heard::Accel(vec![(1000, 1.0, 0.1), (1020, 4.5, 0.2)]))
        );
        assert!(Heard::from_line("accel 1000 20 x,y").is_none());
        assert!(Heard::from_line("near a").is_none());
        assert!(Heard::from_line("what 1").is_none());
        assert!(Heard::from_line("").is_none());
    }

    #[test]
    fn places_with_bad_ids_are_left_out() {
        let l = Listen {
            places: vec![
                Near {
                    id: "home".into(),
                    lat: -35.22,
                    lon: 149.2,
                    radius_m: 150.0,
                },
                Near {
                    id: "bad id".into(),
                    lat: 0.0,
                    lon: 0.0,
                    radius_m: 150.0,
                },
                Near {
                    id: "far".into(),
                    lat: 99.0,
                    lon: 0.0,
                    radius_m: 150.0,
                },
            ],
            ..Listen::default()
        };
        let j = l.to_json();
        assert!(j.contains("\"home\"") && !j.contains("bad id") && !j.contains("\"far\""));
        assert!(j.contains("\"gps\":0"), "GPS off");
    }
}
