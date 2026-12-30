//! Files (docs/SHELL.md "Pick, ShareOut"): Android's pickers (a file to open, a file to make, a folder), reading and
//! writing what was picked, a picked folder as the folder sync's [`Folder`], and the share sheet. Android's own
//! `DocumentsContract`, which R8 never renames, over JNI; the picker's answer comes back through the shell's one small
//! activity, `PlentyPick`.

use std::fs::File;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use jni::objects::{JClass, JObject, JString, JValue};
use jni::JNIEnv;
use plenty_sync::phone::folder::{Folder, Listed};

use crate::phone::{class, Phone};

/// What to pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// A file to open, of this kind (`*/*` for any, `application/zip`...).
    Open(String),
    /// A file to make: its kind and the name offered.
    Create(String, String),
    /// A folder, kept across restarts (folder sync, backups).
    Folder,
    /// One photo through Android's photo picker (images only; never the file picker, whose Recents shows the
    /// person's own file names): Android 13 and newer, 11 and 12 with the picker's update, else the gallery's own
    /// pick. The answer is the photo's address, read with [`read`] (Plenty Core branch `joey-core`).
    Image,
    /// A QR code, through the camera (joining Plenty Connect, pairing, Move): the words shown over the camera. The
    /// answer is the code's text.
    Code(String),
    /// A QR code for Join Plenty Connect (Plenty Core 0.33.0): as [`Pick::Code`], but the shell checks the camera
    /// first, so Android's scanner error never shows: no camera answers `nocamera`, the camera refused `refused`,
    /// backed out `cancel`, and a code `read`, a new line, then its text. Read it with [`crate::scan::Qr::from_answer`].
    /// (`Code` and `Barcode` also check now, and answer nothing when the camera can't be used.)
    Qr(String),
    /// Any barcode, through the camera (Plenty Wallet's Scan the barcode): every format the scanner reads, with the
    /// words shown over the camera. The answer is the format, a new line, and the text: read it with
    /// [`crate::scan::Scanned::from_answer`].
    Barcode(String),
    /// Android 8 and 9's confirm-your-PIN screen, with its title and line: use [`crate::biometric::unlock`], which
    /// picks this or the prompt by the phone's Android. The answer is "1" unlocked, "0" not, "-1" no screen lock.
    Unlock(String, String),
    /// Another Plenty app's join-once screen (Plenty Connect's "Join all my apps"): its package, the join link and
    /// this phone's name. The answer is for [`plenty_sync::family::JoinOnce::from_answer`]; None when that app
    /// couldn't be started (too old for join-once).
    JoinOnce(String, String, String),
    /// One of the phone's sounds, through Android's sound picker, with this one chosen. The answer is the address,
    /// a new line, and its title ([`crate::sound::split_answer`]).
    Sound(crate::sound::SoundKind, Option<String>),
    /// A sound file, kept readable after a restart. The answer is as for [`Pick::Sound`].
    SoundFile,
    /// A photo from the phone's own camera app (branch `warranty-core`: Warranty's Take a photo and its receipt
    /// scanner, Budget's receipts; no camera screen of our own). It's taken into the shell's `cache/plenty` folder;
    /// the answer is that file's path (read it, then let it go). The app asks for the camera permission first:
    /// Android refuses the camera app to an app that declares the permission without having it.
    Photo,
    /// Several photos at once through Android's photo picker (Plenty Core 0.33.0: Plenty Notes' pictures, Plenty
    /// Plants' Your photos), at most this many (the picker's own limit is the ceiling; at least two). Images only,
    /// never the file picker. The answer is their addresses, one to a line: read it with [`many`]. Older phones
    /// without the photo picker get the gallery's own pick, which may give only one.
    Images(u32),
    /// Another Plenty app's screen that answers (Plenty Core 0.33.0, pick-for-result between Plenty apps: Plenty
    /// Clock's "Wake up to Plenty Music" opens Plenty Music's picker, [`crate::alarm::MUSIC_PICK`]): its package, its
    /// action, and the words handed to it. The answer is every extra it handed back, as JSON: read it with
    /// [`crate::apps::answer`]. None when it said no, or isn't installed (check first with [`crate::apps::can_answer`]).
    Family {
        /// The other app's package.
        package: String,
        /// Its screen's action.
        action: String,
        /// Words handed to it (extras, as text).
        extras: Vec<(String, String)>,
    },
    /// Several files to open at once, of this kind (branch `warranty-core`: Warranty's Choose a file, one or
    /// several). The answer is their addresses, one to a line: read it with [`many`].
    OpenMany(String),
}

/// The addresses in a [`Pick::OpenMany`] answer (none when the person backed out).
///
/// ```
/// use plenty_shell::files::many;
/// assert_eq!(many(Some("content://a/1\ncontent://a/2\n")), ["content://a/1", "content://a/2"]);
/// assert!(many(None).is_empty());
/// ```
pub fn many(answer: Option<&str>) -> Vec<String> {
    answer
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

type Answer = Box<dyn FnOnce(Option<String>) + Send>;
static WAITING: Mutex<Vec<(i32, Answer)>> = Mutex::new(Vec::new());
static NEXT: AtomicI32 = AtomicI32::new(1);

/// Waits for an answer that comes back through `PlentyPick`'s answer without a picker (the Quick Settings tile's
/// question): the request's number for the Java, and `then` for its answer.
pub(crate) fn waiting(then: impl FnOnce(Option<String>) + Send + 'static) -> i32 {
    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    WAITING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((request, Box::new(then)));
    request
}

/// Stops waiting for `request` (the Java couldn't be asked).
pub(crate) fn forget(request: i32) {
    WAITING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|(r, _)| *r != request);
}

/// Answers `request` straight away (the Java couldn't be asked, so nothing else will): its `then` gets `answer`.
pub(crate) fn answer_now(request: i32, answer: Option<String>) {
    let found = {
        let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        w.iter()
            .position(|(r, _)| *r == request)
            .map(|i| w.remove(i).1)
    };
    if let Some(then) = found {
        then(answer);
    }
}

