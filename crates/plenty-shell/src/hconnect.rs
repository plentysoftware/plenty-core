//! Health Connect (Plenty Core, branch `health-core`, for Plenty Health; Declan's yes of 16 December 2026, answer
//! A1). One Rust-facing piece for every Android version: Google's Jetpack client `androidx.health.connect:
//! connect-client` reaches the Health Connect app on Android 9 to 13 and Android's own Health Connect on 14 and newer
//! (it uses the framework itself there), so the shell has one path to test. On Android 8 Health Connect is missing.
//!
//! - [`status`]: missing (Android 8), needs installing or updating, or ready.
//! - [`ask`]: Health Connect's own permission screen for the kinds wanted ([`Kind::read`], [`Kind::write`],
//!   [`BACKGROUND`], [`HISTORY`]); [`granted`] says what's allowed now.
//! - [`read`]: a kind's records between two times, one page at a time; [`write`] and [`delete`]: the app's own
//!   records, by the app's own id (Health Connect's client record id), never another app's.
//! - Each call that waits on Health Connect returns a ticket; [`answer`] gives its answer once it's there (a Slint
//!   timer or the background job asks). Answers are plain JSON, read here by [`Answer::read`] (tested on the computer).
//!
//! The Java (`PlentyHealthConnect`) only moves values across; what they mean is here. The permission rationale
//! screen Health Connect asks every app for is `PlentyHealthRationale` (docs/SHELL.md "Health Connect").
//!
//! ```
//! use plenty_shell::hconnect::{Answer, Kind};
//! assert_eq!(Kind::Steps.read(), "android.permission.health.READ_STEPS");
//! let a = Answer::read(r#"{"ok":true,"records":[{"start":0,"end":60000,"value":120,"source":"com.garmin"}]}"#);
//! assert_eq!(a.records[0].value, Some(120));
//! assert!(Answer::read("nonsense").problem.is_some());
//! ```

use serde::{Deserialize, Serialize};

/// Reading in the background (Android 15 and newer ask for it; older phones always may while allowed).
pub const BACKGROUND: &str = "android.permission.health.READ_HEALTH_DATA_IN_BACKGROUND";
/// Reading other apps' records older than 30 days.
pub const HISTORY: &str = "android.permission.health.READ_HEALTH_DATA_HISTORY";
/// Health Connect's package on Android 9 to 13 (its store page, when it needs installing).
pub const PROVIDER: &str = "com.google.android.apps.healthdata";

/// Whether Health Connect can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Not on this phone and can't be (Android 8).
    Missing,
    /// Android 9 to 13 without the Health Connect app, or with one too old.
    NeedsInstall,
    /// Ready.
    Ready,
}

impl Status {
    /// From the Java's number (0, 1, 2).
    pub fn from_code(code: i32) -> Status {
        match code {
            2 => Status::Ready,
            1 => Status::NeedsInstall,
            _ => Status::Missing,
        }
    }
}

