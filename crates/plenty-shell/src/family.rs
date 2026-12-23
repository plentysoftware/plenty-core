//! The family door on Android (docs/SHELL.md "The family door"): answering other Plenty apps through the shell's
//! `PlentyFamily` provider, and asking them. Who may ask is Android's word (the caller's package, checked against its
//! uid, and its signing key); the rules are `plenty_sync::family`, the same as the Kotlin's.

use jni::objects::{JClass, JObject, JObjectArray, JString, JValue};
use jni::sys::jobject;
use jni::JNIEnv;
pub use plenty_sync::family::Door;
use plenty_sync::family::{self as rules, Bundle, Value};

use crate::phone::Phone;

extern "Rust" {
    /// The app's door (its Plenty Connect client and sync), or `None` for an app that doesn't sync.
    fn plenty_family_door<'a>(phone: &'a Phone) -> Option<Box<dyn Door + 'a>>;
}

/// Runs `f`, and on a Java exception (an app that isn't installed...) clears it and gives `None`.
fn quiet<'a, T>(
    env: &mut JNIEnv<'a>,
    f: impl FnOnce(&mut JNIEnv<'a>) -> jni::errors::Result<T>,
) -> Option<T> {
    let out = f(env).ok();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    out
}

fn string(env: &mut JNIEnv<'_>, o: &JObject<'_>) -> Option<String> {
    if o.is_null() {
        return None;
    }
    let s = JString::from(env.new_local_ref(o).ok()?);
    let out: String = env.get_string(&s).ok()?.into();
    Some(out)
}

/// Android's `Bundle` as the door's.
fn from_java(env: &mut JNIEnv<'_>, b: &JObject<'_>) -> jni::errors::Result<Bundle> {
    let mut out = Bundle::new();
    if b.is_null() {
        return Ok(out);
    }
    let keys = env
        .call_method(b, "keySet", "()Ljava/util/Set;", &[])?
        .l()?;
    let arr = JObjectArray::from(
        env.call_method(&keys, "toArray", "()[Ljava/lang/Object;", &[])?
            .l()?,
    );
    for i in 0..env.get_array_length(&arr)? {
        let k = env.get_object_array_element(&arr, i)?;
        let Some(key) = string(env, &k) else { continue };
        let v = env
            .call_method(
                b,
                "get",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&k)],
            )?
            .l()?;
        if v.is_null() {
            continue;
        }
        let value = if env.is_instance_of(&v, "java/lang/String")? {
            string(env, &v).map(Value::Text)
        } else if env.is_instance_of(&v, "java/lang/Boolean")? {
            Some(Value::Bool(
                env.call_method(&v, "booleanValue", "()Z", &[])?.z()?,
            ))
        } else if env.is_instance_of(&v, "java/lang/Long")? {
            Some(Value::Long(
                env.call_method(&v, "longValue", "()J", &[])?.j()?,
            ))
        } else if env.is_instance_of(&v, "java/lang/Integer")? {
            Some(Value::Int(
                env.call_method(&v, "intValue", "()I", &[])?.i()?,
            ))
        } else if env.is_instance_of(&v, "java/util/ArrayList")? {
            let n = env.call_method(&v, "size", "()I", &[])?.i()?;
            let mut list = Vec::new();
            for j in 0..n {
                let e = env
                    .call_method(&v, "get", "(I)Ljava/lang/Object;", &[JValue::Int(j)])?
                    .l()?;
                if let Some(s) = string(env, &e) {
                    list.push(s);
                }
            }
            Some(Value::List(list))
        } else {
            None
        };
        if let Some(value) = value {
            out.insert(key, value);
        }
    }
    Ok(out)
}

