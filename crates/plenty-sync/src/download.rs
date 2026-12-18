//! A download that carries on where it stopped (Plenty Core 0.33.0: Plenty Find's and Plenty Refuel's country maps,
//! a gigabyte or more over a phone's Wi-Fi). The bytes go into `<file>.part` as they come; a dropped connection, a
//! Stop, or the app being closed keeps them, and the next try asks the server only for the rest (`Range`). When the
//! server can't (it answers the whole file), or the file changed size on it, it starts again from the beginning. Done,
//! the `.part` becomes the file.
//!
//! Blocking, as the rest of plenty-sync: run it on a background thread (a plenty-shell `job`, with its progress
//! notification and Stop).

use crate::http::{Body, Http, NetError, Request, AWAY_TIMEOUT};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Why a download didn't finish. What came so far is kept (except for [`Failed::Refused`]), so trying again
/// carries on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failed {
    /// Stop was tapped.
    #[error("stopped")]
    Stopped,
    /// The server couldn't be reached, or the connection dropped part of the way.
    #[error("the server couldn't be reached")]
    Unreachable,
    /// The server said no (its HTTP status: 404 not there, 403 not allowed…).
    #[error("the server answered {0}")]
    Refused(u16),
    /// The phone couldn't write it (full?).
    #[error("it couldn't be saved on the phone")]
    Disk,
    /// It came, but not the size it should be.
    #[error("it didn't come whole")]
    Wrong,
}

/// One download.
pub struct Download<'a> {
    /// The network (Plenty Connect's own for the household's maps).
    pub http: &'a dyn Http,
    /// The whole address.
    pub url: &'a str,
    /// Where the finished file goes (its `.part` is beside it).
    pub to: &'a Path,
    /// Its size when known (a country's `bytes`): a different size on the server starts again, a finished file of
    /// another size is [`Failed::Wrong`].
    pub size: Option<u64>,
    /// Set to stop (what came is kept).
    pub stop: Option<&'a AtomicBool>,
    /// Headers to send with each request.
    pub headers: Vec<(&'static str, String)>,
}

/// The partial file beside `to`.
pub fn part_of(to: &Path) -> PathBuf {
    let mut name = to.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    to.with_file_name(name)
}

/// How much of `to` came already (to show "Carry on: 1.2 GB of 3.4 GB"); 0 when none.
pub fn so_far(to: &Path) -> u64 {
    fs::metadata(part_of(to)).map(|m| m.len()).unwrap_or(0)
}

/// Throws away what came (the person chose Cancel, not Stop).
pub fn forget(to: &Path) {
    let _ = fs::remove_file(part_of(to));
    let _ = fs::remove_file(size_note(to));
}

fn size_note(to: &Path) -> PathBuf {
    let mut p = part_of(to).into_os_string();
    p.push(".size");
    PathBuf::from(p)
}

/// Writes into the partial file, counting, and stops when asked; with a `most`, takes no more than that (the probe).
struct Sink<'a> {
    file: Option<File>,
    done: u64,
    total: Option<u64>,
    stop: Option<&'a AtomicBool>,
    progress: Option<&'a mut dyn FnMut(u64, Option<u64>)>,
    most: Option<u64>,
    taken: u64,
    stopped: bool,
}

impl Write for Sink<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
            self.stopped = true;
            return Err(std::io::Error::other("stopped"));
        }
        self.taken += buf.len() as u64;
        if self.most.is_some_and(|m| self.taken > m) {
            return Err(std::io::Error::other("more than was asked for"));
        }
        let n = match self.file.as_mut() {
            Some(f) => f.write(buf)?,
            None => buf.len(),
        };
        self.done += n as u64;
        if let Some(p) = self.progress.as_mut() {
            p(self.done, self.total);
        }
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self.file.as_mut() {
            Some(f) => f.flush(),
            None => Ok(()),
        }
    }
}

/// Whether the server gives the rest from `have` (one byte asked for, the answer cut off if it's more): Some(true)
/// it does, Some(false) it sends the whole file (start again), None when `have` is the whole file already (416).
fn carries_on(d: &Download<'_>, have: u64) -> Result<Option<bool>, Failed> {
    let mut headers = d.headers.clone();
    headers.push(("Range", format!("bytes={have}-{have}")));
    let mut probe = Sink {
        file: None,
        done: 0,
        total: None,
        stop: d.stop,
        progress: None,
        most: Some(1),
        taken: 0,
        stopped: false,
    };
    let sent = d.http.send(
        Request {
            method: "GET",
            url: d.url.to_string(),
            headers,
            body: Body::Bytes(&[]),
            connect_timeout: AWAY_TIMEOUT,
        },
        Some(&mut probe),
    );
    if probe.stopped {
        return Err(Failed::Stopped);
    }
    match sent {
        Ok(r) if r.status == 206 => Ok(Some(true)),
        Ok(r) if r.status == 416 => Ok(None),
        Ok(r) if (200..300).contains(&r.status) => Ok(Some(false)),
        Ok(r) => Err(Failed::Refused(r.status)),
        // the whole file started coming: the sink cut it off
        Err(NetError::Sink) if probe.taken > 1 => Ok(Some(false)),
        Err(_) => Err(Failed::Unreachable),
    }
}