/// A kind of record (design handover §12.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Steps.
    Steps,
    /// Distance.
    Distance,
    /// Floors climbed.
    Floors,
    /// Exercise sessions.
    Exercise,
    /// Sleep sessions, with stages.
    Sleep,
    /// Heart rate.
    Heart,
    /// Resting heart rate.
    RestingHeart,
    /// Weight.
    Weight,
    /// Body fat.
    BodyFat,
    /// Water.
    Hydration,
    /// Food.
    Nutrition,
    /// Blood oxygen.
    Oxygen,
    /// Blood pressure.
    Pressure,
    /// Menstrual flow.
    MenstruationFlow,
    /// Menstrual periods.
    MenstruationPeriod,
    /// Ovulation tests.
    OvulationTest,
    /// Cervical mucus.
    CervicalMucus,
    /// Basal body temperature.
    BasalTemperature,
    /// Sexual activity.
    SexualActivity,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Kind; 19] = [
        Kind::Steps,
        Kind::Distance,
        Kind::Floors,
        Kind::Exercise,
        Kind::Sleep,
        Kind::Heart,
        Kind::RestingHeart,
        Kind::Weight,
        Kind::BodyFat,
        Kind::Hydration,
        Kind::Nutrition,
        Kind::Oxygen,
        Kind::Pressure,
        Kind::MenstruationFlow,
        Kind::MenstruationPeriod,
        Kind::OvulationTest,
        Kind::CervicalMucus,
        Kind::BasalTemperature,
        Kind::SexualActivity,
    ];

    /// The name the Java knows it by (and the permission's ending).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Steps => "steps",
            Kind::Distance => "distance",
            Kind::Floors => "floors",
            Kind::Exercise => "exercise",
            Kind::Sleep => "sleep",
            Kind::Heart => "heart",
            Kind::RestingHeart => "resting_heart",
            Kind::Weight => "weight",
            Kind::BodyFat => "body_fat",
            Kind::Hydration => "hydration",
            Kind::Nutrition => "nutrition",
            Kind::Oxygen => "oxygen",
            Kind::Pressure => "pressure",
            Kind::MenstruationFlow => "menstruation_flow",
            Kind::MenstruationPeriod => "menstruation_period",
            Kind::OvulationTest => "ovulation_test",
            Kind::CervicalMucus => "cervical_mucus",
            Kind::BasalTemperature => "basal_temperature",
            Kind::SexualActivity => "sexual_activity",
        }
    }

    /// A kind by its key.
    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.key() == key)
    }

    fn permission_word(self) -> &'static str {
        match self {
            Kind::Steps => "STEPS",
            Kind::Distance => "DISTANCE",
            Kind::Floors => "FLOORS_CLIMBED",
            Kind::Exercise => "EXERCISE",
            Kind::Sleep => "SLEEP",
            Kind::Heart => "HEART_RATE",
            Kind::RestingHeart => "RESTING_HEART_RATE",
            Kind::Weight => "WEIGHT",
            Kind::BodyFat => "BODY_FAT",
            Kind::Hydration => "HYDRATION",
            Kind::Nutrition => "NUTRITION",
            Kind::Oxygen => "OXYGEN_SATURATION",
            Kind::Pressure => "BLOOD_PRESSURE",
            Kind::MenstruationFlow | Kind::MenstruationPeriod => "MENSTRUATION",
            Kind::OvulationTest => "OVULATION_TEST",
            Kind::CervicalMucus => "CERVICAL_MUCUS",
            Kind::BasalTemperature => "BASAL_BODY_TEMPERATURE",
            Kind::SexualActivity => "SEXUAL_ACTIVITY",
        }
    }

    /// Health Connect's permission to read this kind.
    pub fn read(self) -> String {
        format!("android.permission.health.READ_{}", self.permission_word())
    }

    /// Health Connect's permission to write this kind.
    pub fn write(self) -> String {
        format!("android.permission.health.WRITE_{}", self.permission_word())
    }
}

/// One record read (whole numbers: steps; distance mm; floors × 1000; beats a minute; weight g; body fat and blood
/// oxygen per mille; blood pressure mmHg; water mL; food energy kJ; flow 0 to 3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    /// Start (ms); a reading at a moment has `end == start`.
    pub start: i64,
    /// End (ms).
    pub end: i64,
    /// The value.
    #[serde(default)]
    pub value: Option<i64>,
    /// A second value (blood pressure's bottom number).
    #[serde(default)]
    pub value2: Option<i64>,
    /// Health Connect's number for an exercise's type or a sleep stage.
    #[serde(default)]
    pub what: Option<i32>,
    /// The app that wrote it (its package).
    #[serde(default)]
    pub source: String,
    /// The writer's own id for it (Health's own records carry Health's record id).
    #[serde(default)]
    pub client: String,
    /// Sleep stages: (start, end, Health Connect's stage number).
    #[serde(default)]
    pub stages: Vec<(i64, i64, i32)>,
}

/// Health Connect's answer to one ticket.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// What was read.
    pub records: Vec<Read>,
    /// The next page's token, when there's more.
    pub next: Option<String>,
    /// Permissions allowed (from [`granted`]).
    pub granted: Vec<String>,
    /// A problem, in words for the phone's log (no personal data).
    pub problem: Option<String>,
}

#[derive(Deserialize)]
struct Raw {
    ok: bool,
    #[serde(default)]
    records: Vec<Read>,
    #[serde(default)]
    next: Option<String>,
    #[serde(default)]
    granted: Vec<String>,
    #[serde(default)]
    problem: Option<String>,
}

impl Answer {
    /// Reads the Java's JSON (never a crash: nonsense is a problem).
    pub fn read(json: &str) -> Answer {
        match serde_json::from_str::<Raw>(json) {
            Ok(r) if r.ok => Answer {
                records: r.records,
                next: r.next.filter(|n| !n.is_empty()),
                granted: r.granted,
                problem: None,
            },
            Ok(r) => Answer {
                problem: Some(r.problem.unwrap_or_else(|| "Health Connect said no".into())),
                ..Answer::default()
            },
            Err(e) => Answer {
                problem: Some(format!("Health Connect's answer couldn't be read ({e})")),
                ..Answer::default()
            },
        }
    }
}