/// The door's `Bundle` as Android's.
fn to_java<'a>(env: &mut JNIEnv<'a>, b: &Bundle) -> jni::errors::Result<JObject<'a>> {
    let out = env.new_object("android/os/Bundle", "()V", &[])?;
    for (k, v) in b {
        let key = env.new_string(k)?;
        match v {
            Value::Bool(x) => {
                env.call_method(
                    &out,
                    "putBoolean",
                    "(Ljava/lang/String;Z)V",
                    &[JValue::Object(&key), JValue::Bool(u8::from(*x))],
                )?;
            }
            Value::Text(s) => {
                let s = env.new_string(s)?;
                env.call_method(
                    &out,
                    "putString",
                    "(Ljava/lang/String;Ljava/lang/String;)V",
                    &[JValue::Object(&key), JValue::Object(&s)],
                )?;
            }
            Value::Long(n) => {
                env.call_method(
                    &out,
                    "putLong",
                    "(Ljava/lang/String;J)V",
                    &[JValue::Object(&key), JValue::Long(*n)],
                )?;
            }
            Value::Int(n) => {
                env.call_method(
                    &out,
                    "putInt",
                    "(Ljava/lang/String;I)V",
                    &[JValue::Object(&key), JValue::Int(*n)],
                )?;
            }
            Value::List(l) => {
                let list = env.new_object("java/util/ArrayList", "()V", &[])?;
                for s in l {
                    let s = env.new_string(s)?;
                    env.call_method(&list, "add", "(Ljava/lang/Object;)Z", &[JValue::Object(&s)])?;
                }
                env.call_method(
                    &out,
                    "putStringArrayList",
                    "(Ljava/lang/String;Ljava/util/ArrayList;)V",
                    &[JValue::Object(&key), JValue::Object(&list)],
                )?;
            }
        }
    }
    Ok(out)
}

/// The SHA-256 of each certificate `pkg` is signed with now (lower-case hex; the Kotlin `ConnectTrust.certs`).
fn certs(env: &mut JNIEnv<'_>, c: &JObject<'_>, pkg: &str) -> Vec<String> {
    quiet(env, |env| {
        let pm = env
            .call_method(
                c,
                "getPackageManager",
                "()Landroid/content/pm/PackageManager;",
                &[],
            )?
            .l()?;
        let p = env.new_string(pkg)?;
        // PackageManager.GET_SIGNING_CERTIFICATES
        let info = env
            .call_method(
                &pm,
                "getPackageInfo",
                "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;",
                &[JValue::Object(&p), JValue::Int(0x0800_0000)],
            )?
            .l()?;
        let si = env
            .get_field(&info, "signingInfo", "Landroid/content/pm/SigningInfo;")?
            .l()?;
        if si.is_null() {
            return Ok(Vec::new());
        }
        let many = env
            .call_method(&si, "hasMultipleSigners", "()Z", &[])?
            .z()?;
        let sigs = JObjectArray::from(if many {
            env.call_method(
                &si,
                "getApkContentsSigners",
                "()[Landroid/content/pm/Signature;",
                &[],
            )?
            .l()?
        } else {
            env.call_method(
                &si,
                "getSigningCertificateHistory",
                "()[Landroid/content/pm/Signature;",
                &[],
            )?
            .l()?
        });
        let n = env.get_array_length(&sigs)?;
        // with one signer, only its current certificate (the last in its history)
        let from = if many { 0 } else { (n - 1).max(0) };
        let mut out = Vec::new();
        for i in from..n {
            let s = env.get_object_array_element(&sigs, i)?;
            let bytes = env.call_method(&s, "toByteArray", "()[B", &[])?.l()?;
            let bytes = env.convert_byte_array(jni::objects::JByteArray::from(bytes))?;
            out.push(
                plenty_crypto::encoding::sha256(&bytes)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect(),
            );
        }
        Ok(out)
    })
    .unwrap_or_default()
}

