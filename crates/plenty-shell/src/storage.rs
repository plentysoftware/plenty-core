//! The phone's storage for a file manager (branch `files-core`, Plenty Files handover §10): whether All files access
//! is allowed and Android's page to allow it, the storage places mounted now ([`places`], read by [`read_places`]),
//! telling Android's media index a file changed ([`scan`]), Android's storage, default-app and "Clear temporary app
//! files" pages ([`open_page`]), installing an APK, and opening or sharing any file on the phone with another app.
//! The shell's small `PlentyStorage` asks Android; deciding what each place is and what to show is plain Rust,
//! tested on the computer.
//!
//! Opening or sharing a file goes through the shell's `PlentyFiles` provider: an app that hands out files from the
//! phone's storage gives its own `res/xml/plenty_file_paths.xml` with an `external-path` (and the cache's `plenty`
//! folder), which takes the place of the shell's.

use serde_json::Value;

/// What a storage place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceKind {
    /// The phone's own storage.
    Phone,
    /// An SD card.
    SdCard,
    /// A USB drive.
    Usb,
}

/// A storage place mounted now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// What it is.
    pub kind: PlaceKind,
    /// Android's own name for it ("SanDisk USB drive"), empty when it has none.
    pub description: String,
    /// Where its files are ("/storage/emulated/0").
    pub path: String,
    /// Android's media index's name for it ("external_primary", or the card's id).
    pub volume: String,
    /// Its size in bytes.
    pub total: u64,
    /// Free space in bytes.
    pub free: u64,
    /// Read only (mounted that way).
    pub read_only: bool,
}

impl Place {
    /// Space used, in bytes.
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
}

/// USB drives and SD cards look the same to apps; Android's own description usually says which ("SanDisk USB drive",
/// "SD card"). As Plenty Files 0.20.4 (`Places.isUsb`): "usb", "otg", or "drive" without "sd" is a USB drive.
pub fn is_usb(description: &str, path: &str) -> bool {
    let d = description.to_lowercase();
    if d.is_empty() {
        return false;
    }
    if d.contains("usb") || d.contains("otg") || (d.contains("drive") && !d.contains("sd")) {
        return true;
    }
    path.to_lowercase().contains("usb")
}

