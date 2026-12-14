//! Links handed in by other apps (Share, Open with, a file in an extra; the Kotlin `PlentyInbound`). An app can read
//! its own private storage and its own content providers, so such a link from another app would have it open, import,
//! show or send its own private files on that app's behalf. Every door that takes a link asks [`allowed`] first.
//! Refused: `file://` links into the app's own storage (its data folder, and `Android/data/<app>` in shared storage),
//! and `content://` links to any of the app's own providers.
//!
//! **Files handed in** (branch `wallet-core`; Wallet's .pkpass, PDF tickets, screenshots, backups and spreadsheets):
//! [`handed`] gives the files the app was opened with (Open with, `ACTION_VIEW`; Share, `ACTION_SEND` and
//! `ACTION_SEND_MULTIPLE`), each already through [`allowed`], with its type and name; [`read_handed`] reads one with a
//! size limit ([`read_capped`]). Which types an app takes is its own manifest's `<intent-filter>`s (docs/SHELL.md).
//!
//! ```
//! use plenty_shell::inbound::is_private_path;
//! let roots = ["/data/user/0/org.plentysoftware.notes".to_string()];
//! assert!(is_private_path("org.plentysoftware.notes", &roots, "/data/user/0/org.plentysoftware.notes/files/x"));
//! assert!(is_private_path("org.plentysoftware.notes", &roots, "/sdcard/Download/../../data/user/0/org.plentysoftware.notes/a"));
//! assert!(!is_private_path("org.plentysoftware.notes", &roots, "/sdcard/Download/a.zip"));
//! ```

use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// The most files taken from one share (a share of 500 screenshots takes the first 20).
pub const MAX_HANDED: usize = 20;

/// One file another app handed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handed {
    /// Its address (`content://…`, or an older app's `file://…`), already through [`allowed`].
    pub address: String,
    /// Its type as Android or the sending app gives it (`application/pdf`, `image/png`), lower case, or "".
    pub mime: String,
    /// Its name as shown (`boarding-pass.pkpass`), or the last part of its address.
    pub name: String,
}

impl Handed {
    /// The name's ending, lower case and without the dot ("pkpass"), or "".
    ///
    /// ```
    /// use plenty_shell::inbound::Handed;
    /// let h = Handed { address: "content://x/1".into(), mime: "".into(), name: "Flight.PKPASS".into() };
    /// assert_eq!(h.ending(), "pkpass");
    /// ```
    pub fn ending(&self) -> String {
        self.name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .filter(|e| !e.is_empty() && e.len() <= 10)
            .unwrap_or_default()
    }
}

/// The last part of an address, as a name when the sending app gives none ("" when there's none).
///
/// ```
/// use plenty_shell::inbound::name_from_address;
/// assert_eq!(name_from_address("file:///sdcard/Download/ticket.pdf"), "ticket.pdf");
/// assert_eq!(name_from_address("content://media/external/images/12?x=1"), "12");
/// ```
pub fn name_from_address(address: &str) -> String {
    address
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|n| !n.contains(':'))
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect()
}

/// Why a handed-in file couldn't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadProblem {
    /// Bigger than the app takes.
    TooBig,
    /// Gone, refused or unreadable.
    Unreadable,
}

impl ReadProblem {
    /// What to tell the person.
    pub fn words(self) -> &'static str {
        match self {
            ReadProblem::TooBig => "That file is too big to open here.",
            ReadProblem::Unreadable => "Couldn't open that file.",
        }
    }
}

/// Everything `reader` gives, up to `max` bytes; [`ReadProblem::TooBig`] when there's more.
pub fn read_capped(reader: &mut dyn Read, max: u64) -> Result<Vec<u8>, ReadProblem> {
    let mut out = Vec::new();
    reader
        .take(max.saturating_add(1))
        .read_to_end(&mut out)
        .map_err(|_| ReadProblem::Unreadable)?;
    if out.len() as u64 > max {
        return Err(ReadProblem::TooBig);
    }
    Ok(out)
}

/// `path` with `.` and `..` worked out as written (no links followed).
fn lexical(path: &str) -> String {
    let mut out = PathBuf::new();
    for c in Path::new(path).components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out.to_string_lossy().into_owned()
}