/// Whether this app trusts `pkg` (installed) through the door, both ways.
fn trusted(env: &mut JNIEnv<'_>, c: &JObject<'_>, pkg: &str) -> bool {
    let Some(me) = quiet(env, |env| {
        let n = env
            .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        Ok(string(env, &n).unwrap_or_default())
    }) else {
        return false;
    };
    let same = quiet(env, |env| {
        let pm = env
            .call_method(
                c,
                "getPackageManager",
                "()Landroid/content/pm/PackageManager;",
                &[],
            )?
            .l()?;
        let (a, b) = (env.new_string(pkg)?, env.new_string(&me)?);
        // PackageManager.SIGNATURE_MATCH
        Ok(env
            .call_method(
                &pm,
                "checkSignatures",
                "(Ljava/lang/String;Ljava/lang/String;)I",
                &[JValue::Object(&a), JValue::Object(&b)],
            )?
            .i()?
            == 0)
    })
    .unwrap_or(false);
    let theirs = if same || rules::app_id(pkg) != rules::RESTOCK {
        Vec::new()
    } else {
        certs(env, c, pkg)
    };
    rules::trusts(&me, pkg, same, &theirs)
}

/// Whether `uid` (Android's word for who's calling) really is `caller`.
fn owns(env: &mut JNIEnv<'_>, c: &JObject<'_>, uid: i32, caller: &str) -> bool {
    quiet(env, |env| {
        let pm = env
            .call_method(
                c,
                "getPackageManager",
                "()Landroid/content/pm/PackageManager;",
                &[],
            )?
            .l()?;
        let arr = env
            .call_method(
                &pm,
                "getPackagesForUid",
                "(I)[Ljava/lang/String;",
                &[JValue::Int(uid)],
            )?
            .l()?;
        if arr.is_null() {
            return Ok(false);
        }
        let arr = JObjectArray::from(arr);
        for i in 0..env.get_array_length(&arr)? {
            let p = env.get_object_array_element(&arr, i)?;
            if string(env, &p).as_deref() == Some(caller) {
                return Ok(true);
            }
        }
        Ok(false)
    })
    .unwrap_or(false)
}

/// Called by `PlentyFamily.call`: checks who asked, then the app's door answers.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyFamily.answer"): only reads what JNI hands it, and
// calls the app's door, which its generated stub defines with exactly this signature.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyFamily_answer<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    context: JObject<'a>,
    method: JString<'a>,
    arg: JString<'a>,
    extras: JObject<'a>,
    caller: JString<'a>,
    uid: i32,
) -> jobject {
    let none = std::ptr::null_mut();
    let (Some(method), Some(caller)) = (string(&mut env, &method), string(&mut env, &caller))
    else {
        return none;
    };
    let arg = string(&mut env, &arg);
    if !owns(&mut env, &context, uid, &caller) || !trusted(&mut env, &context, &caller) {
        return none;
    }
    let Some(extras) = quiet(&mut env, |env| from_java(env, &extras)) else {
        return none;
    };
    let Ok(phone) = Phone::from_context(&mut env, &context) else {
        return none;
    };
    // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
    let Some(door) = (unsafe { plenty_family_door(&phone) }) else {
        return none;
    };
    let Some(answer) = rules::answer(door.as_ref(), &method, arg.as_deref(), &extras, &caller)
    else {
        return none;
    };
    quiet(&mut env, |env| to_java(env, &answer))
        .map(JObject::into_raw)
        .unwrap_or(none)
}