/// Opens Android's picker (or the camera); `then` gets the address picked (a `content://` address) or the code's
/// text, or `None` when the person backed out. Needs the app open. `then` runs on Android's main thread: hand anything
/// for the screen to the screen's own.
pub fn pick(
    phone: &Phone,
    what: &Pick,
    then: impl FnOnce(Option<String>) + Send + 'static,
) -> Result<(), String> {
    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    WAITING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((request, Box::new(then)));
    let out = phone.with_screen("the picker couldn't be opened", |env, a| {
        let cls = class(env, a, "org.plentysoftware.shell.PlentyPick")?;
        let i = env.new_object(
            "android/content/Intent",
            "(Landroid/content/Context;Ljava/lang/Class;)V",
            &[JValue::Object(a), JValue::Object(&cls)],
        )?;
        let put_s = |env: &mut JNIEnv<'_>, k: &str, v: &str| -> jni::errors::Result<()> {
            let (k, v) = (env.new_string(k)?, env.new_string(v)?);
            env.call_method(
                &i,
                "putExtra",
                "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&k), JValue::Object(&v)],
            )?;
            Ok(())
        };
        let k = env.new_string("request")?;
        env.call_method(
            &i,
            "putExtra",
            "(Ljava/lang/String;I)Landroid/content/Intent;",
            &[JValue::Object(&k), JValue::Int(request)],
        )?;
        match what {
            Pick::Open(mime) => {
                put_s(env, "kind", "open")?;
                put_s(env, "mime", mime)?;
            }
            Pick::Create(mime, name) => {
                put_s(env, "kind", "create")?;
                put_s(env, "mime", mime)?;
                put_s(env, "name", name)?;
            }
            Pick::Folder => put_s(env, "kind", "folder")?,
            Pick::Code(prompt) => {
                put_s(env, "kind", "code")?;
                put_s(env, "prompt", prompt)?;
            }
            Pick::Barcode(prompt) => {
                put_s(env, "kind", "barcode")?;
                put_s(env, "prompt", prompt)?;
            }
            Pick::Qr(prompt) => {
                put_s(env, "kind", "qr")?;
                put_s(env, "prompt", prompt)?;
            }
            Pick::Unlock(title, subtitle) => {
                put_s(env, "kind", "unlock")?;
                put_s(env, "title", title)?;
                put_s(env, "subtitle", subtitle)?;
            }
            Pick::Sound(kind, current) => {
                put_s(env, "kind", "sound")?;
                put_s(env, "current", current.as_deref().unwrap_or(""))?;
                let k = env.new_string("type")?;
                env.call_method(
                    &i,
                    "putExtra",
                    "(Ljava/lang/String;I)Landroid/content/Intent;",
                    &[JValue::Object(&k), JValue::Int(kind.android_type())],
                )?;
            }
            Pick::SoundFile => put_s(env, "kind", "soundfile")?,
            Pick::Photo => put_s(env, "kind", "photo")?,
            Pick::Image => put_s(env, "kind", "image")?,
            Pick::Images(most) => {
                put_s(env, "kind", "images")?;
                let k = env.new_string("most")?;
                env.call_method(
                    &i,
                    "putExtra",
                    "(Ljava/lang/String;I)Landroid/content/Intent;",
                    &[
                        JValue::Object(&k),
                        JValue::Int(i32::try_from(*most).unwrap_or(i32::MAX)),
                    ],
                )?;
            }
            Pick::OpenMany(mime) => {
                put_s(env, "kind", "openmany")?;
                put_s(env, "mime", mime)?;
            }
            Pick::Family {
                package,
                action,
                extras,
            } => {
                put_s(env, "kind", "family")?;
                put_s(env, "package", package)?;
                put_s(env, "action", action)?;
                let empty = env.new_string("")?;
                let keys = env.new_object_array(
                    i32::try_from(extras.len()).unwrap_or(0),
                    "java/lang/String",
                    &empty,
                )?;
                let values = env.new_object_array(
                    i32::try_from(extras.len()).unwrap_or(0),
                    "java/lang/String",
                    &empty,
                )?;
                for (n, (k, v)) in extras.iter().enumerate() {
                    let n = i32::try_from(n).unwrap_or(0);
                    let (k, v) = (env.new_string(k)?, env.new_string(v)?);
                    env.set_object_array_element(&keys, n, &k)?;
                    env.set_object_array_element(&values, n, &v)?;
                }
                for (name, arr) in [("keys", &keys), ("values", &values)] {
                    let k = env.new_string(name)?;
                    env.call_method(
                        &i,
                        "putExtra",
                        "(Ljava/lang/String;[Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&k), JValue::Object(arr)],
                    )?;
                }
            }
            Pick::JoinOnce(package, link, device) => {
                put_s(env, "kind", "joinonce")?;
                put_s(env, "package", package)?;
                put_s(env, "link", link)?;
                put_s(env, "device", device)?;
            }
        }
        env.call_method(
            a,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&i)],
        )?;
        Ok(())
    });
    if out.is_err() {
        WAITING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(r, _)| *r != request);
    }
    out
}

/// Called by `PlentyPick` with the picker's answer.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyPick.picked"): only reads what JNI hands it.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyPick_picked<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    request: i32,
    uri: JString<'a>,
) {
    let uri: Option<String> = if uri.is_null() {
        None
    } else {
        env.get_string(&uri).ok().map(Into::into)
    };
    let found = {
        let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        w.iter()
            .position(|(r, _)| *r == request)
            .map(|i| w.remove(i).1)
    };
    if let Some(then) = found {
        then(uri);
    }
}

fn uri<'a>(env: &mut JNIEnv<'a>, s: &str) -> jni::errors::Result<JObject<'a>> {
    let s = env.new_string(s)?;
    env.call_static_method(
        "android/net/Uri",
        "parse",
        "(Ljava/lang/String;)Landroid/net/Uri;",
        &[JValue::Object(&s)],
    )?
    .l()
}

fn text(env: &mut JNIEnv<'_>, o: &JObject<'_>) -> jni::errors::Result<String> {
    if o.is_null() {
        return Ok(String::new());
    }
    let s: JString = env
        .call_method(o, "toString", "()Ljava/lang/String;", &[])?
        .l()?
        .into();
    let out: String = env.get_string(&s)?.into();
    Ok(out)
}

fn resolver<'a>(env: &mut JNIEnv<'a>, c: &JObject<'_>) -> jni::errors::Result<JObject<'a>> {
    env.call_method(
        c,
        "getContentResolver",
        "()Landroid/content/ContentResolver;",
        &[],
    )?
    .l()
}

/// Opens what's at `address` as a file: `r` to read, `w` to write, `wt` to write over.
fn open(phone: &Phone, address: &str, mode: &str) -> Result<File, String> {
    let fd = phone.with("the file couldn't be opened", |env, c| {
        let u = uri(env, address)?;
        let cr = resolver(env, c)?;
        let m = env.new_string(mode)?;
        let pfd = env
            .call_method(
                &cr,
                "openFileDescriptor",
                "(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;",
                &[JValue::Object(&u), JValue::Object(&m)],
            )?
            .l()?;
        if pfd.is_null() {
            return Err(jni::errors::Error::NullPtr("openFileDescriptor"));
        }
        env.call_method(&pfd, "detachFd", "()I", &[])?.i()
    })?;
    if fd < 0 {
        return Err("the file couldn't be opened".into());
    }
    // SAFETY (reviewed, docs/SHELL.md "detachFd"): `detachFd` hands the open file descriptor over, and nothing else
    // keeps or closes it; the File owns it from here and closes it once.
    #[allow(unsafe_code)]
    let f = unsafe { <File as std::os::fd::FromRawFd>::from_raw_fd(fd) };
    Ok(f)
}

/// Opens what's at a picked address for reading, as a file to stream from (a big map region, a parcel), without
/// reading it all into memory.
pub fn open_read(phone: &Phone, address: &str) -> Result<File, String> {
    open(phone, address, "r")
}

/// Opens what's at a picked address for writing over, as a file to stream into (Voice Recorder's recordings and its
/// zip saved where the person picks, any size), without holding it all in memory.
pub fn open_write(phone: &Phone, address: &str) -> Result<File, String> {
    open(phone, address, "wt")
}

/// The name a picked file shows (its `DISPLAY_NAME`), or None.
pub fn display_name(phone: &Phone, address: &str) -> Option<String> {
    phone
        .with("the file's name couldn't be read", |env, c| {
            let u = env.new_string(address)?;
            let uri = env
                .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&u)])?
                .l()?;
            let cr = env
                .call_method(c, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?
                .l()?;
            let col = env.new_string("_display_name")?;
            let cols = env.new_object_array(1, "java/lang/String", &col)?;
            let none = JObject::null();
            let cursor = env
                .call_method(
                    &cr,
                    "query",
                    "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                    &[JValue::Object(&uri), JValue::Object(&cols), JValue::Object(&none), JValue::Object(&none), JValue::Object(&none)],
                )?
                .l()?;
            if cursor.is_null() {
                return Ok(None);
            }
            let mut name = None;
            if env.call_method(&cursor, "moveToFirst", "()Z", &[])?.z()? {
                let v = env.call_method(&cursor, "getString", "(I)Ljava/lang/String;", &[JValue::Int(0)])?.l()?;
                if !v.is_null() {
                    let s: String = env.get_string(&JString::from(v))?.into();
                    name = Some(s);
                }
            }
            env.call_method(&cursor, "close", "()V", &[])?;
            Ok(name)
        })
        .ok()
        .flatten()
}

