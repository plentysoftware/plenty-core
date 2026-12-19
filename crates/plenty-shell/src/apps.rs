//! Other apps (Plenty Core 0.33.0): opening another app by its package (Plenty Weather's Open Plenty Maps), with its
//! F-Droid page when it isn't installed; and reading what another Plenty app answered a pick-for-result
//! ([`crate::files::Pick::Family`]: Plenty Clock's "Wake up to Plenty Music").
//!
//! The choosing (which page, what an answer says) is plain Rust; opening is Android's.

use std::collections::BTreeMap;

/// The F-Droid apps that show a package's page in the repos the person added (`market://details?id=…`), the main one
/// first. Only these get the link: another store's "market" page wouldn't have a Plenty app.
pub const FDROID_CLIENTS: [&str; 2] = ["org.fdroid.fdroid", "org.fdroid.basic"];

/// Where a Plenty app's page is on the web when F-Droid isn't on the phone: plentysoftware.org's app page, which has
/// the Plenty Apps F-Droid repo's link and the GitHub release.
pub const APPS_PAGE: &str = "https://plentysoftware.org/apps/";

/// What [`open`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// The app itself opened.
    App,
    /// It isn't installed: its page opened in F-Droid.
    Fdroid,
    /// It isn't installed and F-Droid isn't either: its web page opened.
    Web,
}

/// The F-Droid link for a package (the F-Droid app shows it from the repos the person added).
///
/// ```
/// assert_eq!(plenty_shell::apps::fdroid_link("org.plentysoftware.maps"), "market://details?id=org.plentysoftware.maps");
/// ```
pub fn fdroid_link(package: &str) -> String {
    format!("market://details?id={}", package.trim())
}

/// The web page for a Plenty app's package on plentysoftware.org (its name there), or the apps' page for one it
/// doesn't know. A debug build (`.debug`) is the same app.
///
/// ```
/// use plenty_shell::apps::web_page;
/// assert_eq!(web_page("org.plentysoftware.maps"), "https://plentysoftware.org/apps/maps/");
/// assert_eq!(web_page("org.plentysoftware.pricetracker"), "https://plentysoftware.org/apps/price-tracker/");
/// assert_eq!(web_page("org.plentysoftware.todo.debug"), "https://plentysoftware.org/apps/to-do/");
/// assert_eq!(web_page("com.example.other"), "https://plentysoftware.org/apps/");
/// ```
pub fn web_page(package: &str) -> String {
    let p = package.trim();
    let p = p.strip_suffix(".debug").unwrap_or(p);
    let Some(name) = p.strip_prefix("org.plentysoftware.") else {
        return APPS_PAGE.into();
    };
    let slug = match name {
        "todo" => "to-do",
        "recorder" => "voice-recorder",
        "pricetracker" => "price-tracker",
        "codescanner" => "code-scanner",
        "littlejoey" => "little-joey",
        n if !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase()) => n,
        _ => return APPS_PAGE.into(),
    };
    format!("{APPS_PAGE}{slug}/")
}