/// Health's workout type for Health Connect's exercise number (`walk`, `run`, `cycle`, `swim`, `strength`, `yoga`,
/// `pilates`, `other`).
pub fn exercise_kind(code: i32) -> &'static str {
    match code {
        79 | 37 => "walk",
        56 | 57 => "run",
        8 | 9 => "cycle",
        73 | 74 => "swim",
        70 | 81 => "strength",
        83 => "yoga",
        48 => "pilates",
        _ => "other",
    }
}

/// Health Connect's exercise number for Health's workout type.
pub fn exercise_code(kind: &str) -> i32 {
    match kind {
        "walk" => 79,
        "run" => 56,
        "cycle" => 8,
        "swim" => 74,
        "strength" => 70,
        "yoga" => 83,
        "pilates" => 48,
        _ => 0,
    }
}

/// A sleep stage's word (`deep`, `light`, `rem`, `awake`), or none for asleep-unknown and unknown.
pub fn stage(code: i32) -> Option<&'static str> {
    match code {
        1 | 3 | 7 => Some("awake"),
        4 => Some("light"),
        5 => Some("deep"),
        6 => Some("rem"),
        _ => None,
    }
}

/// One of the app's own records to write, as the Java takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Write {
    /// The kind's key (`hydration`, `weight`, `exercise`).
    pub kind: String,
    /// The app's own id for it (Health's record id).
    pub client: String,
    /// A version that grows with each change (the record's change time), so Health Connect keeps the newest.
    pub version: i64,
    /// Start (ms).
    pub start: i64,
    /// End (ms); equal to start for a moment.
    pub end: i64,
    /// The value (water mL, weight g).
    #[serde(default)]
    pub value: i64,
    /// An exercise's number ([`exercise_code`]).
    #[serde(default)]
    pub what: i32,
    /// An exercise's title.
    #[serde(default)]
    pub title: String,
}

