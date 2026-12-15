//! A folder of the person's own things that other apps can open too (Plenty Notes' notes folder): folders inside
//! folders, files read and written a piece at a time, renamed, moved and deleted. The app works on the [`Tree`]
//! trait; [`DirTree`] is a plain folder (the folder inside the app, and tests), and `plenty-shell`'s `DocTree` is a
//! folder the person picked through Android's document providers (Nextcloud, Syncthing, Dropbox, a memory card).
//!
//! Paths are relative, with `/` between folders (`Recipes/.attachments/photo.jpg`); `""` is the top. A path with an
//! empty part, `.` or `..` is refused, so nothing from outside (a shared note's folder name, a .zip) reaches past the
//! folder.
//!
//! ```
//! use plenty_store::tree::{DirTree, Tree, read_to_string, write_all};
//! let dir = tempfile::tempdir().unwrap();
//! let t = DirTree::new(dir.path());
//! write_all(&t, "Recipes/Pasta.md", b"# Pasta").unwrap();
//! assert_eq!(read_to_string(&t, "Recipes/Pasta.md", 1024).unwrap(), "# Pasta");
//! t.rename("Recipes/Pasta.md", "Dinner/Pasta.md").unwrap();
//! assert!(t.info("Recipes/Pasta.md").is_none());
//! assert_eq!(t.list("Dinner").unwrap()[0].name, "Pasta.md");
//! ```

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// One thing in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its name (no folders).
    pub name: String,
    /// A folder, not a file.
    pub dir: bool,
    /// Its size in bytes (0 for a folder).
    pub size: u64,
    /// When it last changed, in milliseconds since 1970 (0 when not known).
    pub modified: i64,
}

/// A folder tree (see the module).
pub trait Tree {
    /// What's in a folder (`""` for the top). A folder that isn't there has nothing in it.
    fn list(&self, dir: &str) -> io::Result<Vec<Entry>>;
    /// A file's details, or None when it isn't there.
    fn info(&self, path: &str) -> Option<Entry>;
    /// Opens a file to read.
    fn read(&self, path: &str) -> io::Result<Box<dyn Read + '_>>;
    /// Opens a file to write, making it (and its folders) when it isn't there, or replacing what was in it.
    fn write(&self, path: &str) -> io::Result<Box<dyn Write + '_>>;
    /// Deletes a file (nothing when it isn't there).
    fn remove(&self, path: &str) -> io::Result<()>;
    /// Deletes a folder and everything in it (nothing when it isn't there; never the top).
    fn remove_dir(&self, path: &str) -> io::Result<()>;
    /// Makes a folder (and the folders it's in).
    fn make_dir(&self, path: &str) -> io::Result<()>;
    /// Moves or renames a file. The new place must be free. Copies then deletes where the folder can't move.
    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        if self.info(to).is_some() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        {
            let mut r = self.read(from)?;
            let mut w = self.write(to)?;
            io::copy(&mut r, &mut w)?;
            w.flush()?;
        }
        self.remove(from)
    }
    /// Sets when a file last changed, where the folder allows it (a picked folder doesn't). Whether it was set.
    fn set_modified(&self, _path: &str, _ms: i64) -> bool {
        false
    }
}

/// Whether a path is one a tree takes: relative, no empty part, no `.` or `..` (`""`, the top, is fine).
///
/// ```
/// use plenty_store::tree::safe;
/// assert!(safe("Recipes/Pasta.md") && safe(""));
/// assert!(!safe("../x") && !safe("/etc") && !safe("a//b") && !safe("a/./b"));
/// ```
pub fn safe(path: &str) -> bool {
    path.is_empty()
        || path
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != ".." && !p.contains('\\'))
}

fn refuse(path: &str) -> io::Result<()> {
    if safe(path) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "that isn't a place in the folder",
        ))
    }
}

