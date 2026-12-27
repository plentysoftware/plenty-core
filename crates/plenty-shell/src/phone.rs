//! The phone: Android's Java machine and the app's context, which every system call goes through. Made from the open
//! app (`Phone::from_app`), or by the shell for background work, when there's no screen.

use std::path::PathBuf;

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};

/// The phone, for the shell's system calls.
pub struct Phone {
    vm: JavaVM,
    context: GlobalRef,
    // the open app: its current screen is asked for each time (a screen can close and be replaced while it runs).
    // Android can also start the app's screen again in the same process, with a new app handle: [`Phone::kept`]
    // swaps it in, so a phone kept for the process never talks to a closed screen (0.12.0).
    app: std::sync::RwLock<Option<android_activity::AndroidApp>>,
}

/// The phone kept for the whole process, so answers that come later (a picker's, a background job's) can reach it.
static KEPT: std::sync::OnceLock<Phone> = std::sync::OnceLock::new();

/// The phone `Phone::kept` keeps, once it has been made.
pub(crate) fn kept_phone() -> Option<&'static Phone> {
    KEPT.get()
}

pub(crate) fn fail(what: &str, e: impl std::fmt::Display) -> String {
    format!("{what} ({e})")
}

impl Phone {
    /// From the open app: its context, and its screen for what needs one (asking a permission).
    pub fn from_app(app: &android_activity::AndroidApp) -> Result<Phone, String> {
        let f = |e: jni::errors::Error| fail("the phone's system couldn't be reached", e);
        // SAFETY (reviewed, docs/SHELL.md "The Java machine"): the process's JavaVM pointer, valid for its life.
        #[allow(unsafe_code)]
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(f)?;
        let context = {
            let mut env = vm.attach_current_thread().map_err(f)?;
            // SAFETY (reviewed, docs/SHELL.md "The activity"): android-activity's activity object, a global reference
            // valid while the app runs; only read, to take references of our own (a `JObject` never deletes it).
            #[allow(unsafe_code)]
            let raw = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let ctx = env
                .call_method(
                    &raw,
                    "getApplicationContext",
                    "()Landroid/content/Context;",
                    &[],
                )
                .and_then(|v| v.l());
            let ctx = match ctx {
                Ok(c) => c,
                Err(e) => {
                    let _ = env.exception_clear();
                    return Err(f(e));
                }
            };
            env.new_global_ref(&ctx).map_err(f)?
        };
        let phone = Phone {
            vm,
            context,
            app: std::sync::RwLock::new(Some(app.clone())),
        };
        // the app's package for the shared Settings pages, which hide the rows it has no use for (Plenty Core 0.34.3)
        if let Some(p) = package(&phone) {
            plenty_ui::settings::set_package(&p);
        }
        Ok(phone)
    }

    /// Another handle to this phone without its screen, for something kept apart from it (Other ways to sync's
    /// Keystore sealer): the same Java machine and the app's context.
    pub fn without_screen(&self) -> Result<Phone, String> {
        // SAFETY (reviewed, docs/SHELL.md "The Java machine"): the process's JavaVM pointer, valid for its life.
        #[allow(unsafe_code)]
        let vm = unsafe { JavaVM::from_raw(self.vm.get_java_vm_pointer()) }
            .map_err(|e| fail("the phone's system couldn't be reached", e))?;
        Ok(Phone {
            vm,
            context: self.context.clone(),
            app: std::sync::RwLock::new(None),
        })
    }