/// Reads what's at a picked address.
pub fn read(phone: &Phone, address: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    open(phone, address, "r")?
        .read_to_end(&mut out)
        .map_err(|e| format!("the file couldn't be read ({e})"))?;
    Ok(out)
}

/// A file the app was built with, from its assets (Plenty Budget's text reader models, fetched by the app's build
/// and pinned by SHA-256 in `plenty-ocr`): its bytes, at most `max` of them. Works without the screen too.
pub fn asset(phone: &Phone, name: &str, max: usize) -> Result<Vec<u8>, String> {
    phone.with(
        "a file the app was built with couldn't be read",
        |env, context| {
            let assets = env
                .call_method(
                    context,
                    "getAssets",
                    "()Landroid/content/res/AssetManager;",
                    &[],
                )?
                .l()?;
            let jname = env.new_string(name)?;
            let stream = env
                .call_method(
                    &assets,
                    "open",
                    "(Ljava/lang/String;)Ljava/io/InputStream;",
                    &[JValue::Object(&jname)],
                )?
                .l()?;
            let buf = env.new_byte_array(64 * 1024)?;
            let mut out: Vec<u8> = Vec::new();
            let mut chunk = vec![0i8; 64 * 1024];
            loop {
                let n = env
                    .call_method(&stream, "read", "([B)I", &[JValue::Object(&buf)])?
                    .i()?;
                if n < 0 || out.len() > max {
                    break;
                }
                let n = usize::try_from(n).unwrap_or(0).min(chunk.len());
                if let Some(part) = chunk.get_mut(..n) {
                    env.get_byte_array_region(&buf, 0, part)?;
                    out.extend(part.iter().map(|b| *b as u8));
                }
            }
            env.call_method(&stream, "close", "()V", &[])?;
            out.truncate(max);
            Ok(out)
        },
    )
}

/// Writes over what's at a picked address.
pub fn write(phone: &Phone, address: &str, bytes: &[u8]) -> Result<(), String> {
    open(phone, address, "wt")?
        .write_all(bytes)
        .map_err(|e| format!("the file couldn't be written ({e})"))
}

/// Android's share sheet with `words` (a note, a link).
pub fn share_text(phone: &Phone, title: &str, words: &str) -> Result<(), String> {
    phone.with_screen("the share sheet couldn't be opened", |env, a| {
        let action = env.new_string("android.intent.action.SEND")?;
        let i = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        let mime = env.new_string("text/plain")?;
        env.call_method(
            &i,
            "setType",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&mime)],
        )?;
        let (k, v) = (
            env.new_string("android.intent.extra.TEXT")?,
            env.new_string(words)?,
        );
        env.call_method(
            &i,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&k), JValue::Object(&v)],
        )?;
        let t = env.new_string(title)?;
        let chooser = env
            .call_static_method(
                "android/content/Intent",
                "createChooser",
                "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                &[JValue::Object(&i), JValue::Object(&t)],
            )?
            .l()?;
        env.call_method(
            a,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&chooser)],
        )?;
        Ok(())
    })
}

/// How long a shared file is kept for the app it went to (the Kotlin `PlentyFileProvider.KEEP_MS`): it can be a full,
/// unlocked copy of everything, so it doesn't stay.
const KEEP: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

fn shared_dir(phone: &Phone) -> Option<std::path::PathBuf> {
    Some(phone.cache()?.join("plenty"))
}

/// Removes shared files older than a day. Never fails.
pub fn sweep(phone: &Phone) {
    let Some(dir) = shared_dir(phone) else { return };
    let Ok(list) = std::fs::read_dir(dir) else {
        return;
    };
    for e in list.flatten() {
        let old = e
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > KEEP);
        if old {
            let p = e.path();
            let _ = if p.is_dir() {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            };
        }
    }
}

/// Empties the shared folder whatever its files' age (Plenty Core 0.35.2, C4): when Lock the data on this phone
/// goes on, no plain copy made for another app stays behind. Never fails.
pub fn clear_shared(phone: &Phone) {
    let Some(dir) = shared_dir(phone) else { return };
    let Ok(list) = std::fs::read_dir(dir) else {
        return;
    };
    for e in list.flatten() {
        let p = e.path();
        let _ = if p.is_dir() {
            std::fs::remove_dir_all(p)
        } else {
            std::fs::remove_file(p)
        };
    }
}

/// The shared folder itself (the cache's `plenty` folder), made when missing: where [`plenty_store::Store::plain_copy`]
/// puts a kept file's plain copy for another app (Plenty Core 0.35.2). Older shared files are swept first.
pub fn shared_folder(phone: &Phone) -> Option<std::path::PathBuf> {
    sweep(phone);
    let dir = shared_dir(phone)?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// A file in the shared folder (the cache's `plenty` folder), ready to write and then share with [`share_file`]. Its
/// name keeps only letters, digits, `.`, `_` and `-`, as the Kotlin's. Older shared files are swept first.
pub fn shared_file(phone: &Phone, name: &str) -> Option<std::path::PathBuf> {
    sweep(phone);
    let dir = shared_dir(phone)?;
    std::fs::create_dir_all(&dir).ok()?;
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(dir.join(safe))
}

/// Android's share sheet with a file made by [`shared_file`] (an export, Send once): the app it goes to may read it.
pub fn share_file(
    phone: &Phone,
    path: &std::path::Path,
    mime: &str,
    title: &str,
) -> Result<(), String> {
    // Share privately and plain file names, as the app's switches say (Plenty Core 0.33.0, crate::privacy_round)
    let one = [(path.to_path_buf(), mime.to_string())];
    match crate::privacy_round::prepared(&one).first() {
        Some((p, m)) => share_one(phone, p, m, title),
        None => share_one(phone, path, mime, title),
    }
}

/// [`share_file`] once Share privately and plain names are done.
fn share_one(phone: &Phone, path: &std::path::Path, mime: &str, title: &str) -> Result<(), String> {
    let path = path.to_string_lossy().into_owned();
    phone.with_screen("the share sheet couldn't be opened", |env, a| {
        let fp = class(env, a, "androidx.core.content.FileProvider")?;
        let pkg = env
            .call_method(a, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        let pkg = text(env, &pkg)?;
        let authority = env.new_string(format!("{pkg}.plentyfiles"))?;
        let p = env.new_string(&path)?;
        let file = env.new_object(
            "java/io/File",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&p)],
        )?;
        let uri = env
            .call_static_method(
                &fp,
                "getUriForFile",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/io/File;)Landroid/net/Uri;",
                &[
                    JValue::Object(a),
                    JValue::Object(&authority),
                    JValue::Object(&file),
                ],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.SEND")?;
        let i = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        let m = env.new_string(mime)?;
        env.call_method(
            &i,
            "setType",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&m)],
        )?;
        let k = env.new_string("android.intent.extra.STREAM")?;
        env.call_method(
            &i,
            "putExtra",
            "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;",
            &[JValue::Object(&k), JValue::Object(&uri)],
        )?;
        // the app it goes to may read it (Intent.FLAG_GRANT_READ_URI_PERMISSION), through the share sheet too
        let label = env.new_string("")?;
        let clip = env
            .call_static_method(
                "android/content/ClipData",
                "newRawUri",
                "(Ljava/lang/CharSequence;Landroid/net/Uri;)Landroid/content/ClipData;",
                &[JValue::Object(&label), JValue::Object(&uri)],
            )?
            .l()?;
        env.call_method(
            &i,
            "setClipData",
            "(Landroid/content/ClipData;)V",
            &[JValue::Object(&clip)],
        )?;
        env.call_method(
            &i,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(1)],
        )?;
        let t = env.new_string(title)?;
        let chooser = env
            .call_static_method(
                "android/content/Intent",
                "createChooser",
                "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                &[JValue::Object(&i), JValue::Object(&t)],
            )?
            .l()?;
        env.call_method(
            a,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&chooser)],
        )?;
        Ok(())
    })
}

