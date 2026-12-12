//! "Calendar closed unexpectedly" (the Kotlin `PlentyCrashNote`): when a Plenty app crashes, what went wrong (where,
//! the app's version, Android's version and the phone) is written to `plenty_crash.txt` in the app's own storage. The
//! next time the app opens it says so once and offers Copy details, to paste into a message or a GitHub issue.
//! Nothing is sent anywhere.
//!
//! ```
//! use plenty_shell::crash::{details, About};
//! let a = About { name: "Plenty Notes".into(), version: "2.0".into(), package: "org.plentysoftware.notes".into(), android: "16".into(), api: 36, maker: "Google".into(), model: "Pixel 9a".into() };
//! let d = details(&a, 1_799_000_000_000, 36_000_000, "main", "the list was empty, at src/list.rs:10");
//! assert!(d.starts_with("Plenty Notes 2.0 (org.plentysoftware.notes)\nAndroid 16 (API 36), Google Pixel 9a\nWhen: 2027-01-04 04:13:20 +1000\n"));
//! assert!(d.ends_with("+1000\nThread: main\n\nthe list was empty, at src/list.rs:10"));
//! ```

use std::path::{Path, PathBuf};

/// The file it's kept in, in the app's own folder.
pub const FILE: &str = "plenty_crash.txt";
/// At most this much of what went wrong is kept.
pub const MAX: usize = 60_000;

/// What the note says about the app and the phone (read once at start).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct About {
    /// The app's name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// Its package.
    pub package: String,
    /// Android's version (16).
    pub android: String,
    /// Android's API level.
    pub api: i32,
    /// Who made the phone.
    pub maker: String,
    /// Its model.
    pub model: String,
}

/// The date as the Kotlin writes it: `yyyy-MM-dd HH:mm:ss Z` in the phone's time (`offset` ms from UTC).
fn when(at: i64, offset: i64) -> String {
    let local = at + offset;
    let days = local.div_euclid(86_400_000);
    let secs = local.rem_euclid(86_400_000) / 1000;
    // the civil date from days since 1970 (Howard Hinnant's method)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let sign = if offset < 0 { '-' } else { '+' };
    let off = offset.abs() / 60_000;
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} {sign}{:02}{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        off / 60,
        off % 60
    )
}

/// The words that go in the file (and on the clipboard), line for line as the Kotlin's.
pub fn details(about: &About, at: i64, offset: i64, thread: &str, what: &str) -> String {
    let phone = if about
        .model
        .to_lowercase()
        .starts_with(&about.maker.to_lowercase())
    {
        about.model.clone()
    } else {
        format!("{} {}", about.maker, about.model)
            .trim()
            .to_string()
    };
    let what = if what.len() > MAX {
        let mut cut = MAX;
        while !what.is_char_boundary(cut) {
            cut -= 1;
        }
        format!("{}\n…", what.get(..cut).unwrap_or(""))
    } else {
        what.to_string()
    };
    format!(
        "{} {} ({})\nAndroid {} (API {}), {phone}\nWhen: {}\nThread: {thread}\n\n{what}",
        about.name,
        about.version,
        about.package,
        about.android,
        about.api,
        when(at, offset)
    )
}

/// Keeps what went wrong when the app panics, then lets it close as usual: `folder` is the app's own folder,
/// `offset` the phone's time-zone offset now.
pub fn install(about: About, folder: PathBuf, offset: i64) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // never get in the way of the crash itself
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic".into());
        let place = info
            .location()
            .map(|l| format!(", at {}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let trace = std::backtrace::Backtrace::force_capture();
        let text = details(
            &about,
            at,
            offset,
            &thread,
            &format!("{message}{place}\n\n{trace}"),
        );
        let tmp = folder.join(format!("{FILE}.tmp"));
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, folder.join(FILE));
        }
        before(info);
    }));
}

/// What went wrong last time, once (the file is removed), or None.
pub fn take(folder: &Path) -> Option<String> {
    let f = folder.join(FILE);
    let text = std::fs::read_to_string(&f).ok()?;
    let _ = std::fs::remove_file(&f);
    (!text.trim().is_empty()).then_some(text)
}