    /// The phone kept for this process, made from the open app the first time and given the newest app handle every
    /// time after (Android starts the app's screen again in the same process, for example after the app was closed
    /// from Recents but its process kept). Call this at the top of `android_main`, each time it runs, instead of
    /// keeping a phone of your own.
    pub fn kept(app: &android_activity::AndroidApp) -> Result<&'static Phone, String> {
        // App lock's Lock again after follows Android's Stop and Start (Plenty Core 0.34.8): set here, where every
        // app's android_main starts, so none can miss it
        plenty_ui::lock::set_away_source(crate::screen::away);
        // and asks for the phone's own unlock where there is one (Plenty Core 0.35.0, SEC-04)
        crate::biometric::wire_app_lock();
        // a server's home or away address follows the phone's connection (Plenty Core 0.34.9)
        plenty_sync::addresses::set_network_source(crate::screen::network_kind);
        if let Some(p) = KEPT.get() {
            p.use_app(app);
            crate::screen::count_away(p);
            return Ok(p);
        }
        let made = Phone::from_app(app)?;
        let p = KEPT.get_or_init(|| made);
        p.use_app(app);
        crate::screen::count_away(p);
        Ok(p)
    }

    /// Use this app handle (the newest screen) from now on.
    pub fn use_app(&self, app: &android_activity::AndroidApp) {
        if let Ok(mut a) = self.app.write() {
            *a = Some(app.clone());
        }
    }

    /// From a context Android handed the shell (background work).
    pub(crate) fn from_context(
        env: &mut JNIEnv<'_>,
        context: &JObject<'_>,
    ) -> jni::errors::Result<Phone> {
        Ok(Phone {
            vm: env.get_java_vm()?,
            context: env.new_global_ref(context)?,
            app: std::sync::RwLock::new(None),
        })
    }

    /// The app's own folder (Android's `filesDir`).
    pub fn files(&self) -> Option<PathBuf> {
        self.dir("getFilesDir")
    }

    /// The app's no-backup folder (Android's `noBackupFilesDir`): kept until the app is uninstalled, never in a backup.
    pub fn no_backup(&self) -> Option<PathBuf> {
        self.dir("getNoBackupFilesDir")
    }

    /// The app's cache folder (Android's `cacheDir`): Android may clear it when space runs low.
    pub fn cache(&self) -> Option<PathBuf> {
        self.dir("getCacheDir")
    }

    fn dir(&self, getter: &str) -> Option<PathBuf> {
        self.with("the app's folder couldn't be found", |env, c| {
            let dir = env.call_method(c, getter, "()Ljava/io/File;", &[])?.l()?;
            let path: JString = env
                .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
                .l()?
                .into();
            let s: String = env.get_string(&path)?.into();
            Ok(PathBuf::from(s))
        })
        .ok()
    }

    /// A line in the phone's log, tagged `plenty`. Ids and counts only: never anything personal (rule 7).
    pub fn log(&self, line: &str) {
        let _ = self.with("the log couldn't be written", |env, _| {
            let (tag, msg) = (env.new_string("plenty")?, env.new_string(line)?);
            env.call_static_method(
                "android/util/Log",
                "i",
                "(Ljava/lang/String;Ljava/lang/String;)I",
                &[JValue::Object(&tag), JValue::Object(&msg)],
            )?;
            Ok(())
        });
    }

    /// Runs `f` with the app's context on this thread, turning any Java exception into an error (and describing it,
    /// a class or method name and nothing personal, to the phone's log).
    ///
    /// Each call runs in its own local frame (Plenty Core 0.34.0, from Camera's phone check): on a thread that stays
    /// attached, such as the screen's, the local references `f` makes were never freed, so a call made for every
    /// frame of a live picture grew Java's local reference table without end. The frame is popped after any
    /// exception is cleared. `R` can't hold a local reference (it outlives the frame); a Java object that has to
    /// outlive the call is kept as a `GlobalRef`.
    pub(crate) fn with<R>(
        &self,
        what: &str,
        f: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<R>,
    ) -> Result<R, String> {
        let mut env = self.vm.attach_current_thread().map_err(|e| fail(what, e))?;
        let context = self.context.as_obj();
        let out = env.with_local_frame(16, |env| -> jni::errors::Result<jni::errors::Result<R>> {
            let out = f(env, context);
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            Ok(out)
        });
        out.and_then(|o| o).map_err(|e| fail(what, e))
    }

    /// The same, with the app's screen; an error when it isn't open.
    pub(crate) fn with_screen<R>(
        &self,
        what: &str,
        f: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<R>,
    ) -> Result<R, String> {
        let Some(app) = self.app.read().ok().and_then(|a| a.clone()) else {
            return Err(fail(what, "the app isn't open"));
        };
        let ptr = app.activity_as_ptr();
        if ptr.is_null() {
            return Err(fail(what, "the app isn't open"));
        }
        // SAFETY (reviewed, docs/SHELL.md "The activity"): android-activity's current activity object, a global
        // reference valid while that screen is open; only read here (a `JObject` never deletes it).
        #[allow(unsafe_code)]
        let a = unsafe { JObject::from_raw(ptr.cast()) };
        self.with(what, |env, _| f(env, &a))
    }
}

