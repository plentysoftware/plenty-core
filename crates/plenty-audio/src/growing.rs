//! A sound file still coming in (a song streamed from a server), read while it arrives. The network writes into a
//! [`Writer`]; [`Reader`]s read the same file at their own place, waiting for bytes that haven't come yet, so
//! [`crate::decode::Decoder::from_reader`] plays a song as it downloads, and seeking back is free. When every reader
//! is gone the writer's next write fails (the download stops), and when both ends are gone the file is removed.
//!
//! ```
//! use std::io::{Read, Write};
//! let dir = std::env::temp_dir().join(format!("plenty-growing-doc-{}", std::process::id()));
//! let (mut w, mut r) = plenty_audio::growing::create(&dir.join("song.part")).unwrap();
//! w.write_all(b"abc").unwrap();
//! w.finish();
//! let mut got = Vec::new();
//! r.read_to_end(&mut got).unwrap();
//! assert_eq!(got, b"abc");
//! # let _ = std::fs::remove_dir_all(&dir);
//! ```

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long a reader waits for the next bytes before giving up (the server stopped sending).
pub const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Debug, Default)]
struct State {
    have: u64,
    total: Option<u64>,
    done: bool,
    failed: Option<String>,
    readers: usize,
}

#[derive(Debug)]
struct Shared {
    path: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Makes the file (and its folder) and gives its writer and a first reader.
pub fn create(path: &Path) -> io::Result<(Writer, Reader)> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = File::create(path)?;
    let shared = Arc::new(Shared {
        path: path.to_path_buf(),
        state: Mutex::new(State::default()),
        changed: Condvar::new(),
    });
    let w = Writer {
        file,
        shared: shared.clone(),
        ended: false,
    };
    let r = Reader::new(shared)?;
    Ok((w, r))
}

/// The network's end: what it writes becomes readable straight away.
#[derive(Debug)]
pub struct Writer {
    file: File,
    shared: Arc<Shared>,
    ended: bool,
}

impl Writer {
    /// The whole size, once the server says it.
    pub fn set_total(&self, total: Option<u64>) {
        self.shared.lock().total = total;
        self.shared.changed.notify_all();
    }

    /// Whether anyone still reads (false: the song was skipped; stop downloading).
    pub fn wanted(&self) -> bool {
        self.shared.lock().readers > 0
    }

    /// Everything has come.
    pub fn finish(mut self) {
        self.end(None);
    }

    /// The download failed: readers get this once they reach the end of what came.
    pub fn fail(mut self, why: &str) {
        self.end(Some(why.to_string()));
    }

    fn end(&mut self, why: Option<String>) {
        if self.ended {
            return;
        }
        self.ended = true;
        let _ = self.file.flush();
        {
            let mut s = self.shared.lock();
            s.done = true;
            s.failed = why;
            if s.failed.is_none() {
                s.total = Some(s.have);
            }
        }
        self.shared.changed.notify_all();
    }

    /// Another reader of the same file, from its start.
    pub fn reader(&self) -> io::Result<Reader> {
        Reader::new(self.shared.clone())
    }
}

impl Write for Writer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if !self.wanted() {
            return Err(io::Error::other("nobody is listening any more"));
        }
        let n = self.file.write(buf)?;
        self.shared.lock().have += n as u64;
        self.shared.changed.notify_all();
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        // dropped without finish or fail: the download stopped part of the way
        self.end(Some("the download stopped".into()));
    }
}

/// A reader: waits for bytes that haven't come yet (at most [`PATIENCE`] without any arriving).
#[derive(Debug)]
pub struct Reader {
    file: File,
    pos: u64,
    shared: Arc<Shared>,
    patience: Duration,
}

impl Reader {
    fn new(shared: Arc<Shared>) -> io::Result<Reader> {
        let file = File::open(&shared.path)?;
        shared.lock().readers += 1;
        Ok(Reader {
            file,
            pos: 0,
            shared,
            patience: PATIENCE,
        })
    }