/// The places in `PlentyStorage.places`' JSON: mounted ones only, this phone first, then SD cards, then USB drives.
/// Anything not readable is left out; a list without this phone gets none added (the app falls back).
pub fn read_places(json: &str) -> Vec<Place> {
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let mut out: Vec<Place> = list
        .iter()
        .filter_map(|v| {
            let state = v.get("state")?.as_str()?;
            if state != "mounted" && state != "mounted_ro" {
                return None;
            }
            let path = v.get("path")?.as_str()?.to_string();
            if path.is_empty() {
                return None;
            }
            let primary = v.get("primary").and_then(Value::as_bool).unwrap_or(false);
            let description = v
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let volume = v
                .get("volume")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if !primary && volume.is_empty() {
                return None;
            }
            let kind = if primary {
                PlaceKind::Phone
            } else if is_usb(&description, &path) {
                PlaceKind::Usb
            } else {
                PlaceKind::SdCard
            };
            Some(Place {
                kind,
                description,
                path,
                volume,
                total: v.get("total").and_then(Value::as_u64).unwrap_or(0),
                free: v.get("free").and_then(Value::as_u64).unwrap_or(0),
                read_only: state == "mounted_ro",
            })
        })
        .collect();
    out.sort_by_key(|p| match p.kind {
        PlaceKind::Phone => 0,
        PlaceKind::SdCard => 1,
        PlaceKind::Usb => 2,
    });
    out
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JValue};

    use crate::phone::{class, Phone};

    const STORAGE: &str = "org.plentysoftware.shell.PlentyStorage";

    /// Whether the app may read and change every file (All files access on Android 11 and newer).
    pub fn all_files_allowed(phone: &Phone) -> bool {
        phone
            .with("storage access couldn't be checked", |env, c| {
                let cls = class(env, c, STORAGE)?;
                env.call_static_method(
                    &cls,
                    "allFilesAllowed",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Opens Android's page to allow All files access (asks, before Android 11).
    pub fn ask_all_files(phone: &Phone) -> bool {
        phone
            .with_screen("Android's page couldn't be opened", |env, a| {
                let cls = class(env, a, STORAGE)?;
                env.call_static_method(
                    &cls,
                    "askAllFiles",
                    "(Landroid/app/Activity;)Z",
                    &[JValue::Object(a)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// The storage places mounted now (this phone first).
    pub fn places(phone: &Phone) -> Vec<super::Place> {
        let json = phone
            .with("the storage couldn't be listed", |env, c| {
                let cls = class(env, c, STORAGE)?;
                let got = env
                    .call_static_method(
                        &cls,
                        "places",
                        "(Landroid/content/Context;)Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                let s: String = env.get_string(&jni::objects::JString::from(got))?.into();
                Ok(s)
            })
            .unwrap_or_default();
        super::read_places(&json)
    }

    fn strings<'a>(
        env: &mut jni::JNIEnv<'a>,
        list: &[String],
    ) -> jni::errors::Result<jni::objects::JObjectArray<'a>> {
        let arr = env.new_object_array(list.len() as i32, "java/lang/String", JObject::null())?;
        for (i, p) in list.iter().enumerate() {
            let s = env.new_string(p)?;
            env.set_object_array_element(&arr, i as i32, s)?;
        }
        Ok(arr)
    }

    /// Tells Android's media index these files changed or went.
    pub fn scan(phone: &Phone, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let _ = phone.with("the media index couldn't be told", |env, c| {
            let cls = class(env, c, STORAGE)?;
            let arr = strings(env, paths)?;
            env.call_static_method(
                &cls,
                "scan",
                "(Landroid/content/Context;[Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&arr)],
            )?;
            Ok(())
        });
    }

    /// Opens one of Android's pages: "storage" (Eject safely), "defaults" (default apps) or "clear_cache" (Clear
    /// temporary app files, Android 11 and newer). False when this phone can't.
    pub fn open_page(phone: &Phone, page: &str) -> bool {
        phone
            .with_screen("Android's page couldn't be opened", |env, a| {
                let cls = class(env, a, STORAGE)?;
                let p = env.new_string(page)?;
                env.call_static_method(
                    &cls,
                    "openPage",
                    "(Landroid/app/Activity;Ljava/lang/String;)Z",
                    &[JValue::Object(a), JValue::Object(&p)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Opens a file on the phone in another app (`edit`: to change it; `choose`: always Android's chooser).
    pub fn open(phone: &Phone, path: &str, mime: &str, edit: bool, choose: bool) -> bool {
        phone
            .with_screen("No app on this phone opens that file", |env, a| {
                let cls = class(env, a, STORAGE)?;
                let (p, m) = (env.new_string(path)?, env.new_string(mime)?);
                env.call_static_method(
                    &cls,
                    "open",
                    "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;ZZ)Z",
                    &[
                        JValue::Object(a),
                        JValue::Object(&p),
                        JValue::Object(&m),
                        JValue::Bool(u8::from(edit)),
                        JValue::Bool(u8::from(choose)),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Installs an APK from the phone (Android asks first).
    pub fn install(phone: &Phone, path: &str) -> bool {
        phone
            .with_screen("The app couldn't be installed", |env, a| {
                let cls = class(env, a, STORAGE)?;
                let p = env.new_string(path)?;
                env.call_static_method(
                    &cls,
                    "install",
                    "(Landroid/app/Activity;Ljava/lang/String;)Z",
                    &[JValue::Object(a), JValue::Object(&p)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Shares files on the phone through Android's share sheet, read from where they are.
    pub fn share(phone: &Phone, paths: &[String], mime: &str) -> bool {
        phone
            .with_screen("Those couldn't be shared", |env, a| {
                let cls = class(env, a, STORAGE)?;
                let arr = strings(env, paths)?;
                let m = env.new_string(mime)?;
                env.call_static_method(
                    &cls,
                    "share",
                    "(Landroid/app/Activity;[Ljava/lang/String;Ljava/lang/String;)Z",
                    &[JValue::Object(a), JValue::Object(&arr), JValue::Object(&m)],
                )?
                .z()
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "android")]
pub use android::{
    all_files_allowed, ask_all_files, install, open, open_page, places, scan, share,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_read_and_ordered() {
        let json = r#"[
          {"primary":false,"description":"SanDisk USB drive","path":"/storage/1234-ABCD","volume":"1234-abcd","total":64,"free":32,"state":"mounted"},
          {"primary":false,"description":"SD card","path":"/storage/9876-0000","volume":"9876-0000","total":128,"free":100,"state":"mounted_ro"},
          {"primary":true,"description":"Internal shared storage","path":"/storage/emulated/0","volume":"external_primary","total":100,"free":40,"state":"mounted"},
          {"primary":false,"description":"SD card","path":"/storage/gone","volume":"gone","total":1,"free":1,"state":"unmounted"},
          {"primary":false,"description":"x","path":"/storage/noid","volume":"","total":1,"free":1,"state":"mounted"}
        ]"#;
        let p = read_places(json);
        let kinds: Vec<PlaceKind> = p.iter().map(|x| x.kind).collect();
        assert_eq!(kinds, [PlaceKind::Phone, PlaceKind::SdCard, PlaceKind::Usb]);
        assert_eq!(p.first().map(Place::used), Some(60));
        assert_eq!(p.get(1).map(|x| x.read_only), Some(true));
        assert!(read_places("not json").is_empty());
    }

    #[test]
    fn usb_or_card_as_0_20_4() {
        assert!(is_usb("Kingston OTG", ""));
        assert!(is_usb("Flash drive", ""));
        assert!(!is_usb("SD card", ""));
        assert!(!is_usb("SD drive", ""));
        assert!(is_usb("Card", "/mnt/media_rw/usb1"));
        assert!(!is_usb("", "/usb"));
    }
}