/// The phone's Android version (`Build.VERSION.SDK_INT`): 26 is Android 8.0, the oldest the Plenty apps run on.
pub fn sdk(phone: &Phone) -> i32 {
    phone
        .with("the Android version couldn't be read", |env, _| {
            env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
                .i()
        })
        .unwrap_or(26)
}

/// Time since the phone started, sleep included (`SystemClock.elapsedRealtime`), in ms; 0 when Android won't say.
/// Apps can't read `/proc/uptime`; the Kotlin apps kept some running times in this clock (Clock's stopwatch).
pub fn since_boot_ms(phone: &Phone) -> i64 {
    phone
        .with(
            "the time since the phone started couldn't be read",
            |env, _| {
                env.call_static_method("android/os/SystemClock", "elapsedRealtime", "()J", &[])?
                    .j()
            },
        )
        .unwrap_or(0)
}

/// This phone's group for Plenty Connect (the Kotlin `Connect.group`): Android's ID for this signing key, hashed, the
/// same for every Plenty app on the phone. None when Android won't say.
pub fn group(phone: &Phone) -> Option<String> {
    phone
        .with("the phone's ID couldn't be read", |env, c| {
            let cr = env
                .call_method(
                    c,
                    "getContentResolver",
                    "()Landroid/content/ContentResolver;",
                    &[],
                )?
                .l()?;
            let name = env.new_string("android_id")?;
            let id = env
                .call_static_method(
                    "android/provider/Settings$Secure",
                    "getString",
                    "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;",
                    &[(&cr).into(), (&name).into()],
                )?
                .l()?;
            if id.is_null() {
                return Ok(None);
            }
            let s: String = env.get_string(&jni::objects::JString::from(id))?.into();
            Ok(plenty_sync::identity::group_for(&s))
        })
        .ok()
        .flatten()
}

/// Android's ID for this app's signing key on this phone (`Settings.Secure.ANDROID_ID`), as it is: the same for a
/// rewritten app with the same key, so a server that names devices by it (Plenty Music's Jellyfin device id,
/// `plenty-music-<id>`) sees the same device after the update. None when Android won't say.
pub fn android_id(phone: &Phone) -> Option<String> {
    phone
        .with("the phone's ID couldn't be read", |env, c| {
            let cr = env
                .call_method(
                    c,
                    "getContentResolver",
                    "()Landroid/content/ContentResolver;",
                    &[],
                )?
                .l()?;
            let name = env.new_string("android_id")?;
            let id = env
                .call_static_method(
                    "android/provider/Settings$Secure",
                    "getString",
                    "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;",
                    &[(&cr).into(), (&name).into()],
                )?
                .l()?;
            if id.is_null() {
                return Ok(None);
            }
            let s: String = env.get_string(&jni::objects::JString::from(id))?.into();
            Ok(Some(s).filter(|s| !s.is_empty()))
        })
        .ok()
        .flatten()
}

/// Whether the phone shows times on the 24-hour clock (Android's own setting, `DateFormat.is24HourFormat`), for
/// times an app shows as the phone does (Plenty Connect's warranty reminder hour).
pub fn uses_24_hour(phone: &Phone) -> bool {
    phone
        .with("the clock setting couldn't be read", |env, c| {
            env.call_static_method(
                "android/text/format/DateFormat",
                "is24HourFormat",
                "(Landroid/content/Context;)Z",
                &[c.into()],
            )?
            .z()
        })
        .unwrap_or(true)
}

