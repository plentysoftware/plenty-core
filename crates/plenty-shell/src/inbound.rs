//! Links handed in by other apps (Share, Open with, a file in an extra; the Kotlin `PlentyInbound`). An app can read
//! its own private storage and its own content providers, so such a link from another app would have it open, import,
//! show or send its own private files on that app's behalf. Every door that takes a link asks [`allowed`] first.
//! Refused: `file://` links into the app's own storage (its data folder, and `Android/data/<app>` in shared storage),
//! and `content://` links to any of the app's own providers.
//!
//! ```
//! use plenty_shell::inbound::is_private_path;
//! let roots = ["/data/user/0/org.plentysoftware.notes".to_string()];
//! assert!(is_private_path("org.plentysoftware.notes", &roots, "/data/user/0/org.plentysoftware.notes/files/x"));
//! assert!(is_private_path("org.plentysoftware.notes", &roots, "/sdcard/Download/../../data/user/0/org.plentysoftware.notes/a"));
//! assert!(!is_private_path("org.plentysoftware.notes", &roots, "/sdcard/Download/a.zip"));
//! ```

use std::path::{Component, Path, PathBuf};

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
}