/// A file made by [`shared_file`] as a `content://` address other apps may be given (the app's `plentyfiles`).
fn file_uri<'a>(
    env: &mut JNIEnv<'a>,
    a: &JObject<'_>,
    path: &str,
) -> jni::errors::Result<JObject<'a>> {
    let fp = class(env, a, "androidx.core.content.FileProvider")?;
    let pkg = env
        .call_method(a, "getPackageName", "()Ljava/lang/String;", &[])?
        .l()?;
    let pkg = text(env, &pkg)?;
    let authority = env.new_string(format!("{pkg}.plentyfiles"))?;
    let p = env.new_string(path)?;
    let file = env.new_object(
        "java/io/File",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&p)],
    )?;
    env.call_static_method(
        &fp,
        "getUriForFile",
        "(Landroid/content/Context;Ljava/lang/String;Ljava/io/File;)Landroid/net/Uri;",
        &[
            JValue::Object(a),
            JValue::Object(&authority),
            JValue::Object(&file),
        ],
    )?
    .l()
}

/// Android's share sheet with several files made by [`shared_file`] (branch `warranty-core`: Plenty Warranty's Send
/// its files and sharing selected receipts), each with its type; the app they go to may read them.
pub fn share_files(
    phone: &Phone,
    files: &[(std::path::PathBuf, String)],
    title: &str,
) -> Result<(), String> {
    // Share privately and plain file names, as the app's switches say (Plenty Core 0.33.0, crate::privacy_round)
    let files = &crate::privacy_round::prepared(files)[..];
    if let [(path, mime)] = files {
        return share_one(phone, path, mime, title);
    }
    let all: Vec<(String, String)> = files
        .iter()
        .map(|(p, m)| (p.to_string_lossy().into_owned(), m.clone()))
        .collect();
    let same = all
        .first()
        .map(|(_, m)| m.clone())
        .filter(|m| all.iter().all(|(_, x)| x == m));
    let mime = same.unwrap_or_else(|| "*/*".into());
    phone.with_screen("the share sheet couldn't be opened", |env, a| {
        let list = env.new_object("java/util/ArrayList", "()V", &[])?;
        let label = env.new_string("")?;
        let mut clip: Option<JObject<'_>> = None;
        for (path, _) in &all {
            let uri = file_uri(env, a, path)?;
            env.call_method(
                &list,
                "add",
                "(Ljava/lang/Object;)Z",
                &[JValue::Object(&uri)],
            )?;
            match &clip {
                None => {
                    clip = Some(
                        env.call_static_method(
                            "android/content/ClipData",
                            "newRawUri",
                            "(Ljava/lang/CharSequence;Landroid/net/Uri;)Landroid/content/ClipData;",
                            &[JValue::Object(&label), JValue::Object(&uri)],
                        )?
                        .l()?,
                    );
                }
                Some(c) => {
                    let item = env.new_object(
                        "android/content/ClipData$Item",
                        "(Landroid/net/Uri;)V",
                        &[JValue::Object(&uri)],
                    )?;
                    env.call_method(
                        c,
                        "addItem",
                        "(Landroid/content/ClipData$Item;)V",
                        &[JValue::Object(&item)],
                    )?;
                }
            }
        }
        let action = env.new_string("android.intent.action.SEND_MULTIPLE")?;
        let i = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        let m = env.new_string(&mime)?;
        env.call_method(
            &i,
            "setType",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&m)],
        )?;
        let k = env.new_string("android.intent.extra.STREAM")?;
        env.call_method(
            &i,
            "putParcelableArrayListExtra",
            "(Ljava/lang/String;Ljava/util/ArrayList;)Landroid/content/Intent;",
            &[JValue::Object(&k), JValue::Object(&list)],
        )?;
        if let Some(c) = &clip {
            env.call_method(
                &i,
                "setClipData",
                "(Landroid/content/ClipData;)V",
                &[JValue::Object(c)],
            )?;
        }
        env.call_method(
            &i,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(1)],
        )?;
        let t = env.new_string(title)?;
        let chooser = env
            .call_static_method(
                "android/content/Intent",
                "createChooser",
                "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                &[JValue::Object(&i), JValue::Object(&t)],
            )?
            .l()?;
        env.call_method(
            a,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&chooser)],
        )?;
        Ok(())
    })
}

/// Opens a file made by [`shared_file`] in another app that shows it (branch `warranty-core`: the receipt viewer's
/// Open in another app, for a Word document or a HEIC photo); an error in plain words when no app can.
pub fn open_file(phone: &Phone, path: &std::path::Path, mime: &str) -> Result<(), String> {
    let path = path.to_string_lossy().into_owned();
    phone.with_screen("No app on this phone opens that file", |env, a| {
        let uri = file_uri(env, a, &path)?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let i = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        let m = env.new_string(mime)?;
        env.call_method(
            &i,
            "setDataAndType",
            "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&uri), JValue::Object(&m)],
        )?;
        env.call_method(
            &i,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(1)],
        )?;
        env.call_method(
            a,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&i)],
        )?;
        Ok(())
    })
}

fn link_intent<'a>(env: &mut JNIEnv<'a>, link: &str) -> jni::errors::Result<JObject<'a>> {
    // an email address or a text message goes to its app (SENDTO), a phone number to the dial screen (DIAL: ready to
    // call, never calling by itself), anything else to whatever opens it (VIEW)
    let lower = link.to_ascii_lowercase();
    let action =
        if lower.starts_with("mailto:") || lower.starts_with("smsto:") || lower.starts_with("sms:")
        {
            "android.intent.action.SENDTO"
        } else if lower.starts_with("tel:") {
            "android.intent.action.DIAL"
        } else {
            "android.intent.action.VIEW"
        };
    let a = env.new_string(action)?;
    let u = uri(env, link)?;
    env.new_object(
        "android/content/Intent",
        "(Ljava/lang/String;Landroid/net/Uri;)V",
        &[JValue::Object(&a), JValue::Object(&u)],
    )
}

/// Whether some app on the phone opens `link` (an email address, a web page), without opening it.
pub fn can_open(phone: &Phone, link: &str) -> bool {
    phone
        .with("the link couldn't be checked", |env, c| {
            let i = link_intent(env, link)?;
            let pm = env
                .call_method(
                    c,
                    "getPackageManager",
                    "()Landroid/content/pm/PackageManager;",
                    &[],
                )?
                .l()?;
            let found = env
                .call_method(
                    &pm,
                    "resolveActivity",
                    "(Landroid/content/Intent;I)Landroid/content/pm/ResolveInfo;",
                    &[JValue::Object(&i), JValue::Int(0)],
                )?
                .l()?;
            Ok(!found.is_null())
        })
        .unwrap_or(false)
}

/// Opens `link` in the app that takes it (Send feedback's email, a web page). An error when no app does.
pub fn open_link(phone: &Phone, link: &str) -> Result<(), String> {
    phone.with_screen("no app here opens that", |env, a| {
        let i = link_intent(env, link)?;
        env.call_method(
            a,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&i)],
        )?;
        Ok(())
    })
}