/// The first day of the week as the phone's own calendar says (1 = Sunday .. 7 = Saturday): for the phone's language
/// and region (`country` None, the Kotlin `PlentyRegion.defaultFirstDay` while the region is the phone's, which also
/// follows Android's own "First day of week" choice), or for the phone's language in a chosen region (the Kotlin
/// `PlentyFormatDefaults`). None when it can't be read.
pub fn first_day(phone: &Phone, country: Option<&str>) -> Option<i32> {
    phone
        .with("the first day of the week couldn't be read", |env, _| {
            let mut locale = env
                .call_static_method(
                    "java/util/Locale",
                    "getDefault",
                    "()Ljava/util/Locale;",
                    &[],
                )?
                .l()?;
            if let Some(cc) = country {
                let lang = env
                    .call_method(&locale, "getLanguage", "()Ljava/lang/String;", &[])?
                    .l()?;
                let b = env.new_object("java/util/Locale$Builder", "()V", &[])?;
                let b = env
                    .call_method(
                        &b,
                        "setLanguage",
                        "(Ljava/lang/String;)Ljava/util/Locale$Builder;",
                        &[JValue::Object(&lang)],
                    )?
                    .l()?;
                let r = env.new_string(cc)?;
                let b = env
                    .call_method(
                        &b,
                        "setRegion",
                        "(Ljava/lang/String;)Ljava/util/Locale$Builder;",
                        &[JValue::Object(&r)],
                    )?
                    .l()?;
                locale = env
                    .call_method(&b, "build", "()Ljava/util/Locale;", &[])?
                    .l()?;
            }
            let cal = env
                .call_static_method(
                    "java/util/Calendar",
                    "getInstance",
                    "(Ljava/util/Locale;)Ljava/util/Calendar;",
                    &[JValue::Object(&locale)],
                )?
                .l()?;
            env.call_method(&cal, "getFirstDayOfWeek", "()I", &[])?.i()
        })
        .ok()
        .filter(|d| (1..=7).contains(d))
}

/// What the server calls this phone until it's renamed there (the Kotlin `Connect.deviceName`): Android's maker and
/// model ("Google Pixel 9a").
pub fn device_name(phone: &Phone) -> String {
    let read = |field: &str| -> Option<String> {
        phone
            .with("the phone's model couldn't be read", |env, _| {
                let v = env
                    .get_static_field("android/os/Build", field, "Ljava/lang/String;")?
                    .l()?;
                if v.is_null() {
                    return Ok(None);
                }
                let s: String = env.get_string(&jni::objects::JString::from(v))?.into();
                Ok(Some(s))
            })
            .ok()
            .flatten()
    };
    plenty_sync::identity::device_name(read("MODEL").as_deref(), read("MANUFACTURER").as_deref())
}

/// Which install of the app this is (the Kotlin `Connect.install`): made once and kept in the no-backup folder under
/// the Kotlin app's file name, so an app that replaces a Kotlin one keeps its install, and a reinstall from a backup
/// is a new one.
pub fn install(phone: &Phone) -> String {
    let file = phone
        .no_backup()
        .map(|d| d.join(plenty_sync::identity::INSTALL_FILE));
    if let Some(id) = file
        .as_ref()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| plenty_sync::identity::saved_install(&t))
    {
        return id;
    }
    let id = plenty_sync::identity::new_install();
    if let Some(f) = file {
        let _ = std::fs::write(f, &id);
    }
    id
}

/// The app's package name (`org.plentysoftware.calculator`, `.debug` on a test build): Move's offers name it, as the
/// Kotlin's do, so the other phone can say when a code is for another app.
pub fn package(phone: &Phone) -> Option<String> {
    phone
        .with("the app's name couldn't be read", |env, c| {
            let p = env
                .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
                .l()?;
            let s: String = env.get_string(&jni::objects::JString::from(p))?.into();
            Ok(s)
        })
        .ok()
}

/// The phone's region as two capital letters ("AU"), from its language setting (`Locale.getDefault().getCountry()`),
/// for Format's defaults; None when the phone's language has no region.
pub fn country(phone: &Phone) -> Option<String> {
    phone
        .with("the phone's region couldn't be read", |env, _| {
            let locale = env
                .call_static_method(
                    "java/util/Locale",
                    "getDefault",
                    "()Ljava/util/Locale;",
                    &[],
                )?
                .l()?;
            let c = env
                .call_method(&locale, "getCountry", "()Ljava/lang/String;", &[])?
                .l()?;
            let s: String = env.get_string(&jni::objects::JString::from(c))?.into();
            Ok(s)
        })
        .ok()
        .filter(|s| s.len() == 2 && s.chars().all(|c| c.is_ascii_uppercase()))
}

/// One of the app's own classes (androidx and the shell's included), through its class loader: on a native thread
/// JNI's FindClass only sees Android's own.
pub(crate) fn class<'a>(
    env: &mut JNIEnv<'a>,
    context: &JObject<'_>,
    name: &str,
) -> jni::errors::Result<JClass<'a>> {
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let n = env.new_string(name)?;
    Ok(env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&n)],
        )?
        .l()?
        .into())
}
