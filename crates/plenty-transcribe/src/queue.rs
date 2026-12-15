//! The queue on disk: each piece of a recording waiting to be written down is a file of 16-bit little-endian 16 kHz
//! mono samples named `%019d_<id>_<startMs>.pcm`, in the order they were added (the first number), written to a
//! `.tmp` first so a half-written piece is never read. The id is the recording's with anything but letters, digits
//! and `-` as `_` (so an id with `_` in it has more than three parts and is left alone, as in 0.20.3).

use std::fs;
use std::path::{Path, PathBuf};

/// The queue's folder name (in the app's `files`).
pub const DIR: &str = "transcribe";

/// A recording's id as the queue writes it.
pub fn safe_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect()
}

/// A piece's file name.
pub fn piece_name(seq: u64, id: &str, start_ms: u64) -> String {
    format!("{seq:019}_{}_{start_ms}.pcm", safe_id(id))
}

/// A piece's (order, queue id, start ms) from its file name; None for anything else.
pub fn parse_name(name: &str) -> Option<(u64, String, u64)> {
    let stem = name.strip_suffix(".pcm")?;
    let parts: Vec<&str> = stem.split('_').collect();
    let [seq, id, start] = parts.as_slice() else {
        return None;
    };
    Some((
        seq.parse().ok()?,
        (*id).to_string(),
        start.parse().unwrap_or(0),
    ))
}

/// One piece waiting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// Its file.
    pub file: PathBuf,
    /// Its order.
    pub seq: u64,
    /// The recording's id as the queue writes it ([`safe_id`]).
    pub id: String,
    /// Where it starts in the recording, ms.
    pub start_ms: u64,
}

/// The queue in a folder.
pub struct Queue {
    dir: PathBuf,
    last: std::sync::Mutex<u64>,
}

impl Queue {
    /// The queue in `dir` (made if it isn't there).
    pub fn new(dir: &Path) -> std::io::Result<Queue> {
        fs::create_dir_all(dir)?;
        Ok(Queue {
            dir: dir.to_path_buf(),
            last: std::sync::Mutex::new(0),
        })
    }

    /// Adds a piece (16 kHz mono, -1 to 1). `now_us` orders it (microseconds since 1970, as 0.20.3); a piece added in
    /// the same microsecond still comes after.
    pub fn add(
        &self,
        now_us: u64,
        id: &str,
        start_ms: u64,
        samples: &[f32],
    ) -> std::io::Result<Job> {
        let seq = {
            let mut last = self
                .last
                .lock()
                .map_err(|_| std::io::Error::other("queue"))?;
            *last = (*last + 1).max(now_us);
            *last
        };
        let name = piece_name(seq, id, start_ms);
        let file = self.dir.join(&name);
        let tmp = self.dir.join(format!("{name}.tmp"));
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for s in samples {
            let v = (s * 32767.0).clamp(-32768.0, 32767.0) as i16;
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &file)?;
        Ok(Job {
            file,
            seq,
            id: safe_id(id),
            start_ms,
        })
    }

    /// Every piece waiting, in order.
    pub fn jobs(&self) -> Vec<Job> {
        let Ok(rd) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut v: Vec<Job> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let (seq, id, start_ms) = parse_name(&name)?;
                Some(Job {
                    file: e.path(),
                    seq,
                    id,
                    start_ms,
                })
            })
            .collect();
        v.sort_by(|a, b| a.file.file_name().cmp(&b.file.file_name()));
        v
    }

    /// How many pieces wait for a recording.
    pub fn pending(&self, id: &str) -> usize {
        let s = safe_id(id);
        self.jobs().iter().filter(|j| j.id == s).count()
    }

    /// A recording was thrown away, or its transcription stopped: its pieces go. Returns how many.
    pub fn drop_for(&self, id: &str) -> usize {
        let s = safe_id(id);
        self.jobs()
            .into_iter()
            .filter(|j| j.id == s)
            .filter(|j| fs::remove_file(&j.file).is_ok())
            .count()
    }

    /// A piece's sound, -1 to 1 (an odd last byte is ignored).
    pub fn read(job: &Job) -> std::io::Result<Vec<f32>> {
        let b = fs::read(&job.file)?;
        let (pairs, _) = b.as_chunks::<2>();
        Ok(pairs
            .iter()
            .map(|p| f32::from(i16::from_le_bytes(*p)) / 32768.0)
            .collect())
    }

    /// A piece is done (or not wanted): it goes.
    pub fn done(job: &Job) {
        let _ = fs::remove_file(&job.file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("plenty-transcribe-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn names_as_0_20_3_writes_them() {
        assert_eq!(safe_id("a.b_c/d"), "a_b_c_d");
        assert_eq!(
            parse_name("0001765000000000001_abc_9000.pcm"),
            Some((1_765_000_000_000_001, "abc".into(), 9000))
        );
        assert_eq!(
            parse_name("0001765000000000001_a_b_9000.pcm"),
            None,
            "an id with _ has too many parts"
        );
        assert_eq!(parse_name("x.pcm.tmp"), None);
        assert_eq!(
            parse_name("0000000000000000001_abc_x.pcm"),
            Some((1, "abc".into(), 0))
        );
    }

    #[test]
    fn pieces_wait_in_order_and_survive() {
        let d = dir("queue");
        let q = Queue::new(&d).unwrap();
        q.add(5, "rec-2", 8000, &[0.5, -0.5]).unwrap();
        q.add(5, "rec-1", 0, &[1.0, -1.0, 0.0]).unwrap();
        // a piece 0.20.3 left behind (written by hand as 0.20.3 writes it)
        fs::write(d.join(piece_name(3, "old", 1000)), [0u8, 0x40, 0, 0xC0, 7]).unwrap();
        fs::write(d.join("half.pcm.tmp"), [1u8, 2]).unwrap();
        let jobs = q.jobs();
        let ids: Vec<&str> = jobs.iter().map(|j| j.id.as_str()).collect();
        assert_eq!(ids, ["old", "rec-2", "rec-1"]);
        assert_eq!(Queue::read(&jobs[0]).unwrap(), [0.5, -0.5]);
        let s = Queue::read(&jobs[2]).unwrap();
        assert!((s[0] - 32767.0 / 32768.0).abs() < 1e-6 && s[1] == -32767.0 / 32768.0);
        assert_eq!(q.pending("rec-1"), 1);
        assert_eq!(q.drop_for("rec-1"), 1);
        Queue::done(&jobs[0]);
        assert_eq!(q.jobs().len(), 1);
        let _ = fs::remove_dir_all(&d);
    }
}