/// Reads what the note says about this app and phone, from Android.
#[cfg(target_os = "android")]
pub fn about(phone: &crate::phone::Phone) -> About {
    use jni::objects::{JObject, JString, JValue};
    phone
        .with("the app's details couldn't be read", |env, c| {
            let pkg = env
                .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
                .l()?;
            let pm = env
                .call_method(
                    c,
                    "getPackageManager",
                    "()Landroid/content/pm/PackageManager;",
                    &[],
                )?
                .l()?;
            let info = env
                .call_method(
                    &pm,
                    "getPackageInfo",
                    "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;",
                    &[JValue::Object(&pkg), JValue::Int(0)],
                )?
                .l()?;
            let version = env
                .get_field(&info, "versionName", "Ljava/lang/String;")?
                .l()?;
            let app = env
                .call_method(
                    c,
                    "getApplicationInfo",
                    "()Landroid/content/pm/ApplicationInfo;",
                    &[],
                )?
                .l()?;
            let label = env
                .call_method(
                    &app,
                    "loadLabel",
                    "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;",
                    &[JValue::Object(&pm)],
                )?
                .l()?;
            let label = env
                .call_method(&label, "toString", "()Ljava/lang/String;", &[])?
                .l()?;
            let release = env
                .get_static_field("android/os/Build$VERSION", "RELEASE", "Ljava/lang/String;")?
                .l()?;
            let api = env
                .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
                .i()?;
            let maker = env
                .get_static_field("android/os/Build", "MANUFACTURER", "Ljava/lang/String;")?
                .l()?;
            let model = env
                .get_static_field("android/os/Build", "MODEL", "Ljava/lang/String;")?
                .l()?;
            let mut text = |o: JObject<'_>| -> jni::errors::Result<String> {
                if o.is_null() {
                    return Ok(String::new());
                }
                let j = JString::from(o);
                let out: String = env.get_string(&j)?.into();
                Ok(out)
            };
            Ok(About {
                package: text(pkg)?,
                version: text(version)?,
                name: text(label)?,
                android: text(release)?,
                api,
                maker: text(maker)?,
                model: text(model)?,
            })
        })
        .unwrap_or_default()
}

/// Puts `text` on the clipboard, kept out of the clipboard's preview and history (Android 13 and later), as the
/// Kotlin's Copy details does. Android 13 and later show their own "Copied" note; earlier ones need the app's.
#[cfg(target_os = "android")]
pub fn copy_details(phone: &crate::phone::Phone, label: &str, text: &str) -> Result<(), String> {
    use jni::objects::JValue;
    phone.with("the details couldn't be copied", |env, c| {
        let name = env.new_string("clipboard")?;
        let cm = env
            .call_method(
                c,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let (l, t) = (env.new_string(label)?, env.new_string(text)?);
        let clip = env
            .call_static_method(
                "android/content/ClipData",
                "newPlainText",
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                &[JValue::Object(&l), JValue::Object(&t)],
            )?
            .l()?;
        let desc = env
            .call_method(
                &clip,
                "getDescription",
                "()Landroid/content/ClipDescription;",
                &[],
            )?
            .l()?;
        let extras = env.new_object("android/os/PersistableBundle", "()V", &[])?;
        let key = env.new_string("android.content.extra.IS_SENSITIVE")?;
        env.call_method(
            &extras,
            "putBoolean",
            "(Ljava/lang/String;Z)V",
            &[JValue::Object(&key), JValue::Bool(1)],
        )?;
        env.call_method(
            &desc,
            "setExtras",
            "(Landroid/os/PersistableBundle;)V",
            &[JValue::Object(&extras)],
        )?;
        env.call_method(
            &cm,
            "setPrimaryClip",
            "(Landroid/content/ClipData;)V",
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    })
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

    #[test]
    fn dates_and_the_phone_as_the_kotlin() {
        assert_eq!(when(0, 0), "1970-01-01 00:00:00 +0000");
        assert_eq!(
            when(951_782_400_000, -5 * 3_600_000),
            "2000-02-28 19:00:00 -0500"
        );
        assert_eq!(when(1_709_164_800_000, 0), "2024-02-29 00:00:00 +0000");
        let a = About {
            maker: "Google".into(),
            model: "Google Pixel".into(),
            ..About::default()
        };
        assert!(details(&a, 0, 0, "t", "x").contains(", Google Pixel\n"));
        let long = "é".repeat(MAX);
        assert!(details(&About::default(), 0, 0, "t", &long).ends_with("\n…"));
    }

    #[test]
    fn taken_once() {
        let dir = tempfile_dir();
        std::fs::write(dir.join(FILE), "it broke").unwrap();
        assert_eq!(take(&dir).as_deref(), Some("it broke"));
        assert_eq!(take(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("plenty-crash-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d
    }
}
