//! Rough location, once, while the app is open (Plenty Core branch `weather-core`; Weather handover §5.10 and §12
//! item 10; the Standard §4.3): never in the background, never Google's services. Android's own `LocationManager`
//! through the shell's `PlentyLocation`: a position from the last half hour straight away; otherwise every location
//! source asked at once and the first answer wins; failing that, a position from the last day. The app declares
//! `ACCESS_COARSE_LOCATION` only (docs/SHELL.md), asks for it with `permission::ask` after its own reason, and a
//! position never goes in the log.
//!
//! The choosing is plain Rust, tested on the computer:
//!
//! ```
//! use plenty_shell::location::{best, Position};
//! let now = 1_000_000_000;
//! let lines = ["network,-35.28,149.13,1200,999000000", "gps,-35.27,149.10,20,600000000"];
//! let p = best(&lines, now, 30 * 60 * 1000).unwrap();
//! assert_eq!(p.accuracy_m, 1200.0, "the newer one, as the older is past the half hour");
//! ```

use std::time::Duration;

/// A position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    /// Latitude.
    pub lat: f64,
    /// Longitude.
    pub lon: f64,
    /// How far off it may be, in metres.
    pub accuracy_m: f32,
    /// When it was found (milliseconds since 1970).
    pub at_ms: i64,
}

/// How recent a position is taken straight away (the Kotlin Weather's: half an hour).
pub const RECENT: Duration = Duration::from_secs(30 * 60);
/// How old a position may be when nothing newer comes (a day).
pub const FALLBACK: Duration = Duration::from_secs(24 * 3600);
/// How long every source is given to answer.
pub const WAIT: Duration = Duration::from_secs(20);

/// Why there's no position, in plain words (the Kotlin Weather's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Location is turned off on the phone.
    Off,
    /// The person didn't allow it.
    NotAllowed,
    /// Nothing answered.
    NotFound,
}

impl Problem {
    /// The words.
    pub fn words(self) -> &'static str {
        match self {
            Problem::Off => "Location is off",
            Problem::NotAllowed => "Location wasn't allowed. You can still search for your suburb.",
            Problem::NotFound => {
                "Couldn't find your location. Check location is on, or search for your suburb instead."
            }
        }
    }
}

/// Reads one of the shell's lines, "source,lat,lon,accuracy,time"; None when it isn't one or is off the Earth.
pub fn parse(line: &str) -> Option<Position> {
    let mut parts = line.split(',');
    let _source = parts.next()?;
    let lat: f64 = parts.next()?.trim().parse().ok()?;
    let lon: f64 = parts.next()?.trim().parse().ok()?;
    let accuracy_m: f32 = parts.next()?.trim().parse().ok()?;
    let at_ms: i64 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some()
        || !(-90.0..=90.0).contains(&lat)
        || !(-180.0..=180.0).contains(&lon)
        || !accuracy_m.is_finite()
    {
        return None;
    }
    Some(Position {
        lat,
        lon,
        accuracy_m: accuracy_m.max(0.0),
        at_ms,
    })
}

/// The best of the shell's lines no older than `max_age_ms` at `now_ms`: the newest, and of two within a minute
/// of each other the closer.
pub fn best(lines: &[&str], now_ms: i64, max_age_ms: i64) -> Option<Position> {
    lines
        .iter()
        .filter_map(|l| parse(l))
        .filter(|p| now_ms.saturating_sub(p.at_ms) <= max_age_ms)
        .reduce(|a, b| {
            if (a.at_ms - b.at_ms).abs() <= 60_000 {
                if b.accuracy_m < a.accuracy_m {
                    b
                } else {
                    a
                }
            } else if b.at_ms > a.at_ms {
                b
            } else {
                a
            }
        })
}

#[cfg(target_os = "android")]
pub use android::*;

#[cfg(target_os = "android")]
mod android {
    use std::time::Duration;

    use jni::objects::{JObjectArray, JString, JValue};

    use super::{best, parse, Position, Problem, FALLBACK, RECENT, WAIT};
    use crate::phone::{class, Phone};

    const CLASS: &str = "org.plentysoftware.shell.PlentyLocation";
    /// The one permission (rough location only).
    pub const PERMISSION: &str = "android.permission.ACCESS_COARSE_LOCATION";

    fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    /// Whether location is on in the phone's settings.
    pub fn on(phone: &Phone) -> bool {
        phone
            .with("location couldn't be checked", |env, c| {
                let cls = class(env, c, CLASS)?;
                env.call_static_method(
                    &cls,
                    "on",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Whether the person allowed rough location.
    pub fn allowed(phone: &Phone) -> bool {
        crate::permission::has(phone, PERMISSION)
    }

    /// Opens Android's location settings (for "Location is off").
    pub fn open_settings(phone: &Phone) -> Result<(), String> {
        crate::files::open_system(phone, "location")
    }

    fn lines(phone: &Phone, method: &str, sig: &str, args: &[JValue<'_, '_>]) -> Vec<String> {
        phone
            .with("location couldn't be read", |env, c| {
                let cls = class(env, c, CLASS)?;
                let mut all = vec![JValue::Object(c)];
                all.extend_from_slice(args);
                let got = env.call_static_method(&cls, method, sig, &all)?.l()?;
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
                        out.push(s);
                    }
                }
                Ok(out)
            })
            .unwrap_or_default()
    }

    /// The best position the phone already has, no older than `max_age`.
    pub fn recent(phone: &Phone, max_age: Duration) -> Option<Position> {
        let got = lines(
            phone,
            "last",
            "(Landroid/content/Context;)[Ljava/lang/String;",
            &[],
        );
        let refs: Vec<&str> = got.iter().map(String::as_str).collect();
        best(&refs, now_ms(), max_age.as_millis() as i64)
    }

    /// Asks every location source at once and gives the first answer, waiting up to `wait`. Blocks: call it off the
    /// screen's thread.
    pub fn current(phone: &Phone, wait: Duration) -> Option<Position> {
        let ms = wait.as_millis() as i64;
        lines(
            phone,
            "current",
            "(Landroid/content/Context;J)[Ljava/lang/String;",
            &[JValue::Long(ms)],
        )
        .iter()
        .find_map(|l| parse(l))
    }

    /// Where the phone is, as the Kotlin Weather found it: the last half hour's straight away; else every source at
    /// once; else the last day's. Blocks: call it off the screen's thread.
    pub fn find(phone: &Phone) -> Result<Position, Problem> {
        if !allowed(phone) {
            return Err(Problem::NotAllowed);
        }
        if !on(phone) {
            return Err(Problem::Off);
        }
        recent(phone, RECENT)
            .or_else(|| current(phone, WAIT))
            .or_else(|| recent(phone, FALLBACK))
            .ok_or(Problem::NotFound)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_choosing() {
        assert!(parse("gps,91,0,1,1").is_none());
        assert!(parse("gps,1,2,3").is_none());
        assert!(parse("gps,1,2,3,4,5").is_none());
        assert!(parse("gps,x,2,3,4").is_none());
        assert_eq!(parse("gps,1,2,-3,4").unwrap().accuracy_m, 0.0);
        // within a minute: the closer wins
        let p = best(&["a,1,1,500,1000", "b,2,2,50,30000"], 40_000, 100_000).unwrap();
        assert_eq!(p.lat, 2.0);
        assert!(best(&["a,1,1,5,0"], 10_000, 5_000).is_none(), "too old");
        assert!(best(&[], 0, 0).is_none());
        assert!(!Problem::NotFound.words().is_empty());
    }
}