/// Reads another Plenty app's shared list (a read-only provider behind the signature permission
/// `org.plentysoftware.permission.SHARE_TODAY`: Plenty Weather's `content://org.plentysoftware.weather.today/today`,
/// Plenty To Do's `content://org.plentysoftware.todo.today/due`), each row as (column, its value as words), at most
/// `max_rows` rows. `None` when the app isn't there, doesn't share it, or won't let this app read it (another key);
/// never a crash. The app's manifest uses the permission and lists the provider under `<queries>`.
pub fn read_shared(
    phone: &Phone,
    address: &str,
    max_rows: usize,
) -> Option<Vec<Vec<(String, String)>>> {
    if !address.starts_with("content://org.plentysoftware.") {
        return None;
    }
    phone
        .with("another app's list couldn't be read", |env, c| {
            Ok(quiet(env, |env| {
                let a = env.new_string(address)?;
                let uri = env.call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&a)])?.l()?;
                let cr = env.call_method(c, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
                let none = JObject::null();
                let cur = env
                    .call_method(&cr, "query", "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;", &[JValue::Object(&uri), JValue::Object(&none), JValue::Object(&none), JValue::Object(&none), JValue::Object(&none)])?
                    .l()?;
                if cur.is_null() {
                    return Ok(None);
                }
                let names = JObjectArray::from(env.call_method(&cur, "getColumnNames", "()[Ljava/lang/String;", &[])?.l()?);
                let n = env.get_array_length(&names)?;
                let mut cols = Vec::new();
                for i in 0..n {
                    let o = env.get_object_array_element(&names, i)?;
                    cols.push(string(env, &o).unwrap_or_default());
                }
                let mut rows = Vec::new();
                while rows.len() < max_rows && env.call_method(&cur, "moveToNext", "()Z", &[])?.z()? {
                    let mut row = Vec::new();
                    for (i, name) in (0..).zip(cols.iter()) {
                        // a column that isn't words (a blob) is left out
                        let got = quiet(env, |env| env.call_method(&cur, "getString", "(I)Ljava/lang/String;", &[JValue::Int(i)])?.l());
                        if let Some(o) = got {
                            if let Some(v) = string(env, &o) {
                                row.push((name.clone(), v.chars().take(1000).collect()));
                            }
                        }
                    }
                    rows.push(row);
                }
                env.call_method(&cur, "close", "()V", &[])?;
                Ok(Some(rows))
            })
            .flatten())
        })
        .ok()
        .flatten()
}

/// Asks the app `pkg` through its door; `None` when it has no door (an older version) or isn't there.
pub fn ask(
    phone: &Phone,
    pkg: &str,
    method: &str,
    arg: Option<&str>,
    extras: Option<&Bundle>,
) -> Option<Bundle> {
    phone
        .with("the other app couldn't be asked", |env, c| {
            // an app that isn't here, or too old for the door, is normal: no error in the log
            Ok(quiet(env, |env| {
            let uri = env.new_string(format!("content://{pkg}{}", rules::AUTHORITY_SUFFIX))?;
            let uri = env.call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&uri)])?.l()?;
            let m = env.new_string(method)?;
            let a = match arg {
                Some(a) => JObject::from(env.new_string(a)?),
                None => JObject::null(),
            };
            let x = match extras {
                Some(b) => to_java(env, b)?,
                None => JObject::null(),
            };
            let cr = env.call_method(c, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
            let got = env
                .call_method(&cr, "call", "(Landroid/net/Uri;Ljava/lang/String;Ljava/lang/String;Landroid/os/Bundle;)Landroid/os/Bundle;", &[JValue::Object(&uri), JValue::Object(&m), JValue::Object(&a), JValue::Object(&x)])?
                .l()?;
            if got.is_null() {
                return Ok(None);
            }
            Ok(Some(from_java(env, &got)?))
            }).flatten())
        })
        .ok()
        .flatten()
}

/// Core's own door, made from the app's data for the round (Plenty Core 0.34.0, plan 1.3): every syncing app passes
/// this as its `door:` hook in [`crate::app_hooks!`], so no app writes its own door again. `None` for an app that
/// doesn't sync.
pub fn core_door(phone: &Phone) -> Option<Box<dyn Door + '_>> {
    let app = crate::sync_job::app(phone)?;
    let kept = std::sync::Arc::new(phone.without_screen().ok()?);
    let (for_schedule, for_log) = (kept.clone(), kept);
    Some(Box::new(plenty_sync::door::CoreDoor::new(
        app,
        plenty_sync::door::Around {
            group: crate::phone::group(phone),
            device_name: crate::phone::device_name(phone),
            reschedule: Box::new(move || {
                let _ = crate::sync_job::ensure(&for_schedule);
            }),
            log: std::sync::Arc::new(move |line: &str| for_log.log(line)),
        },
    )))
}

