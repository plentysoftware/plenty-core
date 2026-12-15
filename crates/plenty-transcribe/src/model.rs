//! Models on the phone: whisper.cpp's model check, and a model downloaded straight from its maker, pinned by its
//! exact size and SHA-256, that carries on where it stopped (a `Range` request for the rest of a `.part` file) and is
//! only put in place once it checks out. Redirects are followed (FUTO's addresses send you on to their download
//! host), https only, at most three. Nothing about the person is sent: no account, a plain `User-Agent`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use plenty_sync::http::{resolve, Body, Http, NetError, Request};
use sha2::{Digest, Sha256};

/// The first bytes of a whisper.cpp model file ("lmgg": ggml, little-endian).
pub const WHISPER_MAGIC: [u8; 4] = *b"lmgg";
/// Tries before a download gives up (a dropped connection carries on each time).
pub const TRIES: u32 = 4;
/// The most redirects followed.
pub const MAX_REDIRECTS: usize = 3;

/// Whether a file starts like a whisper.cpp model.
pub fn is_whisper_model(head: &[u8]) -> bool {
    head.get(..4) == Some(&WHISPER_MAGIC[..])
}

/// A file's SHA-256, as lower-case hex.
pub fn sha256_hex(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(buf.get(..n).unwrap_or(&[]));
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// A model pinned to its exact file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pinned<'a> {
    /// Where it downloads from (https).
    pub url: &'a str,
    /// Its exact size.
    pub bytes: u64,
    /// Its SHA-256, hex.
    pub sha256: &'a str,
}

/// Why a download didn't finish.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    /// Stopped by the person: what's downloaded is kept for next time.
    #[error("the download was stopped")]
    Stopped,
    /// The connection failed every try: what's downloaded is kept for next time.
    #[error("the download didn't finish")]
    Failed,
    /// It arrived but isn't the file published: thrown away.
    #[error("the download arrived damaged")]
    Damaged,
    /// The phone's storage couldn't take it.
    #[error("the model couldn't be saved on the phone")]
    Disk,
}

struct Counting<'a, W: Write> {
    out: W,
    got: u64,
    most: u64,
    stop: &'a AtomicBool,
    progress: &'a mut dyn FnMut(u64),
}

impl<W: Write> Write for Counting<'_, W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::SeqCst) {
            return Err(io::Error::other("stopped"));
        }
        if self.got + b.len() as u64 > self.most {
            return Err(io::Error::other("too big"));
        }
        self.out.write_all(b)?;
        self.got += b.len() as u64;
        (self.progress)(self.got);
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Downloads `model` to `dest` through `part` (kept between tries and between runs), checking its size and SHA-256
/// before it's moved into place. `progress` hears the bytes so far; `stop` stops it (keeping what's there);
/// `wait` sleeps between tries (a test passes one that doesn't).
pub fn download(
    http: &dyn Http,
    model: &Pinned<'_>,
    part: &Path,
    dest: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64),
    wait: &dyn Fn(Duration),
) -> Result<(), DownloadError> {
    if fs::metadata(part).map(|m| m.len()).unwrap_or(0) > model.bytes {
        let _ = fs::remove_file(part);
    }
    let mut tries = 0;
    loop {
        let have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
        if have >= model.bytes {
            break;
        }
        if stop.load(Ordering::SeqCst) {
            return Err(DownloadError::Stopped);
        }
        match fetch_rest(http, model, part, have, stop, progress) {
            Ok(()) => tries = 0,
            Err(_) if stop.load(Ordering::SeqCst) => return Err(DownloadError::Stopped),
            Err(_) => {
                tries += 1;
                if tries >= TRIES {
                    return Err(DownloadError::Failed);
                }
                wait(Duration::from_secs(2 * u64::from(tries)));
            }
        }
    }
    let sha = sha256_hex(part).map_err(|_| DownloadError::Disk)?;
    if !sha.eq_ignore_ascii_case(model.sha256) {
        let _ = fs::remove_file(part);
        return Err(DownloadError::Damaged);
    }
    fs::rename(part, dest).map_err(|_| DownloadError::Disk)
}

fn fetch_rest(
    http: &dyn Http,
    model: &Pinned<'_>,
    part: &Path,
    have: u64,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(), NetError> {
    let mut url = model.url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if !url
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
        {
            return Err(NetError::Unreachable);
        }
        let mut headers = vec![("User-Agent", "PlentyVoiceRecorder".to_string())];
        if have > 0 {
            headers.push(("Range", format!("bytes={have}-")));
        }
        // a first look without a sink tells a redirect apart; the body is only taken on 200 or 206
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(part)
            .map_err(|_| NetError::Sink)?;
        // room for a whole file sent again on top of what is here (a server that ignores Range)
        let mut sink = Counting {
            out: file,
            got: have,
            most: have + model.bytes,
            stop,
            progress,
        };
        let request = Request {
            method: "GET",
            url: url.clone(),
            headers,
            body: Body::Bytes(&[]),
            connect_timeout: Duration::from_secs(20),
        };
        // the sink takes only a 2xx body; a 200 when part of it is here means it all came again
        let started_at = have;
        let r = http.send(request, Some(&mut sink))?;
        match r.status {
            206 => return Ok(()),
            200 if started_at == 0 => return Ok(()),
            200 => {
                // the server sent all of it again: start the file again from what came
                let got = sink.got - started_at;
                drop(sink);
                restart_from_tail(part, started_at, got).map_err(|_| NetError::Sink)?;
                return Ok(());
            }
            301 | 302 | 303 | 307 | 308 => {
                let next = r
                    .location
                    .as_deref()
                    .and_then(|l| resolve(&url, l))
                    .ok_or(NetError::Unreachable)?;
                url = next;
            }
            _ => return Err(NetError::Unreachable),
        }
    }
    Err(NetError::Unreachable)
}