/// Copies `text` to the clipboard (a tool's answer when it's tapped). Android 13 and later show their own "Copied".
pub fn copy_text(phone: &Phone, label: &str, text: &str) -> Result<(), String> {
    phone.with("it couldn't be copied", |env, c| {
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
        env.call_method(
            &cm,
            "setPrimaryClip",
            "(Landroid/content/ClipData;)V",
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    })
}

/// Copies something sensitive (a code, a password, a card number): marked so Android's own preview and keyboards
/// don't show it (the privacy round). Start a `plenty_privacy::clipboard::ClipTimer` after, and call
/// [`clear_copied`] when it's due.
pub fn copy_sensitive(phone: &Phone, label: &str, text: &str) -> Result<(), String> {
    let ok = phone.with("it couldn't be copied", |env, c| {
        let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyClip")?;
        let (l, t) = (env.new_string(label)?, env.new_string(text)?);
        env.call_static_method(
            &cls,
            "copySensitive",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Z",
            &[JValue::Object(c), JValue::Object(&l), JValue::Object(&t)],
        )?
        .z()
    })?;
    if ok {
        Ok(())
    } else {
        Err("it couldn't be copied".into())
    }
}

/// What [`clear_copied`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleared {
    /// The app's copy was cleared.
    Yes,
    /// Something else is on the clipboard now: left alone (the timer can stop).
    NotOurs,
    /// Android didn't let the app look (it's in the background): try again when it's in front.
    Later,
}

/// Clears the clipboard if it still holds what [`copy_sensitive`] put there.
pub fn clear_copied(phone: &Phone) -> Cleared {
    let n = phone
        .with("the clipboard couldn't be cleared", |env, c| {
            let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentyClip")?;
            env.call_static_method(
                &cls,
                "clearCopied",
                "(Landroid/content/Context;)I",
                &[JValue::Object(c)],
            )?
            .i()
        })
        .unwrap_or(-1);
    match n {
        1 => Cleared::Yes,
        0 => Cleared::NotOurs,
        _ => Cleared::Later,
    }
}

/// What's on the clipboard, as text (Paste), or None. Android 12 and later show their own "pasted from" note.
pub fn paste_text(phone: &Phone) -> Option<String> {
    phone
        .with("the clipboard couldn't be read", |env, c| {
            let name = env.new_string("clipboard")?;
            let cm = env
                .call_method(
                    c,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&name)],
                )?
                .l()?;
            if cm.is_null() {
                return Ok(None);
            }
            let clip = env
                .call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?
                .l()?;
            if clip.is_null() || env.call_method(&clip, "getItemCount", "()I", &[])?.i()? < 1 {
                return Ok(None);
            }
            let item = env
                .call_method(
                    &clip,
                    "getItemAt",
                    "(I)Landroid/content/ClipData$Item;",
                    &[JValue::Int(0)],
                )?
                .l()?;
            let text = env
                .call_method(
                    &item,
                    "coerceToText",
                    "(Landroid/content/Context;)Ljava/lang/CharSequence;",
                    &[JValue::Object(c)],
                )?
                .l()?;
            if text.is_null() {
                return Ok(None);
            }
            let s = env
                .call_method(&text, "toString", "()Ljava/lang/String;", &[])?
                .l()?;
            let s: String = env.get_string(&s.into())?.into();
            // a sum is never this long; don't carry a huge clipboard about
            Ok(Some(s.chars().take(10_000).collect()))
        })
        .ok()
        .flatten()
}

/// A small tap you can feel (a key pressed), as Android's own keyboard does. Needs `android.permission.VIBRATE`.
pub fn tick(phone: &Phone) {
    feel(phone, 2);
}

/// A short beep, as a shop's scanner gives when it reads a code (Plenty Code Scanner), on the notification sound's
/// volume, so a phone on silent or vibrate stays quiet. One tone maker (`ToneGenerator`) is kept for the app's life:
/// making one each time is slow, and Android allows only a few at once.
pub fn beep(phone: &Phone) {
    static TONE: Mutex<Option<jni::objects::GlobalRef>> = Mutex::new(None);
    let _ = phone.with("the beep couldn't play", |env, _| {
        let mut kept = TONE.lock().unwrap_or_else(|e| e.into_inner());
        if kept.is_none() {
            // AudioManager.STREAM_NOTIFICATION (5), at 80 of 100
            let t = env.new_object(
                "android/media/ToneGenerator",
                "(II)V",
                &[JValue::Int(5), JValue::Int(80)],
            )?;
            *kept = Some(env.new_global_ref(&t)?);
        }
        if let Some(t) = kept.as_ref() {
            // ToneGenerator.TONE_PROP_BEEP (24), 150 ms
            env.call_method(
                t.as_obj(),
                "startTone",
                "(II)Z",
                &[JValue::Int(24), JValue::Int(150)],
            )?;
        }
        Ok(())
    });
}

/// A short, firm click you can feel (a photo taken: Plenty Camera's shutter), stronger than [`tick`]. Needs
/// `android.permission.VIBRATE`.
pub fn click(phone: &Phone) {
    feel(phone, 0);
}

/// One of Android's own short vibrations (`VibrationEffect` 2 = tick, 0 = click) from Android 10; before it, a short
/// buzz (20 ms at the phone's own strength).
fn feel(phone: &Phone, predefined: i32) {
    let modern = crate::phone::sdk(phone) >= 29;
    let _ = phone.with("the tap couldn't be felt", |env, c| {
        let name = env.new_string("vibrator")?;
        let v = env
            .call_method(
                c,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        if v.is_null() {
            return Ok(());
        }
        let effect = if modern {
            env.call_static_method(
                "android/os/VibrationEffect",
                "createPredefined",
                "(I)Landroid/os/VibrationEffect;",
                &[JValue::Int(predefined)],
            )?
            .l()?
        } else {
            env.call_static_method(
                "android/os/VibrationEffect",
                "createOneShot",
                "(JI)Landroid/os/VibrationEffect;",
                &[JValue::Long(20), JValue::Int(-1)],
            )?
            .l()?
        };
        env.call_method(
            &v,
            "vibrate",
            "(Landroid/os/VibrationEffect;)V",
            &[JValue::Object(&effect)],
        )?;
        Ok(())
    });
}

/// Opens one of Android's own settings pages: "accessibility", "notifications" (this app's), "channel:<id>" (one of
/// its notification channels), "exact_alarms" ("Alarms and reminders", Android 12 and newer), "full_screen" (alarms
/// over the lock screen, Android 14 and newer), "battery" (Android's question to let the app run unrestricted, when
/// the app declares `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`; else the battery list), "dream" (the screen saver), "sound" (the phone's sound and volume settings: an alarm volume of 0), "tts" (text-to-speech: more voices),
/// "emergency_info" (the phone's emergency information, shown on the lock screen), "nfc" (NFC on or off), "wifi"
/// (the Wi-Fi list), or "app" (this app's details, where its permissions are). A page this Android hasn't got opens
/// the app's details.
pub fn open_system(phone: &Phone, page: &str) -> Result<(), String> {
    let page = page.to_string();
    let sdk = crate::phone::sdk(phone);
    phone.with_screen("that settings page couldn't be opened", |env, a| {
        let pkg_obj = env
            .call_method(a, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        let pkg_ref = env.new_local_ref(&pkg_obj)?;
        let pkg: String = env.get_string(&JString::from(pkg_ref))?.into();
        // what to open: an action, whether it takes the package as data, and an extra channel id
        let (action, data, channel) = settings_page(&page, sdk);
        let try_open =
            |env: &mut JNIEnv<'_>, action: &str, data: bool| -> jni::errors::Result<()> {
                let act = env.new_string(action)?;
                let intent = env.new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&act)],
                )?;
                if data {
                    let u = uri(env, &format!("package:{pkg}"))?;
                    env.call_method(
                        &intent,
                        "setData",
                        "(Landroid/net/Uri;)Landroid/content/Intent;",
                        &[JValue::Object(&u)],
                    )?;
                } else {
                    let k = env.new_string("android.provider.extra.APP_PACKAGE")?;
                    env.call_method(
                        &intent,
                        "putExtra",
                        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&k), JValue::Object(&pkg_obj)],
                    )?;
                    if let Some(ch) = &channel {
                        let (k, v) = (
                            env.new_string("android.provider.extra.CHANNEL_ID")?,
                            env.new_string(ch)?,
                        );
                        env.call_method(
                            &intent,
                            "putExtra",
                            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                            &[JValue::Object(&k), JValue::Object(&v)],
                        )?;
                    }
                }
                env.call_method(
                    a,
                    "startActivity",
                    "(Landroid/content/Intent;)V",
                    &[JValue::Object(&intent)],
                )?;
                Ok(())
            };
        if try_open(env, action, data).is_ok() {
            return Ok(());
        }
        // not on this phone (or refused): the battery list, else the app's details
        let _ = env.exception_clear();
        if page == "battery"
            && try_open(
                env,
                "android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS",
                false,
            )
            .is_ok()
        {
            return Ok(());
        }
        let _ = env.exception_clear();
        try_open(env, "android.settings.APPLICATION_DETAILS_SETTINGS", true)
    })
}