/// A whole file, refusing one bigger than `max` bytes.
pub fn read_all(tree: &dyn Tree, path: &str, max: u64) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    tree.read(path)?
        .take(max.saturating_add(1))
        .read_to_end(&mut out)?;
    if out.len() as u64 > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "it's too big"));
    }
    Ok(out)
}

/// A whole text file (bytes that aren't UTF-8 become �), refusing one bigger than `max` bytes.
pub fn read_to_string(tree: &dyn Tree, path: &str, max: u64) -> io::Result<String> {
    read_all(tree, path, max).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// The first `max` bytes of a file, as text (a note's start for the list and search).
pub fn read_start(tree: &dyn Tree, path: &str, max: u64) -> io::Result<String> {
    let mut out = Vec::new();
    tree.read(path)?.take(max).read_to_end(&mut out)?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Writes a whole file.
pub fn write_all(tree: &dyn Tree, path: &str, bytes: &[u8]) -> io::Result<()> {
    let mut w = tree.write(path)?;
    w.write_all(bytes)?;
    w.flush()
}

/// The folder part of a path (`""` at the top).
///
/// ```
/// assert_eq!(plenty_store::tree::parent("a/b/c.md"), "a/b");
/// assert_eq!(plenty_store::tree::parent("c.md"), "");
/// ```
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map(|(p, _)| p).unwrap_or("")
}

/// A path's name (after the last `/`).
pub fn name(path: &str) -> &str {
    path.rsplit_once('/').map(|(_, n)| n).unwrap_or(path)
}

/// `dir` and `name` joined (`name` alone at the top).
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// A plain folder on disk as a [`Tree`].
#[derive(Debug, Clone)]
pub struct DirTree(PathBuf);

impl DirTree {
    /// The tree at this folder (made when first written to).
    pub fn new(dir: &Path) -> DirTree {
        DirTree(dir.to_path_buf())
    }

    /// The folder on disk.
    pub fn dir(&self) -> &Path {
        &self.0
    }

    fn at(&self, path: &str) -> io::Result<PathBuf> {
        refuse(path)?;
        Ok(if path.is_empty() {
            self.0.clone()
        } else {
            self.0.join(path)
        })
    }
}

fn millis(m: &std::fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

fn entry(name: String, m: &std::fs::Metadata) -> Entry {
    Entry {
        name,
        dir: m.is_dir(),
        size: if m.is_dir() { 0 } else { m.len() },
        modified: millis(m),
    }
}

impl Tree for DirTree {
    fn list(&self, dir: &str) -> io::Result<Vec<Entry>> {
        let d = self.at(dir)?;
        if !d.is_dir() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for e in std::fs::read_dir(d)?.flatten() {
            if let (Ok(m), Some(n)) = (e.metadata(), e.file_name().to_str()) {
                out.push(entry(n.to_string(), &m));
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    fn info(&self, path: &str) -> Option<Entry> {
        let p = self.at(path).ok()?;
        let m = std::fs::metadata(&p).ok()?;
        Some(entry(name(path).to_string(), &m))
    }

    fn read(&self, path: &str) -> io::Result<Box<dyn Read + '_>> {
        let p = self.at(path)?;
        if p.is_dir() {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        Ok(Box::new(std::fs::File::open(p)?))
    }

    fn write(&self, path: &str) -> io::Result<Box<dyn Write + '_>> {
        if path.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the top isn't a file",
            ));
        }
        let p = self.at(path)?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        Ok(Box::new(std::fs::File::create(p)?))
    }

    fn remove(&self, path: &str) -> io::Result<()> {
        let p = self.at(path)?;
        match std::fs::remove_file(p) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    fn remove_dir(&self, path: &str) -> io::Result<()> {
        if path.is_empty() {
            return refuse("..");
        }
        let p = self.at(path)?;
        match std::fs::remove_dir_all(p) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    fn make_dir(&self, path: &str) -> io::Result<()> {
        std::fs::create_dir_all(self.at(path)?)
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        let (f, t) = (self.at(from)?, self.at(to)?);
        if t.exists() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        if let Some(d) = t.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::rename(f, t)
    }

    fn set_modified(&self, path: &str, ms: i64) -> bool {
        let (Ok(p), Ok(ms)) = (self.at(path), u64::try_from(ms)) else {
            return false;
        };
        let when = std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms);
        std::fs::File::options()
            .write(true)
            .open(p)
            .and_then(|f| f.set_modified(when))
            .is_ok()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_folder_does_everything_a_notes_folder_needs() {
        let d = tempfile::tempdir().unwrap();
        let t = DirTree::new(d.path());
        assert!(t.list("").unwrap().is_empty());
        assert!(t.list("Nowhere").unwrap().is_empty());
        write_all(&t, "a.md", b"one").unwrap();
        write_all(&t, "Work/.attachments/p.jpg", &[1, 2, 3]).unwrap();
        t.make_dir("Empty/Inside").unwrap();
        let top = t.list("").unwrap();
        assert_eq!(
            top.iter()
                .map(|e| (e.name.as_str(), e.dir))
                .collect::<Vec<_>>(),
            [("Empty", true), ("Work", true), ("a.md", false)]
        );
        assert_eq!(t.info("Work/.attachments/p.jpg").unwrap().size, 3);
        // replacing what's in a file
        write_all(&t, "a.md", b"two!").unwrap();
        assert_eq!(read_to_string(&t, "a.md", 100).unwrap(), "two!");
        assert!(read_all(&t, "a.md", 3).is_err());
        assert_eq!(read_start(&t, "a.md", 2).unwrap(), "tw");
        // moving and the place being taken
        write_all(&t, "b.md", b"b").unwrap();
        assert_eq!(
            t.rename("a.md", "b.md").unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        t.rename("a.md", "Work/a.md").unwrap();
        assert!(t.info("a.md").is_none());
        // the copy-then-delete way gives the same
        Tree::rename(&CopyOnly(&t), "Work/a.md", "Empty/a.md").unwrap();
        assert_eq!(read_to_string(&t, "Empty/a.md", 100).unwrap(), "two!");
        assert!(t.set_modified("Empty/a.md", 1_700_000_000_000));
        assert_eq!(t.info("Empty/a.md").unwrap().modified, 1_700_000_000_000);
        t.remove("Empty/a.md").unwrap();
        t.remove("Empty/a.md").unwrap();
        t.remove_dir("Work").unwrap();
        assert!(t.info("Work/.attachments/p.jpg").is_none());
        // nothing reaches outside, and the top can't go
        assert!(t.read("../x").is_err());
        assert!(t.write("a/../../x").is_err());
        assert!(t.write("").is_err());
        assert!(t.remove_dir("").is_err());
        assert_eq!(parent("x"), "");
        assert_eq!(join("", "x"), "x");
        assert_eq!(join("a", "x"), "a/x");
        assert_eq!(name("a/b/x.md"), "x.md");
    }

    /// A tree that can't move files itself, to try the trait's own rename.
    struct CopyOnly<'a>(&'a DirTree);
    impl Tree for CopyOnly<'_> {
        fn list(&self, dir: &str) -> io::Result<Vec<Entry>> {
            self.0.list(dir)
        }
        fn info(&self, path: &str) -> Option<Entry> {
            self.0.info(path)
        }
        fn read(&self, path: &str) -> io::Result<Box<dyn Read + '_>> {
            self.0.read(path)
        }
        fn write(&self, path: &str) -> io::Result<Box<dyn Write + '_>> {
            self.0.write(path)
        }
        fn remove(&self, path: &str) -> io::Result<()> {
            self.0.remove(path)
        }
        fn remove_dir(&self, path: &str) -> io::Result<()> {
            self.0.remove_dir(path)
        }
        fn make_dir(&self, path: &str) -> io::Result<()> {
            self.0.make_dir(path)
        }
    }
}