/// Whether `path` is inside the app `package`'s own storage (`roots`), as written, with `..` worked out, and with
/// links followed where it exists. Anything under `/data/user/<n>/<package>` or `/data/user_de/<n>/<package>` is.
pub fn is_private_path(package: &str, roots: &[String], path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let mut candidates = vec![path.to_string(), lexical(path)];
    if let Ok(p) = std::fs::canonicalize(path) {
        candidates.push(p.to_string_lossy().into_owned());
    }
    let candidates: Vec<String> = candidates
        .into_iter()
        .map(|c| c.trim_end_matches('/').to_string())
        .collect();
    let under_user = |p: &str| {
        let mut parts = p.split('/');
        matches!((parts.next(), parts.next(), parts.next(), parts.next(), parts.next()), (Some(""), Some("data"), Some("user" | "user_de"), Some(n), Some(pkg)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && pkg == package)
    };
    if candidates.iter().any(|c| under_user(c)) {
        return true;
    }
    let roots: Vec<String> = roots
        .iter()
        .map(|r| r.trim_end_matches('/').to_string())
        .filter(|r| !r.is_empty())
        .collect();
    candidates.iter().any(|p| {
        roots
            .iter()
            .any(|r| p == r || p.starts_with(&format!("{r}/")))
    })
}

/// The app's own storage folders, each also with links followed (the Kotlin `privateRoots`).
#[cfg(target_os = "android")]
fn roots(phone: &crate::phone::Phone, package: &str) -> Vec<String> {
    use jni::objects::{JObject, JString, JValue};
    let path_of =
        |env: &mut jni::JNIEnv<'_>, file: &JObject<'_>| -> jni::errors::Result<Option<String>> {
            if file.is_null() {
                return Ok(None);
            }
            let s: JString = env
                .call_method(file, "getAbsolutePath", "()Ljava/lang/String;", &[])?
                .l()?
                .into();
            let out: String = env.get_string(&s)?.into();
            Ok(Some(out))
        };
    let mut out = vec![
        format!("/data/data/{package}"),
        format!("/data/user/0/{package}"),
        format!("/data/user_de/0/{package}"),
    ];
    let found = phone.with("the app's folders couldn't be found", |env, c| {
        let mut found = Vec::new();
        let info = env
            .call_method(
                c,
                "getApplicationInfo",
                "()Landroid/content/pm/ApplicationInfo;",
                &[],
            )?
            .l()?;
        let data: JString = env
            .get_field(&info, "dataDir", "Ljava/lang/String;")?
            .l()?
            .into();
        if !data.is_null() {
            found.push(env.get_string(&data)?.into());
        }
        let files = env
            .call_method(c, "getFilesDir", "()Ljava/io/File;", &[])?
            .l()?;
        let parent = env
            .call_method(&files, "getParentFile", "()Ljava/io/File;", &[])?
            .l()?;
        found.extend(path_of(env, &parent)?);
        let ext = env
            .call_method(
                c,
                "getExternalFilesDir",
                "(Ljava/lang/String;)Ljava/io/File;",
                &[JValue::Object(&JObject::null())],
            )?
            .l()?;
        if !ext.is_null() {
            let parent = env
                .call_method(&ext, "getParentFile", "()Ljava/io/File;", &[])?
                .l()?;
            found.extend(path_of(env, &parent)?);
        }
        let storage = env
            .call_static_method(
                "android/os/Environment",
                "getExternalStorageDirectory",
                "()Ljava/io/File;",
                &[],
            )?
            .l()?;
        if let Some(s) = path_of(env, &storage)? {
            found.push(format!("{s}/Android/data/{package}"));
        }
        Ok(found)
    });
    out.extend(found.unwrap_or_default());
    let linked: Vec<String> = out
        .iter()
        .filter_map(|r| std::fs::canonicalize(r).ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    out.extend(linked);
    out.sort();
    out.dedup();
    out
}

/// May a link from another app be opened? (None is fine: there's nothing to open.) A provider this app can't place
/// is refused rather than guessed at.
#[cfg(target_os = "android")]
pub fn allowed(phone: &crate::phone::Phone, uri: Option<&str>) -> bool {
    use jni::objects::{JString, JValue};
    let Some(uri) = uri else { return true };
    let Some(package) = phone
        .with("the app couldn't be named", |env, c| {
            let n: JString = env
                .call_method(c, "getPackageName", "()Ljava/lang/String;", &[])?
                .l()?
                .into();
            let s: String = env.get_string(&n)?.into();
            Ok(s)
        })
        .ok()
    else {
        return false;
    };
    let lower = uri.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("file://") {
        let path = &uri[uri.len() - rest.len()..];
        // Uri.getPath: the part after the authority, with %-escapes as written (refusing on any doubt)
        let path = path.split(['?', '#']).next().unwrap_or("");
        let path = if path.starts_with('/') {
            path.to_string()
        } else {
            path.find('/')
                .map(|i| path[i..].to_string())
                .unwrap_or_default()
        };
        if path.contains('%') {
            return false;
        }
        return !is_private_path(&package, &roots(phone, &package), &path);
    }
    if let Some(rest) = lower.strip_prefix("content://") {
        let authority = &uri[uri.len() - rest.len()..]
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("");
        if authority.is_empty() {
            return true;
        }
        if authority.starts_with(&package) {
            return false;
        }
        let owner = phone.with("the provider couldn't be placed", |env, c| {
            let pm = env
                .call_method(
                    c,
                    "getPackageManager",
                    "()Landroid/content/pm/PackageManager;",
                    &[],
                )?
                .l()?;
            let a = env.new_string(authority)?;
            let info = env
                .call_method(
                    &pm,
                    "resolveContentProvider",
                    "(Ljava/lang/String;I)Landroid/content/pm/ProviderInfo;",
                    &[JValue::Object(&a), JValue::Int(0)],
                )?
                .l()?;
            if info.is_null() {
                return Ok(None);
            }
            let p: JString = env
                .get_field(&info, "packageName", "Ljava/lang/String;")?
                .l()?
                .into();
            let s: String = env.get_string(&p)?.into();
            Ok(Some(s))
        });
        return match owner {
            Ok(Some(p)) => p != package,
            Ok(None) => true,
            Err(_) => false,
        };
    }
    true
}

/// May a file path from another app (an extra) be opened?
#[cfg(target_os = "android")]
pub fn allowed_path(phone: &crate::phone::Phone, path: Option<&str>) -> bool {
    let Some(path) = path else { return true };
    let package = phone
        .files()
        .and_then(|f| {
            f.parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    !is_private_path(&package, &roots(phone, &package), path)
}

#[cfg(target_os = "android")]
mod handed_in {
    use jni::objects::{JObject, JValue};
    use jni::JNIEnv;

    use super::{allowed, name_from_address, read_capped, Handed, ReadProblem, MAX_HANDED};
    use crate::phone::Phone;

    fn text(env: &mut JNIEnv<'_>, o: &JObject<'_>) -> jni::errors::Result<Option<String>> {
        if o.is_null() {
            return Ok(None);
        }
        let s = env
            .call_method(o, "toString", "()Ljava/lang/String;", &[])?
            .l()?;
        if s.is_null() {
            return Ok(None);
        }
        let s: String = env.get_string(&s.into())?.into();
        Ok(Some(s))
    }

    /// The addresses (and the intent's own type) the app's screen was opened with.
    fn addresses(phone: &Phone) -> (Vec<String>, String) {
        phone
            .with_screen("the files handed in couldn't be read", |env, a| {
                let intent = env
                    .call_method(a, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                if intent.is_null() {
                    return Ok((Vec::new(), String::new()));
                }
                let action = env
                    .call_method(&intent, "getAction", "()Ljava/lang/String;", &[])?
                    .l()?;
                let action = text(env, &action)?.unwrap_or_default();
                let kind = env
                    .call_method(&intent, "getType", "()Ljava/lang/String;", &[])?
                    .l()?;
                let kind = text(env, &kind)?.unwrap_or_default();
                let mut out = Vec::new();
                let stream = env.new_string("android.intent.extra.STREAM")?;
                match action.as_str() {
                    "android.intent.action.VIEW" => {
                        let d = env
                            .call_method(&intent, "getData", "()Landroid/net/Uri;", &[])?
                            .l()?;
                        out.extend(text(env, &d)?);
                    }
                    "android.intent.action.SEND" => {
                        let d = env
                            .call_method(
                                &intent,
                                "getParcelableExtra",
                                "(Ljava/lang/String;)Landroid/os/Parcelable;",
                                &[JValue::Object(&stream)],
                            )?
                            .l()?;
                        out.extend(text(env, &d)?);
                    }
                    "android.intent.action.SEND_MULTIPLE" => {
                        let list = env
                            .call_method(
                                &intent,
                                "getParcelableArrayListExtra",
                                "(Ljava/lang/String;)Ljava/util/ArrayList;",
                                &[JValue::Object(&stream)],
                            )?
                            .l()?;
                        if !list.is_null() {
                            let n = env.call_method(&list, "size", "()I", &[])?.i()?;
                            for i in 0..n.clamp(0, MAX_HANDED as i32) {
                                let d = env
                                    .call_method(
                                        &list,
                                        "get",
                                        "(I)Ljava/lang/Object;",
                                        &[JValue::Int(i)],
                                    )?
                                    .l()?;
                                out.extend(text(env, &d)?);
                            }
                        }
                    }
                    _ => {}
                }
                Ok((out, kind))
            })
            .unwrap_or_default()
    }

    fn type_of(phone: &Phone, address: &str) -> Option<String> {
        phone
            .with("the file's type couldn't be read", |env, c| {
                let s = env.new_string(address)?;
                let u = env
                    .call_static_method(
                        "android/net/Uri",
                        "parse",
                        "(Ljava/lang/String;)Landroid/net/Uri;",
                        &[JValue::Object(&s)],
                    )?
                    .l()?;
                let cr = env
                    .call_method(
                        c,
                        "getContentResolver",
                        "()Landroid/content/ContentResolver;",
                        &[],
                    )?
                    .l()?;
                let t = env
                    .call_method(
                        &cr,
                        "getType",
                        "(Landroid/net/Uri;)Ljava/lang/String;",
                        &[JValue::Object(&u)],
                    )?
                    .l()?;
                text(env, &t)
            })
            .ok()
            .flatten()
    }

    /// The files the app was opened with (Open with, Share, Share several), each through [`allowed`] (one into the
    /// app's own storage or providers is left out), with its type and name; at most [`MAX_HANDED`]. Empty for a plain
    /// open. Needs the app open.
    pub fn handed(phone: &Phone) -> Vec<Handed> {
        let (all, intent_type) = addresses(phone);
        all.into_iter()
            .filter(|a| {
                let l = a.to_ascii_lowercase();
                (l.starts_with("content://") || l.starts_with("file://")) && allowed(phone, Some(a))
            })
            .take(MAX_HANDED)
            .map(|address| {
                let mime = type_of(phone, &address)
                    .unwrap_or_else(|| intent_type.clone())
                    .to_ascii_lowercase();
                let name = crate::files::display_name(phone, &address)
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| name_from_address(&address));
                Handed {
                    address,
                    mime,
                    name,
                }
            })
            .collect()
    }

    /// Reads a handed-in file, up to `max` bytes (Wallet: a .pkpass up to 10 MB, a PDF up to 30 MB).
    pub fn read_handed(phone: &Phone, file: &Handed, max: u64) -> Result<Vec<u8>, ReadProblem> {
        if !allowed(phone, Some(&file.address)) {
            return Err(ReadProblem::Unreadable);
        }
        let mut f =
            crate::files::open_read(phone, &file.address).map_err(|_| ReadProblem::Unreadable)?;
        read_capped(&mut f, max)
    }
}

#[cfg(target_os = "android")]
pub use handed_in::{handed, read_handed};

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
    fn private_paths_as_the_kotlin() {
        let pkg = "org.plentysoftware.notes";
        let roots = vec!["/storage/emulated/0/Android/data/org.plentysoftware.notes".to_string()];
        assert!(is_private_path(
            pkg,
            &roots,
            "/data/user_de/10/org.plentysoftware.notes/x"
        ));
        assert!(is_private_path(
            pkg,
            &roots,
            "/storage/emulated/0/Android/data/org.plentysoftware.notes"
        ));
        assert!(is_private_path(
            pkg,
            &roots,
            "/storage/emulated/0/Android/data/org.plentysoftware.notes/files/a"
        ));
        // a neighbour whose name starts the same isn't this app
        assert!(!is_private_path(
            pkg,
            &roots,
            "/storage/emulated/0/Android/data/org.plentysoftware.notesbackup/a"
        ));
        assert!(!is_private_path(
            pkg,
            &roots,
            "/data/user/0/org.plentysoftware.todo/files/a"
        ));
        assert!(!is_private_path(pkg, &roots, ""));
        // .. worked out even where nothing exists
        assert!(is_private_path(
            pkg,
            &roots,
            "/storage/emulated/0/Download/../Android/data/org.plentysoftware.notes/x"
        ));
    }

    #[test]
    fn a_link_into_the_app_is_caught() {
        let dir = std::env::temp_dir().join(format!("plenty-inbound-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app/files")).unwrap();
        std::fs::create_dir_all(dir.join("shared")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("app/files"), dir.join("shared/innocent")).unwrap();
        let root = std::fs::canonicalize(dir.join("app"))
            .unwrap()
            .to_string_lossy()
            .into_owned();
        #[cfg(unix)]
        assert!(is_private_path(
            "x",
            &[root],
            dir.join("shared/innocent").to_str().unwrap()
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reading_with_a_limit() {
        let data = vec![7u8; 1000];
        assert_eq!(read_capped(&mut &data[..], 1000).unwrap().len(), 1000);
        assert_eq!(read_capped(&mut &data[..], 999), Err(ReadProblem::TooBig));
        assert_eq!(read_capped(&mut &data[..0], 0).unwrap(), Vec::<u8>::new());
        struct Broken;
        impl std::io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("gone"))
            }
        }
        assert_eq!(read_capped(&mut Broken, 10), Err(ReadProblem::Unreadable));
    }

    #[test]
    fn names_and_endings() {
        assert_eq!(name_from_address("content://"), "");
        assert_eq!(
            name_from_address("content://com.x/doc/a%20b.pdf"),
            "a%20b.pdf"
        );
        let h = |n: &str| Handed {
            address: String::new(),
            mime: String::new(),
            name: n.into(),
        };
        assert_eq!(h("pass.pkpasses").ending(), "pkpasses");
        assert_eq!(h("noending").ending(), "");
        assert_eq!(h("weird.").ending(), "");
    }
}