/// After a whole file came again on top of `kept` bytes: keep only the new `got` bytes.
fn restart_from_tail(part: &Path, kept: u64, got: u64) -> io::Result<()> {
    let all = fs::read(part)?;
    let start = usize::try_from(kept).unwrap_or(usize::MAX).min(all.len());
    let end = usize::try_from(kept + got)
        .unwrap_or(usize::MAX)
        .min(all.len());
    fs::write(part, all.get(start..end).unwrap_or(&[]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_sync::http::Response;
    use std::sync::Mutex;

    /// A made-up server: a redirect, then the file, optionally dropping after some bytes, honouring Range.
    struct Server {
        file: Vec<u8>,
        drop_after: Mutex<Option<usize>>,
        ignore_range: bool,
        seen: Mutex<Vec<(String, Option<String>)>>,
    }

    impl Http for Server {
        fn send(&self, r: Request<'_>, sink: Option<&mut dyn Write>) -> Result<Response, NetError> {
            let range = r
                .headers
                .iter()
                .find(|(k, _)| *k == "Range")
                .map(|(_, v)| v.clone());
            self.seen
                .lock()
                .unwrap()
                .push((r.url.clone(), range.clone()));
            if r.url == "https://keyboard.example/m.bin" {
                return Ok(Response {
                    status: 302,
                    location: Some("https://dl.keyboard.example/m.bin".into()),
                    ..Response::default()
                });
            }
            let from = match (&range, self.ignore_range) {
                (Some(v), false) => v
                    .trim_start_matches("bytes=")
                    .trim_end_matches('-')
                    .parse::<usize>()
                    .unwrap(),
                _ => 0,
            };
            let mut body = &self.file[from..];
            let cut = self.drop_after.lock().unwrap().take();
            let sink = sink.unwrap();
            if let Some(n) = cut {
                body = &body[..n];
                sink.write_all(body).map_err(|_| NetError::Sink)?;
                return Err(NetError::Broken);
            }
            sink.write_all(body).map_err(|_| NetError::Sink)?;
            Ok(Response {
                status: if from > 0 { 206 } else { 200 },
                streamed: body.len() as u64,
                ..Response::default()
            })
        }
    }

    fn setup(name: &str) -> (std::path::PathBuf, Vec<u8>, String) {
        let d = std::env::temp_dir().join(format!("plenty-model-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let file: Vec<u8> = b"lmgg"
            .iter()
            .copied()
            .chain((0..100_000u32).map(|i| (i % 251) as u8))
            .collect();
        let sha: String = Sha256::digest(&file)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        (d, file, sha)
    }

    #[test]
    fn downloads_through_the_redirect_and_carries_on() {
        let (d, file, sha) = setup("carry");
        let server = Server {
            file: file.clone(),
            drop_after: Mutex::new(Some(40_000)),
            ignore_range: false,
            seen: Mutex::new(vec![]),
        };
        let pinned = Pinned {
            url: "https://keyboard.example/m.bin",
            bytes: file.len() as u64,
            sha256: &sha,
        };
        let (part, dest) = (d.join("m.bin.part"), d.join("m.bin"));
        let mut last = 0;
        download(
            &server,
            &pinned,
            &part,
            &dest,
            &AtomicBool::new(false),
            &mut |n| last = n,
            &|_| {},
        )
        .unwrap();
        assert_eq!(fs::read(&dest).unwrap(), file);
        assert!(!part.exists());
        assert_eq!(last, file.len() as u64);
        let seen = server.seen.lock().unwrap();
        assert_eq!(
            seen.last().unwrap().1.as_deref(),
            Some("bytes=40000-"),
            "carried on from where it stopped"
        );
        assert!(is_whisper_model(&fs::read(&dest).unwrap()));
        assert_eq!(sha256_hex(&dest).unwrap(), sha);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_server_that_sends_it_all_again_and_a_damaged_file() {
        let (d, file, sha) = setup("again");
        let (part, dest) = (d.join("m.bin.part"), d.join("m.bin"));
        fs::write(&part, &file[..1000]).unwrap();
        let server = Server {
            file: file.clone(),
            drop_after: Mutex::new(None),
            ignore_range: true,
            seen: Mutex::new(vec![]),
        };
        let pinned = Pinned {
            url: "https://dl.keyboard.example/m.bin",
            bytes: file.len() as u64,
            sha256: &sha,
        };
        download(
            &server,
            &pinned,
            &part,
            &dest,
            &AtomicBool::new(false),
            &mut |_| {},
            &|_| {},
        )
        .unwrap();
        assert_eq!(fs::read(&dest).unwrap(), file);

        let bad = Pinned {
            sha256: "00",
            ..pinned
        };
        let r = download(
            &server,
            &bad,
            &part,
            &d.join("n.bin"),
            &AtomicBool::new(false),
            &mut |_| {},
            &|_| {},
        );
        assert_eq!(r, Err(DownloadError::Damaged));
        assert!(!part.exists(), "a damaged download is thrown away");
        let stopped = download(
            &server,
            &pinned,
            &part,
            &d.join("o.bin"),
            &AtomicBool::new(true),
            &mut |_| {},
            &|_| {},
        );
        assert_eq!(stopped, Err(DownloadError::Stopped));
        let plain = Pinned {
            url: "http://keyboard.example/m.bin",
            ..pinned
        };
        assert_eq!(
            download(
                &server,
                &plain,
                &part,
                &d.join("p.bin"),
                &AtomicBool::new(false),
                &mut |_| {},
                &|_| {}
            ),
            Err(DownloadError::Failed)
        );
        assert!(!is_whisper_model(b"GGUF"));
        let _ = fs::remove_dir_all(&d);
    }
}