    /// Waits this long at most for new bytes (tests).
    pub fn with_patience(mut self, patience: Duration) -> Reader {
        self.patience = patience;
        self
    }

    /// The whole size, when known (the server said, or everything came).
    pub fn total(&self) -> Option<u64> {
        self.shared.lock().total
    }

    /// Waits until `want` bytes from the start have come (or the end, or a failure); the bytes there now.
    fn wait_for(&self, want: u64) -> io::Result<u64> {
        let mut s = self.shared.lock();
        let mut since = Instant::now();
        let mut last = s.have;
        loop {
            if s.have >= want || s.done {
                if s.have < want {
                    if let Some(why) = &s.failed {
                        return Err(io::Error::other(why.clone()));
                    }
                }
                return Ok(s.have);
            }
            let (g, _) = self
                .shared
                .changed
                .wait_timeout(s, Duration::from_millis(250))
                .unwrap_or_else(|e| e.into_inner());
            s = g;
            if s.have != last {
                last = s.have;
                since = Instant::now();
            } else if since.elapsed() >= self.patience {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the server stopped sending",
                ));
            }
        }
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let have = self.wait_for(self.pos + 1)?;
        if have <= self.pos {
            return Ok(0);
        }
        let n = buf.len().min((have - self.pos) as usize);
        self.file.seek(SeekFrom::Start(self.pos))?;
        let got = self.file.read(buf.get_mut(..n).unwrap_or(&mut []))?;
        self.pos += got as u64;
        Ok(got)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => n as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => {
                // the end is known once the server says or everything has come
                let total = match self.total() {
                    Some(t) => t,
                    None => {
                        self.wait_for(u64::MAX)?;
                        self.total().unwrap_or(0)
                    }
                };
                total as i128 + d as i128
            }
        };
        if at < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "before the start",
            ));
        }
        self.pos = at as u64;
        Ok(self.pos)
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let mut s = self.shared.lock();
        s.readers = s.readers.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("plenty-growing-{name}-{}", std::process::id()))
    }

    #[test]
    fn reads_while_it_arrives_and_seeks_back() {
        let d = dir("arrive");
        let (mut w, mut r) = create(&d.join("a.part")).unwrap();
        let t = std::thread::spawn(move || {
            for i in 0..10u8 {
                w.write_all(&[i; 100]).unwrap();
                std::thread::sleep(Duration::from_millis(5));
            }
            w.finish();
        });
        let mut all = Vec::new();
        r.read_to_end(&mut all).unwrap();
        t.join().unwrap();
        assert_eq!(all.len(), 1000);
        assert_eq!(all[950], 9);
        assert_eq!(r.seek(SeekFrom::End(-100)).unwrap(), 900);
        assert_eq!(r.seek(SeekFrom::Start(150)).unwrap(), 150);
        let mut b = [0u8; 1];
        r.read_exact(&mut b).unwrap();
        assert_eq!(b[0], 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_failed_download_ends_the_reader_and_a_dropped_reader_stops_the_download() {
        let d = dir("fail");
        let (mut w, mut r) = create(&d.join("b.part")).unwrap();
        w.write_all(b"12345").unwrap();
        w.fail("no network");
        let mut got = Vec::new();
        assert!(r.read_to_end(&mut got).is_err());
        assert_eq!(got, b"12345");

        let (mut w, r) = create(&d.join("c.part")).unwrap();
        let path = d.join("c.part");
        drop(r);
        assert!(!w.wanted());
        assert!(w.write_all(b"x").is_err());
        drop(w);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn gives_up_when_nothing_comes() {
        let d = dir("quiet");
        let (_w, r) = create(&d.join("d.part")).unwrap();
        let mut r = r.with_patience(Duration::from_millis(300));
        let mut b = [0u8; 4];
        let e = r.read(&mut b).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
        let _ = std::fs::remove_dir_all(&d);
    }
}