/// The settings action for a page name ([`open_system`]): the action, whether the package goes as the data (else as
/// an extra), and a channel id.
fn settings_page(page: &str, sdk: i32) -> (&'static str, bool, Option<String>) {
    const DETAILS: &str = "android.settings.APPLICATION_DETAILS_SETTINGS";
    if let Some(ch) = page.strip_prefix("channel:") {
        return (
            "android.settings.CHANNEL_NOTIFICATION_SETTINGS",
            false,
            Some(ch.to_string()),
        );
    }
    match page {
        "accessibility" => ("android.settings.ACCESSIBILITY_SETTINGS", false, None),
        "notifications" => ("android.settings.APP_NOTIFICATION_SETTINGS", false, None),
        "exact_alarms" if sdk >= 31 => {
            ("android.settings.REQUEST_SCHEDULE_EXACT_ALARM", true, None)
        }
        "full_screen" if sdk >= 34 => (
            "android.settings.MANAGE_APP_USE_FULL_SCREEN_INTENT",
            true,
            None,
        ),
        "battery" => (
            "android.settings.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
            true,
            None,
        ),
        "dream" => ("android.settings.DREAM_SETTINGS", false, None),
        // Plenty Code Scanner: NFC switched off; Wi-Fi on phones older than Android 11
        "nfc" => ("android.settings.NFC_SETTINGS", false, None),
        "wifi" => ("android.settings.WIFI_SETTINGS", false, None),
        "sound" => ("android.settings.SOUND_SETTINGS", false, None),
        // which apps may sound through Do Not Disturb (branch weather-core)
        "notification_policy" => (
            "android.settings.NOTIFICATION_POLICY_ACCESS_SETTINGS",
            false,
            None,
        ),
        // the phone's location switch (branch weather-core)
        "location" => ("android.settings.LOCATION_SOURCE_SETTINGS", false, None),
        "tts" => ("com.android.settings.TTS_SETTINGS", false, None),
        // the phone's own emergency information, what the lock screen shows (Talk's emergency contacts, branch
        // talk-core)
        "emergency_info" => ("android.settings.EDIT_EMERGENCY_INFO", false, None),
        _ => (DETAILS, true, None),
    }
}

/// Hide from screenshots: the app's screens show blank in the recent apps view and in screenshots while `on`. A
/// screen kept secure by [`crate::screen::secure_while`] (an ID card) stays secure while it's open, whatever this says.
pub fn secure_screen(phone: &Phone, on: bool) -> Result<(), String> {
    let on = crate::screen::note_setting(on);
    phone.with_screen("Hide from screenshots couldn't be changed", |env, a| {
        let cls = class(env, a, "org.plentysoftware.shell.PlentyScreen")?;
        env.call_static_method(
            &cls,
            "secure",
            "(Landroid/app/Activity;Z)V",
            &[JValue::Object(a), JValue::Bool(u8::from(on))],
        )?;
        Ok(())
    })
}

/// Starts noticing screenshots on the open screen (Android 14 and newer, `Activity.ScreenCaptureCallback`; the app's
/// manifest declares `DETECT_SCREEN_CAPTURE`). Call it when the screen starts. Plenty Core 0.11.0.
pub fn watch_screenshots(phone: &Phone) -> Result<(), String> {
    phone.with_screen("Screenshots couldn't be watched", |env, a| {
        let cls = class(env, a, "org.plentysoftware.shell.PlentyScreen")?;
        env.call_static_method(
            &cls,
            "watch",
            "(Landroid/app/Activity;)V",
            &[JValue::Object(a)],
        )?;
        Ok(())
    })
}

/// Whether someone tried a screenshot since the last time this was asked (then it's forgotten). Always false on
/// Android 13 and older, which don't say; ask [`can_notice_screenshots`] to know which.
pub fn screenshot_tried(phone: &Phone) -> bool {
    phone
        .with_screen("Screenshots couldn't be checked", |env, a| {
            let cls = class(env, a, "org.plentysoftware.shell.PlentyScreen")?;
            env.call_static_method(&cls, "takeTried", "()Z", &[])?.z()
        })
        .unwrap_or(false)
}

/// Allow screenshot once (Plenty Core 0.34.8; Declan's feedback 2, the Standard 5.0.0 §0c C14): when the screenshot
/// notice's Allow screenshot once is chosen, takes the one screenshot by itself (the notice has closed), lets it
/// through Hide from screenshots and saves it with the phone's screenshots as `<name>_<time>.png`, then blocks
/// screenshots again. Nothing is taken while a screen is held out of screenshots ([`crate::screen::secure_while`]).
/// [`screenshot_once_saved`] says how it went.
pub fn screenshot_once(phone: &Phone, name: &str) -> Result<(), String> {
    phone.with_screen("The screenshot couldn't be taken", |env, a| {
        let cls = class(env, a, "org.plentysoftware.shell.PlentyScreen")?;
        let name = env.new_string(name)?;
        env.call_static_method(
            &cls,
            "snapOnce",
            "(Landroid/app/Activity;Ljava/lang/String;)V",
            &[JValue::Object(a), JValue::Object(&name)],
        )?;
        Ok(())
    })
}

/// How the last [`screenshot_once`] went: `None` while it's being taken, `Some(true)` saved, `Some(false)` not taken
/// (no room, or a screen held out of screenshots).
pub fn screenshot_once_saved(phone: &Phone) -> Option<bool> {
    phone
        .with_screen("The screenshot couldn't be checked", |env, a| {
            let cls = class(env, a, "org.plentysoftware.shell.PlentyScreen")?;
            env.call_static_method(&cls, "snapState", "()I", &[])?.i()
        })
        .ok()
        .and_then(|state| match state {
            0 => None,
            s => Some(s > 0),
        })
}

/// Whether this phone says when a screenshot is tried (Android 14 and newer). When it doesn't, the app asks the
/// screenshot question once, the first time Privacy and security opens.
pub fn can_notice_screenshots(phone: &Phone) -> bool {
    crate::phone::sdk(phone) >= 34
}

const DIR: &str = "vnd.android.document/directory";
const DC: &str = "android/provider/DocumentsContract";

/// One thing in a picked folder.
struct Doc {
    id: String,
    name: String,
    dir: bool,
    len: u64,
    modified: i64,
}

/// A picked folder (`Pick::Folder`) as the folder sync's and backups' [`Folder`].
pub struct TreeFolder<'a> {
    phone: &'a Phone,
    tree: String,
}

fn io(e: String) -> std::io::Error {
    std::io::Error::other(e)
}