/// Downloads `d.url` to `d.to`, carrying on from what came before. `progress` hears (bytes so far, the whole size
/// when known) as it comes. Gives the file's size.
pub fn download(
    d: &Download<'_>,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<u64, Failed> {
    let part = part_of(d.to);
    // the size it had when it started: another size now means another file, so start again
    let noted: Option<u64> = fs::read_to_string(size_note(d.to))
        .ok()
        .and_then(|s| s.trim().parse().ok());
    if let (Some(n), Some(s)) = (noted, d.size) {
        if n != s {
            forget(d.to);
        }
    }
    if let Some(s) = d.size {
        let _ = fs::write(size_note(d.to), s.to_string());
    }
    if d.stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
        return Err(Failed::Stopped);
    }
    let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > 0 && d.size.is_some_and(|s| have >= s) {
        return finish(d, &part, have);
    }
    if have > 0 {
        match carries_on(d, have)? {
            Some(true) => {}
            None => return finish(d, &part, have),
            Some(false) => {
                // the server can't give the rest: from the beginning
                fs::remove_file(&part).map_err(|_| Failed::Disk)?;
                have = 0;
            }
        }
    }
    let mut headers = d.headers.clone();
    if have > 0 {
        headers.push(("Range", format!("bytes={have}-")));
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&part)
        .map_err(|_| Failed::Disk)?;
    let mut sink = Sink {
        file: Some(file),
        done: have,
        total: d.size,
        stop: d.stop,
        progress: Some(progress),
        most: None,
        taken: 0,
        stopped: false,
    };
    let sent = d.http.send(
        Request {
            method: "GET",
            url: d.url.to_string(),
            headers,
            body: Body::Bytes(&[]),
            connect_timeout: AWAY_TIMEOUT,
        },
        Some(&mut sink),
    );
    let (stopped, done) = (sink.stopped, sink.done);
    drop(sink);
    if stopped {
        return Err(Failed::Stopped);
    }
    match sent {
        Ok(r) if r.status == 416 => finish(d, &part, done),
        Ok(r) if (200..300).contains(&r.status) => {
            // a whole file where the rest was asked for (the server changed its mind): what's there is wrong
            if have > 0 && r.status != 206 {
                forget(d.to);
                return Err(Failed::Wrong);
            }
            finish(d, &part, done)
        }
        Ok(r) => Err(Failed::Refused(r.status)),
        Err(NetError::Sink) => Err(Failed::Disk),
        Err(_) => Err(Failed::Unreachable),
    }
}