/// Asks the app `pkg` through its door, waiting at most `wait_ms` (a cold app after a reboot can take seconds; the
/// asker moves on). Off the screen's thread.
pub fn ask_within(
    phone: &'static Phone,
    pkg: &str,
    method: &str,
    arg: Option<&str>,
    extras: Option<&Bundle>,
    wait_ms: u64,
) -> Option<Bundle> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (pkg, method) = (pkg.to_string(), method.to_string());
    let (arg, extras) = (arg.map(str::to_string), extras.cloned());
    std::thread::spawn(move || {
        let _ = tx.send(ask(phone, &pkg, &method, arg.as_deref(), extras.as_ref()));
    });
    rx.recv_timeout(std::time::Duration::from_millis(wait_ms))
        .ok()
        .flatten()
}

/// The family store another app of this app's family keeps on the phone (Plenty Core 0.34.3; Talk's TALK-05: Phone,
/// Messages and Contacts reach Talk's), reached through its door; `None` when `pkg` isn't here, holds no store, or
/// doesn't count this app as a member. Each call waits at most 5 seconds. Off the screen's thread.
pub fn family_store(
    phone: &'static Phone,
    pkg: &str,
) -> Option<plenty_sync::family_store::Remote<'static>> {
    let pkg = pkg.to_string();
    let remote = plenty_sync::family_store::Remote::new(move |method, extras| {
        ask_within(phone, &pkg, method, None, Some(extras), 5_000)
    });
    remote.is_there().then_some(remote)
}

/// The apps to ask for a join code, best first (plan 1.5): every trusted Plenty app here asked for its status at
/// once, 3 seconds each at most, then the Connect app first and the freshest after. Off the screen's thread.
pub fn donors(phone: &'static Phone) -> Vec<(String, rules::Status)> {
    let asks: Vec<_> = others(phone)
        .into_iter()
        .map(|p| {
            let pkg = p.clone();
            (
                p,
                std::thread::spawn(move || ask_within(phone, &pkg, "status", None, None, 3_000)),
            )
        })
        .collect();
    rules::donors(
        asks.into_iter()
            .map(|(p, h)| (p, h.join().ok().flatten()))
            .collect(),
    )
}

/// Another Plenty app on this phone that's joined, to join through ("Welcome back"; the Kotlin `joinedHere`).
pub fn joined_here(phone: &Phone) -> Option<(String, rules::Status)> {
    rules::joined_here(
        others(phone)
            .into_iter()
            .map(|p| {
                let b = ask(phone, &p, "status", None, None);
                (p, b)
            })
            .collect(),
    )
}

/// The other Plenty apps on this phone that sync (and Plenty Connect) that this app trusts (the Kotlin `others`).
pub fn others(phone: &Phone) -> Vec<String> {
    phone
        .with("the other Plenty apps couldn't be listed", |env, c| {
            let me = env
                .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
                .l()?;
            let me = string(env, &me).unwrap_or_default();
            let mut out = Vec::new();
            for pkg in rules::candidates(&me) {
                let installed = quiet(env, |env| {
                    let pm = env
                        .call_method(
                            c,
                            "getPackageManager",
                            "()Landroid/content/pm/PackageManager;",
                            &[],
                        )?
                        .l()?;
                    let p = env.new_string(&pkg)?;
                    env.call_method(
                        &pm,
                        "getPackageInfo",
                        "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;",
                        &[JValue::Object(&p), JValue::Int(0)],
                    )?;
                    Ok(())
                })
                .is_some();
                if installed && trusted(env, c, &pkg) {
                    out.push(pkg);
                }
            }
            Ok(out)
        })
        .unwrap_or_default()
}