impl<'a> TreeFolder<'a> {
    /// The folder at a picked folder's address.
    pub fn new(phone: &'a Phone, tree: &str) -> TreeFolder<'a> {
        TreeFolder {
            phone,
            tree: tree.to_string(),
        }
    }

    fn root(&self) -> Result<String, String> {
        self.phone.with("the folder couldn't be reached", |env, _| {
            let t = uri(env, &self.tree)?;
            let id = env
                .call_static_method(
                    DC,
                    "getTreeDocumentId",
                    "(Landroid/net/Uri;)Ljava/lang/String;",
                    &[JValue::Object(&t)],
                )?
                .l()?;
            text(env, &id)
        })
    }

    /// The address of one of its things.
    fn doc(env: &mut JNIEnv<'_>, tree: &str, id: &str) -> jni::errors::Result<String> {
        let t = uri(env, tree)?;
        let i = env.new_string(id)?;
        let u = env
            .call_static_method(
                DC,
                "buildDocumentUriUsingTree",
                "(Landroid/net/Uri;Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&t), JValue::Object(&i)],
            )?
            .l()?;
        text(env, &u)
    }

    fn children(&self, parent: &str) -> Result<Vec<Doc>, String> {
        self.phone.with("the folder couldn't be listed", |env, c| {
            let t = uri(env, &self.tree)?;
            let p = env.new_string(parent)?;
            let kids = env.call_static_method(DC, "buildChildDocumentsUriUsingTree", "(Landroid/net/Uri;Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&t), JValue::Object(&p)])?.l()?;
            let cols = ["document_id", "_display_name", "mime_type", "_size", "last_modified"];
            let arr = env.new_object_array(5, "java/lang/String", JObject::null())?;
            for (i, col) in (0..).zip(cols) {
                let s = env.new_string(col)?;
                env.set_object_array_element(&arr, i, &s)?;
            }
            let cr = resolver(env, c)?;
            let cur = env
                .call_method(&cr, "query", "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;", &[JValue::Object(&kids), JValue::Object(&arr), JValue::Object(&JObject::null()), JValue::Object(&JObject::null()), JValue::Object(&JObject::null())])?
                .l()?;
            let mut out = Vec::new();
            if cur.is_null() {
                return Ok(out);
            }
            while env.call_method(&cur, "moveToNext", "()Z", &[])?.z()? {
                let s = |env: &mut JNIEnv<'_>, i: i32| -> jni::errors::Result<String> {
                    let o = env.call_method(&cur, "getString", "(I)Ljava/lang/String;", &[JValue::Int(i)])?.l()?;
                    text(env, &o)
                };
                let (id, name, mime) = (s(env, 0)?, s(env, 1)?, s(env, 2)?);
                let len = env.call_method(&cur, "getLong", "(I)J", &[JValue::Int(3)])?.j()?;
                let modified = env.call_method(&cur, "getLong", "(I)J", &[JValue::Int(4)])?.j()?;
                out.push(Doc { id, name, dir: mime == DIR, len: u64::try_from(len).unwrap_or(0), modified });
            }
            env.call_method(&cur, "close", "()V", &[])?;
            Ok(out)
        })
    }

    /// The folder's id for `sub` (or itself), made when `make` is true and it's missing.
    fn dir(&self, sub: Option<&str>, make: bool) -> Result<Option<String>, String> {
        let root = self.root()?;
        let Some(sub) = sub else {
            return Ok(Some(root));
        };
        if let Some(d) = self
            .children(&root)?
            .into_iter()
            .find(|d| d.dir && d.name == sub)
        {
            return Ok(Some(d.id));
        }
        if !make {
            return Ok(None);
        }
        self.create(&root, DIR, sub).map(Some)
    }

    /// Makes a thing in `parent`; gives its id.
    fn create(&self, parent: &str, mime: &str, name: &str) -> Result<String, String> {
        self.phone.with("the file couldn't be made", |env, c| {
            let p = Self::doc(env, &self.tree, parent)?;
            let p = uri(env, &p)?;
            let cr = resolver(env, c)?;
            let (m, n) = (env.new_string(mime)?, env.new_string(name)?);
            let made = env
                .call_static_method(DC, "createDocument", "(Landroid/content/ContentResolver;Landroid/net/Uri;Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&cr), JValue::Object(&p), JValue::Object(&m), JValue::Object(&n)])?
                .l()?;
            if made.is_null() {
                return Err(jni::errors::Error::NullPtr("createDocument"));
            }
            let id = env.call_static_method(DC, "getDocumentId", "(Landroid/net/Uri;)Ljava/lang/String;", &[JValue::Object(&made)])?.l()?;
            text(env, &id)
        })
    }

    fn find(&self, sub: Option<&str>, name: &str) -> Result<Option<(String, Doc)>, String> {
        let Some(dir) = self.dir(sub, false)? else {
            return Ok(None);
        };
        Ok(self
            .children(&dir)?
            .into_iter()
            .find(|d| !d.dir && d.name == name)
            .map(|d| (dir, d)))
    }

    fn address(&self, id: &str) -> Result<String, String> {
        self.phone.with("the file couldn't be reached", |env, _| {
            Self::doc(env, &self.tree, id)
        })
    }
}

impl Folder for TreeFolder<'_> {
    fn list(&self, sub: Option<&str>) -> std::io::Result<Vec<Listed>> {
        let Some(dir) = self.dir(sub, false).map_err(io)? else {
            return Ok(Vec::new());
        };
        Ok(self
            .children(&dir)
            .map_err(io)?
            .into_iter()
            .filter(|d| !d.dir)
            .map(|d| Listed {
                name: d.name,
                modified: d.modified,
                len: d.len,
            })
            .collect())
    }

    fn read(&self, sub: Option<&str>, name: &str) -> std::io::Result<Box<dyn Read>> {
        let (_, d) = self
            .find(sub, name)
            .map_err(io)?
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        Ok(Box::new(
            open(self.phone, &self.address(&d.id).map_err(io)?, "r").map_err(io)?,
        ))
    }

    fn write(&self, sub: Option<&str>, name: &str) -> std::io::Result<Box<dyn Write>> {
        let (id, mode) = match self.find(sub, name).map_err(io)? {
            Some((_, d)) => (d.id, "wt"),
            None => {
                let dir = self
                    .dir(sub, true)
                    .map_err(io)?
                    .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
                (
                    self.create(&dir, "application/octet-stream", name)
                        .map_err(io)?,
                    "w",
                )
            }
        };
        Ok(Box::new(
            open(self.phone, &self.address(&id).map_err(io)?, mode).map_err(io)?,
        ))
    }

    fn remove(&self, sub: Option<&str>, name: &str) -> std::io::Result<()> {
        let Some((_, d)) = self.find(sub, name).map_err(io)? else {
            return Ok(());
        };
        let address = self.address(&d.id).map_err(io)?;
        self.phone
            .with("the file couldn't be removed", |env, c| {
                let u = uri(env, &address)?;
                let cr = resolver(env, c)?;
                env.call_static_method(
                    DC,
                    "deleteDocument",
                    "(Landroid/content/ContentResolver;Landroid/net/Uri;)Z",
                    &[JValue::Object(&cr), JValue::Object(&u)],
                )?
                .z()
            })
            .map_err(io)
            .map(|_| ())
    }
}

/// A folder the person picked (`Pick::Folder`) as a whole [`plenty_store::tree::Tree`]: folders inside folders, read,
/// written, renamed and deleted through Android's document providers (Plenty Notes' notes folder, branch
/// `notes-core`). Files are made as `application/octet-stream`, so a provider keeps the name as given (`Pasta.md`,
/// never `Pasta.md.txt`). Each step walks from the top by name, as the Kotlin `DocumentFile.findFile` did.
pub struct DocTree<'a> {
    folder: TreeFolder<'a>,
}