/// The kinds the shell can write in this version.
pub const WRITABLE: [Kind; 3] = [Kind::Hydration, Kind::Weight, Kind::Exercise];

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JValue};

    use super::{Answer, Kind, Status, Write};
    use crate::phone::{class, Phone};

    const HC: &str = "org.plentysoftware.shell.PlentyHealthConnect";

    /// Whether Health Connect can be used.
    pub fn status(phone: &Phone) -> Status {
        phone
            .with("Health Connect couldn't be checked", |env, c| {
                let cls = class(env, c, HC)?;
                env.call_static_method(
                    &cls,
                    "status",
                    "(Landroid/content/Context;)I",
                    &[JValue::Object(c)],
                )?
                .i()
            })
            .map(Status::from_code)
            .unwrap_or(Status::Missing)
    }

    fn strings<'a>(
        env: &mut jni::JNIEnv<'a>,
        items: &[String],
    ) -> jni::errors::Result<jni::objects::JObjectArray<'a>> {
        let arr = env.new_object_array(items.len() as i32, "java/lang/String", JObject::null())?;
        for (i, s) in items.iter().enumerate() {
            let js = env.new_string(s)?;
            env.set_object_array_element(&arr, i as i32, js)?;
        }
        Ok(arr)
    }

    /// Opens Health Connect's permission screen for `permissions` (needs the app's screen).
    pub fn ask(phone: &Phone, permissions: &[String]) -> bool {
        phone
            .with_screen(
                "Health Connect's permissions couldn't be asked",
                |env, a| {
                    let cls = class(env, a, HC)?;
                    let arr = strings(env, permissions)?;
                    env.call_static_method(
                        &cls,
                        "ask",
                        "(Landroid/app/Activity;[Ljava/lang/String;)Z",
                        &[JValue::Object(a), JValue::Object(&arr)],
                    )?
                    .z()
                },
            )
            .unwrap_or(false)
    }

    fn ticket(
        phone: &Phone,
        what: &str,
        method: &str,
        sig: &str,
        args: &[String],
        times: &[i64],
    ) -> Option<i32> {
        phone
            .with(what, |env, c| {
                let cls = class(env, c, HC)?;
                let mut js = Vec::new();
                for s in args {
                    js.push(JObject::from(env.new_string(s)?));
                }
                let mut vals: Vec<JValue<'_, '_>> = vec![JValue::Object(c)];
                for j in &js {
                    vals.push(JValue::Object(j));
                }
                for t in times {
                    vals.push(JValue::Long(*t));
                }
                env.call_static_method(&cls, method, sig, &vals)?.i()
            })
            .ok()
            .filter(|t| *t > 0)
    }

    /// Starts reading what's allowed now; the answer's `granted`.
    pub fn granted(phone: &Phone) -> Option<i32> {
        ticket(
            phone,
            "Health Connect's permissions couldn't be read",
            "granted",
            "(Landroid/content/Context;)I",
            &[],
            &[],
        )
    }

    /// Starts reading `kind` between `from` and `to` (ms), from `page` (none for the first).
    pub fn read(phone: &Phone, kind: Kind, from: i64, to: i64, page: Option<&str>) -> Option<i32> {
        ticket(
            phone,
            "Health Connect couldn't be read",
            "read",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;JJ)I",
            &[kind.key().to_string(), page.unwrap_or("").to_string()],
            &[from, to],
        )
    }

    /// Starts writing the app's own records (inserted or, by their client id, updated).
    pub fn write(phone: &Phone, records: &[Write]) -> Option<i32> {
        let json = serde_json::to_string(records).ok()?;
        ticket(
            phone,
            "Health Connect couldn't be written",
            "write",
            "(Landroid/content/Context;Ljava/lang/String;)I",
            &[json],
            &[],
        )
    }

    /// Starts deleting one of the app's own records by its client id.
    pub fn delete(phone: &Phone, kind: Kind, client: &str) -> Option<i32> {
        ticket(
            phone,
            "Health Connect couldn't be changed",
            "delete",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)I",
            &[kind.key().to_string(), client.to_string()],
            &[],
        )
    }

    /// A ticket's answer once it's there (then it's forgotten); none while Health Connect is still working.
    pub fn answer(phone: &Phone, ticket: i32) -> Option<Answer> {
        phone
            .with("Health Connect's answer couldn't be read", |env, c| {
                let cls = class(env, c, HC)?;
                let s = env
                    .call_static_method(
                        &cls,
                        "answer",
                        "(I)Ljava/lang/String;",
                        &[JValue::Int(ticket)],
                    )?
                    .l()?;
                if s.is_null() {
                    return Ok(None);
                }
                let js: jni::objects::JString<'_> = s.into();
                let s: String = env.get_string(&js)?.into();
                Ok(Some(Answer::read(&s)))
            })
            .ok()
            .flatten()
    }

    /// Opens Health Connect's own settings (or its store page when it needs installing).
    pub fn open(phone: &Phone) -> bool {
        phone
            .with_screen("Health Connect couldn't be opened", |env, a| {
                let cls = class(env, a, HC)?;
                env.call_static_method(
                    &cls,
                    "open",
                    "(Landroid/app/Activity;)Z",
                    &[JValue::Object(a)],
                )?
                .z()
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "android")]
pub use android::{answer, ask, delete, granted, open, read, status, write};

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn permissions() {
        assert_eq!(
            Kind::Floors.write(),
            "android.permission.health.WRITE_FLOORS_CLIMBED"
        );
        assert_eq!(
            Kind::MenstruationPeriod.read(),
            Kind::MenstruationFlow.read()
        );
        for k in Kind::ALL {
            assert_eq!(Kind::from_key(k.key()), Some(k));
        }
        assert_eq!(Kind::from_key("x"), None);
        assert_eq!(Status::from_code(2), Status::Ready);
        assert_eq!(Status::from_code(-1), Status::Missing);
    }

    #[test]
    fn answers() {
        let a = Answer::read(
            r#"{"ok":true,"records":[{"start":1,"end":2,"what":5,"stages":[[1,2,5]]}],"next":""}"#,
        );
        assert_eq!(a.next, None);
        assert_eq!(a.records[0].stages, [(1, 2, 5)]);
        let a = Answer::read(r#"{"ok":false,"problem":"SecurityException"}"#);
        assert_eq!(a.problem.as_deref(), Some("SecurityException"));
        let a = Answer::read(r#"{"ok":true,"granted":["a"],"next":"tok"}"#);
        assert_eq!((a.granted.len(), a.next.as_deref()), (1, Some("tok")));
    }

    #[test]
    fn types_and_stages() {
        for k in [
            "walk", "run", "cycle", "swim", "strength", "yoga", "pilates", "other",
        ] {
            assert_eq!(exercise_kind(exercise_code(k)), k);
        }
        assert_eq!(stage(5), Some("deep"));
        assert_eq!(stage(2), None);
        let w = Write {
            kind: "hydration".into(),
            client: "d1.water.1".into(),
            version: 3,
            start: 1,
            end: 1,
            value: 250,
            what: 0,
            title: String::new(),
        };
        assert!(serde_json::to_string(&[w])
            .unwrap()
            .contains("\"client\":\"d1.water.1\""));
    }
}