/// One Plenty app on this phone, from Core's list and from what Android finds by the family door's sign
/// ([`installed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Its package as installed (`.debug` for a debug build).
    pub package: String,
    /// Its entry in `family.toml`, or None for a Plenty app newer than this Core's list (found by its sign).
    pub app: Option<&'static rules::FamilyApp>,
    /// Its name on the phone ("Plenty Notes").
    pub label: Option<String>,
}

/// The packages declaring the family door's sign (`PlentyFamilyDoor`), this app's own included.
fn signed_doors(phone: &Phone) -> Vec<String> {
    phone
        .with("the Plenty apps couldn't be found", |env, c| {
            let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyFamilyDoor")?;
            let arr = env
                .call_static_method(
                    &cls,
                    "found",
                    "(Landroid/content/Context;)[Ljava/lang/String;",
                    &[JValue::Object(c)],
                )?
                .l()?;
            if arr.is_null() {
                return Ok(Vec::new());
            }
            let arr = JObjectArray::from(arr);
            let mut out = Vec::new();
            for i in 0..env.get_array_length(&arr)? {
                let p = env.get_object_array_element(&arr, i)?;
                if let Some(p) = string(env, &p) {
                    out.push(p);
                }
            }
            Ok(out)
        })
        .unwrap_or_default()
}

/// Every Plenty app on this phone that this app trusts (Plenty Core 0.34.0, plan 1.4): the syncing apps and Plenty
/// Connect from Core's list, plus any Plenty app Android finds by the family door's sign and that is signed with the
/// family key (or Restock's), so a new app is seen before Core lists it (CONN-05). In Core's list order, then the
/// others by package. Off the screen's thread.
pub fn installed(phone: &Phone) -> Vec<Installed> {
    let mut packages = others(phone);
    let more: Vec<String> = signed_doors(phone)
        .into_iter()
        .filter(|p| !packages.contains(p))
        .collect();
    let trusted_more: Vec<String> = phone
        .with("the Plenty apps couldn't be checked", |env, c| {
            Ok(more
                .iter()
                .filter(|p| trusted(env, c, p))
                .cloned()
                .collect())
        })
        .unwrap_or_default();
    packages.extend(trusted_more);
    let place = |p: &str| {
        rules::FAMILY
            .iter()
            .position(|a| a.package == rules::app_id(p))
            .unwrap_or(usize::MAX)
    };
    packages.sort_by(|a, b| place(a).cmp(&place(b)).then(a.cmp(b)));
    packages
        .into_iter()
        .map(|p| Installed {
            app: rules::find(&p),
            label: app_label(phone, &p),
            package: p,
        })
        .collect()
}

