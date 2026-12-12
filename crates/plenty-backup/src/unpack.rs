//! Where a zip's entries may go when unpacked (the Kotlin `PlentyZip`): inside the folder they're unpacked into, and
//! nowhere else (no "zip slip").
//!
//! ```
//! use std::path::Path;
//! use plenty_backup::unpack::target;
//! let into = Path::new("/tmp/plenty-unpack");
//! assert_eq!(target(into, "notes/a.json"), Some(into.join("notes/a.json")));
//! assert_eq!(target(into, "../../etc/passwd"), None);
//! assert_eq!(target(into, "/etc/passwd"), None);
//! ```

use std::path::{Component, Path, PathBuf};

/// An entry name that could never be inside the folder: absolute, or with a NUL in it.
pub fn is_bad_name(name: &str) -> bool {
    name.starts_with('/') || name.starts_with('\\') || name.contains('\0')
}

/// Where entry `name` goes in `folder`, or `None` if it would land outside it. `..` is followed as written; a link
/// already in the folder that points outside is caught by [`is_inside`] once it exists.
pub fn target(folder: &Path, name: &str) -> Option<PathBuf> {
    if is_bad_name(name) {
        return None;
    }
    let mut depth = 0usize;
    let mut out = folder.to_path_buf();
    for c in Path::new(name).components() {
        match c {
            Component::Normal(part) => {
                depth += 1;
                out.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir => {
                depth = depth.checked_sub(1)?;
                out.pop();
            }
            // a root or a Windows drive in the middle of a name
            _ => return None,
        }
    }
    (depth > 0).then_some(out)
}

/// Whether `path` is inside `folder` once links are followed (both must exist; anything that can't be checked is
/// outside).
pub fn is_inside(folder: &Path, path: &Path) -> bool {
    match (folder.canonicalize(), path.canonicalize()) {
        (Ok(root), Ok(p)) => p == root || p.starts_with(&root),
        _ => false,
    }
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
    fn names_that_escape_are_refused() {
        let f = Path::new("/x/in");
        for bad in [
            "../a",
            "a/../../b",
            "/abs",
            "\\abs",
            "a\0b",
            "",
            ".",
            "a/..",
        ] {
            assert_eq!(target(f, bad), None, "{bad:?}");
        }
        assert_eq!(target(f, "a/./b/../c"), Some(PathBuf::from("/x/in/a/c")));
    }

    #[test]
    fn a_link_out_of_the_folder_is_caught() {
        let dir = std::env::temp_dir().join(format!("plenty-unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in")).unwrap();
        std::fs::create_dir_all(dir.join("out")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("out"), dir.join("in/link")).unwrap();
        assert!(is_inside(&dir.join("in"), &dir.join("in")));
        #[cfg(unix)]
        assert!(!is_inside(&dir.join("in"), &dir.join("in/link")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