/// What another Plenty app handed back to a [`crate::files::Pick::Family`]: its extras, by name, as text. None when
/// it said no (or backed out).
///
/// ```
/// use plenty_shell::apps::answer;
/// let a = answer(Some(r#"{"play":"playlist:k1","name":"Morning"}"#)).unwrap();
/// assert_eq!(a.get("play").map(String::as_str), Some("playlist:k1"));
/// assert_eq!(a.get("name").map(String::as_str), Some("Morning"));
/// assert!(answer(None).is_none());
/// assert!(answer(Some("not json")).is_none());
/// ```
pub fn answer(answer: Option<&str>) -> Option<BTreeMap<String, String>> {
    let v: serde_json::Value = serde_json::from_str(answer?).ok()?;
    let o = v.as_object()?;
    Some(
        o.iter()
            .map(|(k, v)| {
                let text = match v {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                (k.clone(), text)
            })
            .collect(),
    )
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JValue};
    use jni::JNIEnv;

    use super::{fdroid_link, web_page, Opened, FDROID_CLIENTS};
    use crate::phone::Phone;

    fn package_manager<'a>(
        env: &mut JNIEnv<'a>,
        c: &JObject<'_>,
    ) -> jni::errors::Result<JObject<'a>> {
        env.call_method(
            c,
            "getPackageManager",
            "()Landroid/content/pm/PackageManager;",
            &[],
        )?
        .l()
    }

    /// Whether `package` is installed and has a screen to open (needs it in the shell's `<queries>`: every Plenty
    /// app and F-Droid are).
    pub fn installed(phone: &Phone, package: &str) -> bool {
        phone
            .with("the app couldn't be looked for", |env, c| {
                let pm = package_manager(env, c)?;
                let p = env.new_string(package)?;
                let i = env
                    .call_method(
                        &pm,
                        "getLaunchIntentForPackage",
                        "(Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&p)],
                    )?
                    .l()?;
                Ok(!i.is_null())
            })
            .unwrap_or(false)
    }

    /// Whether `package` has a screen for `action` (a [`crate::files::Pick::Family`] it can answer).
    pub fn can_answer(phone: &Phone, package: &str, action: &str) -> bool {
        phone
            .with("the app couldn't be looked for", |env, c| {
                let a = env.new_string(action)?;
                let i = env.new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&a)],
                )?;
                let p = env.new_string(package)?;
                env.call_method(
                    &i,
                    "setPackage",
                    "(Ljava/lang/String;)Landroid/content/Intent;",
                    &[JValue::Object(&p)],
                )?;
                let pm = package_manager(env, c)?;
                let r = env
                    .call_method(
                        &i,
                        "resolveActivity",
                        "(Landroid/content/pm/PackageManager;)Landroid/content/ComponentName;",
                        &[JValue::Object(&pm)],
                    )?
                    .l()?;
                Ok(!r.is_null())
            })
            .unwrap_or(false)
    }

    /// Opens `link` (in `package` when given), from the app with a new task.
    fn start(phone: &Phone, link: &str, package: Option<&str>) -> Result<(), String> {
        phone.with("it couldn't be opened", |env, c| {
            let s = env.new_string(link)?;
            let uri = env
                .call_static_method(
                    "android/net/Uri",
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&s)],
                )?
                .l()?;
            let view = env.new_string("android.intent.action.VIEW")?;
            let i = env.new_object(
                "android/content/Intent",
                "(Ljava/lang/String;Landroid/net/Uri;)V",
                &[JValue::Object(&view), JValue::Object(&uri)],
            )?;
            if let Some(p) = package {
                let p = env.new_string(p)?;
                env.call_method(
                    &i,
                    "setPackage",
                    "(Ljava/lang/String;)Landroid/content/Intent;",
                    &[JValue::Object(&p)],
                )?;
            }
            // FLAG_ACTIVITY_NEW_TASK: started from the app's context
            env.call_method(
                &i,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(0x1000_0000)],
            )?;
            env.call_method(
                c,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&i)],
            )?;
            Ok(())
        })
    }

    /// Opens another app by its package (Plenty Weather's Open Plenty Maps), at `place` when given (its
    /// `plenty_open`, as a widget's or a notification's tap). When it isn't installed: its page in F-Droid, or, without
    /// F-Droid, its page on plentysoftware.org. An error only when nothing could open.
    pub fn open(phone: &Phone, package: &str, place: Option<&str>) -> Result<Opened, String> {
        if installed(phone, package) {
            phone.with("the app couldn't be opened", |env, c| {
                let pm = package_manager(env, c)?;
                let p = env.new_string(package)?;
                let i = env
                    .call_method(
                        &pm,
                        "getLaunchIntentForPackage",
                        "(Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&p)],
                    )?
                    .l()?;
                if i.is_null() {
                    return Err(jni::errors::Error::NullPtr("getLaunchIntentForPackage"));
                }
                if let Some(place) = place {
                    let k = env.new_string("plenty_open")?;
                    let v = env.new_string(place)?;
                    env.call_method(
                        &i,
                        "putExtra",
                        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&k), JValue::Object(&v)],
                    )?;
                }
                env.call_method(
                    &i,
                    "addFlags",
                    "(I)Landroid/content/Intent;",
                    &[JValue::Int(0x1000_0000)],
                )?;
                env.call_method(
                    c,
                    "startActivity",
                    "(Landroid/content/Intent;)V",
                    &[JValue::Object(&i)],
                )?;
                Ok(())
            })?;
            return Ok(Opened::App);
        }
        for client in FDROID_CLIENTS {
            if installed(phone, client) && start(phone, &fdroid_link(package), Some(client)).is_ok()
            {
                return Ok(Opened::Fdroid);
            }
        }
        start(phone, &web_page(package), None).map(|()| Opened::Web)
    }
}

#[cfg(target_os = "android")]
pub use android::{can_answer, installed, open};

#[cfg(test)]
mod tests {
    use super::{web_page, APPS_PAGE};
    use plenty_sync::family::FAMILY;

    #[test]
    fn every_family_app_has_its_web_page() {
        for a in FAMILY {
            assert_eq!(
                web_page(a.package),
                format!("{APPS_PAGE}{}/", a.slug),
                "{}",
                a.package
            );
        }
    }

    #[test]
    fn the_manifest_lists_the_family_as_family_toml_says() {
        let manifest = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("android/src/main/AndroidManifest.xml"),
        )
        .unwrap_or_default();
        let block = manifest
            .split_once("family.toml's apps: written by tools/family.py")
            .and_then(|(_, rest)| rest.split_once("end of family.toml's apps"))
            .map(|(block, _)| block)
            .unwrap_or_default();
        let listed: Vec<&str> = block
            .split("<package android:name=\"")
            .skip(1)
            .filter_map(|p| p.split_once('"').map(|(name, _)| name))
            .collect();
        let want: Vec<String> = FAMILY
            .iter()
            .flat_map(|a| [a.package.to_string(), format!("{}.debug", a.package)])
            .collect();
        assert_eq!(listed, want, "run tools/family.py");
    }
}