/// The partial file becomes the file, checked against the size it should be.
fn finish(d: &Download<'_>, part: &Path, have: u64) -> Result<u64, Failed> {
    if d.size.is_some_and(|s| s != have) {
        // too much: it can't be carried on
        if d.size.is_some_and(|s| have > s) {
            forget(d.to);
        }
        return Err(Failed::Wrong);
    }
    fs::rename(part, d.to).map_err(|_| Failed::Disk)?;
    let _ = fs::remove_file(size_note(d.to));
    Ok(have)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::http::Response;
    use std::sync::Mutex;

    /// A server with one file: honours Range (or not), and can drop the connection after `cut` bytes once.
    struct Server {
        file: Vec<u8>,
        ranges: bool,
        cut: Mutex<Option<usize>>,
        asked: Mutex<Vec<Option<String>>>,
    }

    impl Server {
        fn new(len: usize, ranges: bool, cut: Option<usize>) -> Server {
            Server {
                file: (0..len).map(|i| (i % 251) as u8).collect(),
                ranges,
                cut: Mutex::new(cut),
                asked: Mutex::new(Vec::new()),
            }
        }
    }

    impl Http for Server {
        fn send(
            &self,
            request: Request<'_>,
            sink: Option<&mut dyn Write>,
        ) -> Result<Response, NetError> {
            let range = request
                .headers
                .iter()
                .find(|(k, _)| *k == "Range")
                .map(|(_, v)| v.clone());
            self.asked.lock().unwrap().push(range.clone());
            let len = self.file.len();
            let (status, from, to) = match range.as_deref().and_then(|r| r.strip_prefix("bytes=")) {
                Some(r) if self.ranges => {
                    let (a, b) = r.split_once('-').unwrap();
                    let a: usize = a.parse().unwrap();
                    if a >= len {
                        return Ok(Response {
                            status: 416,
                            ..Response::default()
                        });
                    }
                    let b = if b.is_empty() {
                        len - 1
                    } else {
                        b.parse::<usize>().unwrap().min(len - 1)
                    };
                    (206, a, b + 1)
                }
                _ => (200, 0, len),
            };
            let body = &self.file[from..to];
            let sink = sink.unwrap();
            let cut = self.cut.lock().unwrap().take();
            let mut sent = 0u64;
            for chunk in body.chunks(1000) {
                if cut.is_some_and(|c| sent as usize >= c) {
                    return Err(NetError::Broken);
                }
                sink.write_all(chunk).map_err(|_| NetError::Sink)?;
                sent += chunk.len() as u64;
            }
            Ok(Response {
                status,
                length: Some((to - from) as u64),
                streamed: sent,
                ..Response::default()
            })
        }
    }

    fn dl<'a>(
        s: &'a Server,
        to: &'a Path,
        size: Option<u64>,
        stop: Option<&'a AtomicBool>,
    ) -> Download<'a> {
        Download {
            http: s,
            url: "https://home.example/api/v1/maps/t/x/AU.pmtiles",
            to,
            size,
            stop,
            headers: Vec::new(),
        }
    }

    #[test]
    fn a_dropped_download_carries_on_where_it_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("AU.pmtiles");
        let s = Server::new(10_000, true, Some(4_000));
        let mut heard = Vec::new();
        let first = download(&dl(&s, &to, Some(10_000), None), &mut |d, t| {
            heard.push((d, t))
        });
        assert_eq!(first, Err(Failed::Unreachable));
        assert_eq!(so_far(&to), 4_000, "what came is kept");
        assert!(!to.exists());
        let again = download(&dl(&s, &to, Some(10_000), None), &mut |d, t| {
            heard.push((d, t))
        });
        assert_eq!(again, Ok(10_000));
        assert_eq!(fs::read(&to).unwrap(), s.file);
        assert_eq!(so_far(&to), 0);
        let asked = s.asked.lock().unwrap().clone();
        assert_eq!(
            asked,
            vec![
                None,
                Some("bytes=4000-4000".into()),
                Some("bytes=4000-".into())
            ],
            "only the rest was asked for"
        );
        assert_eq!(heard.last(), Some(&(10_000, Some(10_000))));
    }

    #[test]
    fn a_server_without_ranges_starts_again() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("AU.pmtiles");
        let s = Server::new(5_000, false, Some(2_000));
        assert!(download(&dl(&s, &to, None, None), &mut |_, _| {}).is_err());
        assert_eq!(so_far(&to), 2_000);
        assert_eq!(
            download(&dl(&s, &to, None, None), &mut |_, _| {}),
            Ok(5_000)
        );
        assert_eq!(fs::read(&to).unwrap(), s.file, "the whole file, once");
    }

    #[test]
    fn stop_keeps_what_came_and_a_new_size_starts_again() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("AU.pmtiles");
        let s = Server::new(8_000, true, None);
        let stop = AtomicBool::new(false);
        let r = download(&dl(&s, &to, Some(8_000), Some(&stop)), &mut |d, _| {
            if d >= 3_000 {
                stop.store(true, Ordering::Relaxed);
            }
        });
        assert_eq!(r, Err(Failed::Stopped));
        assert_eq!(so_far(&to), 3_000);
        // the server's file is another size now: what came is thrown away
        let s2 = Server::new(9_000, true, None);
        assert_eq!(
            download(&dl(&s2, &to, Some(9_000), None), &mut |_, _| {}),
            Ok(9_000)
        );
        assert_eq!(fs::read(&to).unwrap(), s2.file);
        // a finished part that's the whole file only needs renaming
        forget(&to);
        fs::write(part_of(&to), &s2.file).unwrap();
        fs::remove_file(&to).unwrap();
        assert_eq!(
            download(&dl(&s2, &to, Some(9_000), None), &mut |_, _| {}),
            Ok(9_000)
        );
    }

    #[test]
    fn refused_and_wrong_sizes() {
        struct Gone;
        impl Http for Gone {
            fn send(
                &self,
                _: Request<'_>,
                _: Option<&mut dyn Write>,
            ) -> Result<Response, NetError> {
                Ok(Response {
                    status: 404,
                    ..Response::default()
                })
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("NZ.pmtiles");
        let d = Download {
            http: &Gone,
            url: "https://x/NZ.pmtiles",
            to: &to,
            size: None,
            stop: None,
            headers: Vec::new(),
        };
        assert_eq!(download(&d, &mut |_, _| {}), Err(Failed::Refused(404)));
        let s = Server::new(1_000, true, None);
        assert_eq!(
            download(&dl(&s, &to, Some(2_000), None), &mut |_, _| {}),
            Err(Failed::Wrong)
        );
        assert_eq!(part_of(&to).file_name().unwrap(), "NZ.pmtiles.part");
    }
}