/// Opens another installed app at its start (Plenty Connect's "Open Plenty Notes").
pub fn open_app(phone: &Phone, pkg: &str) -> Result<(), String> {
    phone.with("the app couldn't be opened", |env, c| {
        let pm = env
            .call_method(
                c,
                "getPackageManager",
                "()Landroid/content/pm/PackageManager;",
                &[],
            )?
            .l()?;
        let p = env.new_string(pkg)?;
        let i = env
            .call_method(
                &pm,
                "getLaunchIntentForPackage",
                "(Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&p)],
            )?
            .l()?;
        if i.is_null() {
            return Ok(());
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

/// Another installed app's name on the phone ("Plenty Notes"), or None when it isn't there.
pub fn app_label(phone: &Phone, pkg: &str) -> Option<String> {
    phone
        .with("the app's name couldn't be read", |env, c| {
            let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyAppInfo")?;
            let p = env.new_string(pkg)?;
            let v = env
                .call_static_method(
                    &cls,
                    "label",
                    "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(c), JValue::Object(&p)],
                )?
                .l()?;
            Ok(string(env, &v))
        })
        .ok()
        .flatten()
}

/// Another installed app's icon, drawn `size` pixels square: `size × size × 4` bytes of premultiplied RGBA (for
/// `slint::Image::from_rgba8_premultiplied`); None when it isn't there.
pub fn app_icon(phone: &Phone, pkg: &str, size: i32) -> Option<Vec<u8>> {
    phone
        .with("the app's icon couldn't be read", |env, c| {
            let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyAppInfo")?;
            let p = env.new_string(pkg)?;
            let v = env
                .call_static_method(
                    &cls,
                    "icon",
                    "(Landroid/content/Context;Ljava/lang/String;I)[B",
                    &[JValue::Object(c), JValue::Object(&p), JValue::Int(size)],
                )?
                .l()?;
            if v.is_null() {
                return Ok(None);
            }
            let arr = jni::objects::JByteArray::from(v);
            Ok(Some(env.convert_byte_array(&arr)?))
        })
        .ok()
        .flatten()
}

/// Another installed app's version code (Android's `versionCode`, the number that rises with each release), or None
/// when it isn't there. Plenty Connect keeps each app's drawn icon until this changes (Plenty Core 0.34.1).
pub fn app_version(phone: &Phone, pkg: &str) -> Option<i64> {
    phone
        .with("the app's version couldn't be read", |env, c| {
            let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyAppInfo")?;
            let p = env.new_string(pkg)?;
            let v = env
                .call_static_method(
                    &cls,
                    "version",
                    "(Landroid/content/Context;Ljava/lang/String;)J",
                    &[JValue::Object(c), JValue::Object(&p)],
                )?
                .j()?;
            Ok((v >= 0).then_some(v))
        })
        .ok()
        .flatten()
}

/// Called by `PlentyJoinOnce` (off the main thread): checks who asked (the Kotlin `ConnectAutoJoinActivity`: a Plenty
/// app, the same kind of build, signed with this app's key), then joins through the app's door. `null` refuses
/// without a word; otherwise {ok, problem, already}.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyJoinOnce.join"): only reads what JNI hands it, and
// calls the app's door, which its generated stub defines with exactly this signature.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyJoinOnce_join<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    context: JObject<'a>,
    caller: JString<'a>,
    link: JString<'a>,
    device: JString<'a>,
) -> jobject {
    let none = std::ptr::null_mut();
    let Some(caller) = string(&mut env, &caller) else {
        return none;
    };
    let (link, device) = (string(&mut env, &link), string(&mut env, &device));
    if !same_family(&mut env, &context, &caller) {
        return none;
    }
    let Ok(phone) = Phone::from_context(&mut env, &context) else {
        return none;
    };
    // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
    let Some(door) = (unsafe { plenty_family_door(&phone) }) else {
        return none;
    };
    let a = rules::join_once(door.as_ref(), link.as_deref(), device.as_deref());
    let yes = |b: bool| if b { "1" } else { "0" };
    quiet(&mut env, |env| {
        let arr = env.new_object_array(3, "java/lang/String", JObject::null())?;
        let parts = [
            Some(yes(a.ok).to_string()),
            a.problem.clone(),
            Some(yes(a.already).to_string()),
        ];
        for (i, p) in (0..).zip(parts) {
            if let Some(p) = p {
                let s = env.new_string(p)?;
                env.set_object_array_element(&arr, i, &s)?;
            }
        }
        Ok(arr.into_raw())
    })
    .unwrap_or(none)
}

/// Whether `caller` is a Plenty app signed with this app's key, the same kind of build (the Kotlin auto-join and
/// pairing doors' check).
fn same_family(env: &mut JNIEnv<'_>, c: &JObject<'_>, caller: &str) -> bool {
    let me = quiet(env, |env| {
        let n = env
            .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        Ok(string(env, &n).unwrap_or_default())
    })
    .unwrap_or_default();
    let same = quiet(env, |env| {
        let pm = env
            .call_method(
                c,
                "getPackageManager",
                "()Landroid/content/pm/PackageManager;",
                &[],
            )?
            .l()?;
        let (a, b) = (env.new_string(caller)?, env.new_string(&me)?);
        Ok(env
            .call_method(
                &pm,
                "checkSignatures",
                "(Ljava/lang/String;Ljava/lang/String;)I",
                &[JValue::Object(&a), JValue::Object(&b)],
            )?
            .i()?
            == 0)
    })
    .unwrap_or(false);
    caller.starts_with("org.plentysoftware.")
        && caller.ends_with(".debug") == me.ends_with(".debug")
        && same
}

/// Called by `PlentyPair.call`: checks the caller (it holds SHARE_PAIR, a Plenty app with this app's key), then the
/// app's door answers by `plenty_sync::family::pair_answer`.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyPair.answer"): only reads what JNI hands it, and
// calls the app's door, which its generated stub defines with exactly this signature.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyPair_answer<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    context: JObject<'a>,
    method: JString<'a>,
    arg: JString<'a>,
    caller: JString<'a>,
    permitted: jni::sys::jboolean,
) -> jobject {
    let none = std::ptr::null_mut();
    let (Some(method), Some(caller)) = (string(&mut env, &method), string(&mut env, &caller))
    else {
        return none;
    };
    let arg = string(&mut env, &arg);
    if permitted == 0 || !same_family(&mut env, &context, &caller) {
        return none;
    }
    let Ok(phone) = Phone::from_context(&mut env, &context) else {
        return none;
    };
    // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
    let Some(door) = (unsafe { plenty_family_door(&phone) }) else {
        return none;
    };
    let Some(answer) = rules::pair_answer(door.as_ref(), &method, arg.as_deref()) else {
        return none;
    };
    quiet(&mut env, |env| to_java(env, &answer))
        .map(JObject::into_raw)
        .unwrap_or(none)
}

fn ask_pair(phone: &Phone, pkg: &str, method: &str, arg: Option<&str>) -> Option<Bundle> {
    phone
        .with("the other app couldn't be asked", |env, c| {
            Ok(quiet(env, |env| {
                let uri = env.new_string(format!("content://{pkg}.plentypair"))?;
                let uri = env.call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&uri)])?.l()?;
                let m = env.new_string(method)?;
                let a = match arg {
                    Some(a) => JObject::from(env.new_string(a)?),
                    None => JObject::null(),
                };
                let cr = env.call_method(c, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
                let got = env
                    .call_method(&cr, "call", "(Landroid/net/Uri;Ljava/lang/String;Ljava/lang/String;Landroid/os/Bundle;)Landroid/os/Bundle;", &[JValue::Object(&uri), JValue::Object(&m), JValue::Object(&a), JValue::Object(&JObject::null())])?
                    .l()?;
                if got.is_null() {
                    return Ok(None);
                }
                Ok(Some(from_java(env, &got)?))
            })
            .flatten())
        })
        .ok()
        .flatten()
}

/// The pairings other Plenty apps here have and this app doesn't (`mine`: its own pairing ids). Off the main thread.
pub fn pair_offers(phone: &Phone, mine: &[String]) -> Vec<rules::PairOffer> {
    let mut seen = Vec::new();
    others(phone)
        .into_iter()
        .flat_map(|pkg| {
            let b = ask_pair(phone, &pkg, "pairs", None);
            rules::offers_in(&pkg, b.as_ref(), mine, &mut seen)
        })
        .collect()
}

/// Which other Plenty apps here use the pairing `id`. Off the main thread.
pub fn pair_used_by(phone: &Phone, id: &str) -> Vec<String> {
    others(phone)
        .into_iter()
        .filter(|pkg| {
            matches!(
                ask_pair(phone, pkg, "has", Some(id)).and_then(|b| b.get("has").cloned()),
                Some(Value::Bool(true))
            )
        })
        .collect()
}

/// Unpairs `id` in every other Plenty app here too (each tells the other phone at the next contact).
pub fn unpair_everywhere(phone: &Phone, id: &str) {
    for pkg in others(phone) {
        let _ = ask_pair(phone, &pkg, "unpair", Some(id));
    }
}