fn not_there() -> std::io::Error {
    std::io::Error::from(std::io::ErrorKind::NotFound)
}

fn bad_place(path: &str) -> std::io::Result<()> {
    if plenty_store::tree::safe(path) {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "that isn't a place in the folder",
        ))
    }
}

impl<'a> DocTree<'a> {
    /// The tree at a picked folder's address (`content://…/tree/…`).
    pub fn new(phone: &'a Phone, tree: &str) -> DocTree<'a> {
        DocTree {
            folder: TreeFolder::new(phone, tree),
        }
    }

    /// Whether this app may still write to the folder: its permission was kept (also across an update from the
    /// Kotlin app with the same ID) and the folder is there. When it isn't, the app says to pick it again.
    pub fn can_write(&self) -> bool {
        let Ok(root) = self.folder.root() else {
            return false;
        };
        let Ok(address) = self.folder.address(&root) else {
            return false;
        };
        self.folder
            .phone
            .with("the folder couldn't be checked", |env, c| {
                let u = uri(env, &address)?;
                // Intent.FLAG_GRANT_WRITE_URI_PERMISSION; PackageManager.PERMISSION_GRANTED is 0
                let r = env
                    .call_method(
                        c,
                        "checkCallingOrSelfUriPermission",
                        "(Landroid/net/Uri;I)I",
                        &[JValue::Object(&u), JValue::Int(2)],
                    )?
                    .i()?;
                Ok(r == 0)
            })
            .unwrap_or(false)
            && self.folder.children(&root).is_ok()
    }

    /// The folder's name as the person sees it (Settings › Notes folder), or None.
    pub fn name(&self) -> Option<String> {
        let root = self.folder.root().ok()?;
        let address = self.folder.address(&root).ok()?;
        display_name(self.folder.phone, &address)
    }

    /// The document at a path (the top for `""`).
    fn find(&self, path: &str) -> std::io::Result<Option<Doc>> {
        bad_place(path)?;
        let root = self.folder.root().map_err(io)?;
        let mut here = Doc {
            id: root,
            name: String::new(),
            dir: true,
            len: 0,
            modified: 0,
        };
        if path.is_empty() {
            return Ok(Some(here));
        }
        for part in path.split('/') {
            if !here.dir {
                return Ok(None);
            }
            match self
                .folder
                .children(&here.id)
                .map_err(io)?
                .into_iter()
                .find(|d| d.name == part)
            {
                Some(d) => here = d,
                None => return Ok(None),
            }
        }
        Ok(Some(here))
    }

    /// The folder's id at a path, made (with the folders it's in) when missing.
    fn make(&self, path: &str) -> std::io::Result<String> {
        bad_place(path)?;
        let mut id = self.folder.root().map_err(io)?;
        if path.is_empty() {
            return Ok(id);
        }
        for part in path.split('/') {
            let found = self
                .folder
                .children(&id)
                .map_err(io)?
                .into_iter()
                .find(|d| d.name == part);
            id = match found {
                Some(d) if d.dir => d.id,
                Some(_) => return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists)),
                None => self.folder.create(&id, DIR, part).map_err(io)?,
            };
        }
        Ok(id)
    }

    fn delete(&self, id: &str) -> std::io::Result<()> {
        let address = self.folder.address(id).map_err(io)?;
        self.folder
            .phone
            .with("it couldn't be deleted", |env, c| {
                let u = uri(env, &address)?;
                let cr = resolver(env, c)?;
                env.call_static_method(
                    DC,
                    "deleteDocument",
                    "(Landroid/content/ContentResolver;Landroid/net/Uri;)Z",
                    &[JValue::Object(&cr), JValue::Object(&u)],
                )?
                .z()
            })
            .map_err(io)
            .map(|_| ())
    }
}

fn entry_of(d: Doc) -> plenty_store::tree::Entry {
    plenty_store::tree::Entry {
        name: d.name,
        dir: d.dir,
        size: if d.dir { 0 } else { d.len },
        modified: d.modified,
    }
}

impl plenty_store::tree::Tree for DocTree<'_> {
    fn list(&self, dir: &str) -> std::io::Result<Vec<plenty_store::tree::Entry>> {
        match self.find(dir)? {
            Some(d) if d.dir => Ok(self
                .folder
                .children(&d.id)
                .map_err(io)?
                .into_iter()
                .map(entry_of)
                .collect()),
            _ => Ok(Vec::new()),
        }
    }

    fn info(&self, path: &str) -> Option<plenty_store::tree::Entry> {
        self.find(path).ok().flatten().map(entry_of)
    }

    fn read(&self, path: &str) -> std::io::Result<Box<dyn Read + '_>> {
        let d = self.find(path)?.filter(|d| !d.dir).ok_or_else(not_there)?;
        let address = self.folder.address(&d.id).map_err(io)?;
        Ok(Box::new(
            open(self.folder.phone, &address, "r").map_err(io)?,
        ))
    }

    fn write(&self, path: &str) -> std::io::Result<Box<dyn Write + '_>> {
        if path.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the top isn't a file",
            ));
        }
        let (id, mode) = match self.find(path)? {
            Some(d) if !d.dir => (d.id, "wt"),
            Some(_) => return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists)),
            None => {
                let dir = self.make(plenty_store::tree::parent(path))?;
                let name = plenty_store::tree::name(path);
                (
                    self.folder
                        .create(&dir, "application/octet-stream", name)
                        .map_err(io)?,
                    "w",
                )
            }
        };
        let address = self.folder.address(&id).map_err(io)?;
        Ok(Box::new(
            open(self.folder.phone, &address, mode).map_err(io)?,
        ))
    }

    fn remove(&self, path: &str) -> std::io::Result<()> {
        match self.find(path)? {
            Some(d) if !d.dir => self.delete(&d.id),
            _ => Ok(()),
        }
    }

    fn remove_dir(&self, path: &str) -> std::io::Result<()> {
        if path.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the top can't be deleted",
            ));
        }
        match self.find(path)? {
            Some(d) if d.dir => self.delete(&d.id),
            _ => Ok(()),
        }
    }

    fn make_dir(&self, path: &str) -> std::io::Result<()> {
        self.make(path).map(|_| ())
    }

    fn rename(&self, from: &str, to: &str) -> std::io::Result<()> {
        if self.find(to)?.is_some() {
            return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
        }
        let d = self.find(from)?.filter(|d| !d.dir).ok_or_else(not_there)?;
        if plenty_store::tree::parent(from) != plenty_store::tree::parent(to) {
            // another folder: copied, then the old one deleted (moveDocument isn't in every provider)
            {
                let mut r = self.read(from)?;
                let mut w = self.write(to)?;
                std::io::copy(&mut r, &mut w)?;
                w.flush()?;
            }
            return self.delete(&d.id);
        }
        let address = self.folder.address(&d.id).map_err(io)?;
        let name = plenty_store::tree::name(to).to_string();
        self.folder
            .phone
            .with("it couldn't be renamed", |env, c| {
                let u = uri(env, &address)?;
                let cr = resolver(env, c)?;
                let n = env.new_string(&name)?;
                let renamed = env
                    .call_static_method(
                        DC,
                        "renameDocument",
                        "(Landroid/content/ContentResolver;Landroid/net/Uri;Ljava/lang/String;)Landroid/net/Uri;",
                        &[JValue::Object(&cr), JValue::Object(&u), JValue::Object(&n)],
                    )?
                    .l()?;
                if renamed.is_null() {
                    return Err(jni::errors::Error::NullPtr("renameDocument"));
                }
                Ok(())
            })
            .map_err(io)
    }
}
