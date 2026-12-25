//! Removing thousands at once (Plenty Core 0.34.7): Android's contacts, call log and texts, in chunks of [`CHUNK`],
//! each one batch (`applyBatch`), well under Android's binder limit. Talk deleted 2,500 selected contacts one at a
//! time on the screen's thread and closed (Declan, 25 Dec 2026). Each chunk is reported as it goes, and a chunk
//! that fails is noted and the rest carry on, so a failure never loses the others. Call these off the screen's
//! thread (`plenty_ui::bulk_glue!`'s `run_bulk` does): they wait on Android.
//!
//! ```
//! use plenty_shell::bulk::{in_chunks, CHUNK};
//! let ids: Vec<String> = (0..1000).map(|i| i.to_string()).collect();
//! let mut seen = Vec::new();
//! let mut call = 0;
//! let gone = in_chunks(&ids, |chunk| { call += 1; (call != 2).then_some(chunk.len()) }, |n, of| seen.push((n, of)));
//! assert_eq!(gone.done, 600);
//! assert_eq!(gone.failed.len(), CHUNK);
//! assert_eq!(seen, vec![(400, 1000), (400, 1000), (600, 1000)]);
//! ```

/// How many go in one batch: well under the binder's 1 MB with each delete's few words, and under SQLite's 999
/// arguments a query may carry.
pub const CHUNK: usize = 400;

/// What a bulk remove did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Removed {
    /// How many went.
    pub done: usize,
    /// The ids whose chunk didn't go through (to try again, or say so).
    pub failed: Vec<String>,
}

/// Runs `remove` on each chunk of `ids` in turn (`Some(how many went)`, or `None` when the chunk failed), and
/// `progress(done so far, of)` after each. A failed chunk's ids go in [`Removed::failed`] and the rest carry on.
pub fn in_chunks(
    ids: &[String],
    mut remove: impl FnMut(&[String]) -> Option<usize>,
    mut progress: impl FnMut(usize, usize),
) -> Removed {
    let mut out = Removed::default();
    for chunk in ids.chunks(CHUNK) {
        match remove(chunk) {
            Some(n) => out.done += n.min(chunk.len()),
            None => out.failed.extend(chunk.iter().cloned()),
        }
        progress(out.done, ids.len());
    }
    out
}

/// One delete for each id: `column = ?` on `uri` (`_id` for a call or a text; `contact_id` for a contact's raw
/// contacts).
pub fn delete_ops(uri: &str, column: &str, ids: &[String]) -> Vec<crate::rows::Op> {
    ids.iter()
        .map(|id| crate::rows::Op {
            op: "delete".into(),
            uri: uri.into(),
            filter: Some((format!("{column} = ?"), vec![id.clone()])),
            ..crate::rows::Op::default()
        })
        .collect()
}

/// Which store a text's id is in: `mms:<id>` for a picture message, else an SMS row's (`sms:<id>` or the bare id).
pub fn text_store(id: &str) -> (&'static str, &str) {
    match id.strip_prefix("mms:") {
        Some(m) => ("mms", m),
        None => ("sms", id.strip_prefix("sms:").unwrap_or(id)),
    }
}

#[cfg(target_os = "android")]
mod android {
    use super::{delete_ops, in_chunks, text_store, Removed};
    use crate::phone::Phone;

    fn remove(
        phone: &Phone,
        store: (&str, &str, &str),
        ids: &[String],
        progress: impl FnMut(usize, usize),
    ) -> Removed {
        let (authority, uri, column) = store;
        in_chunks(
            ids,
            |chunk| {
                let ops = delete_ops(uri, column, chunk);
                crate::rows::batch(phone, authority, &ops).map(|_| chunk.len())
            },
            progress,
        )
    }

    /// Removes contacts by their contact id (every raw contact of each), in chunks; `progress(done, of)` after each.
    pub fn remove_contacts(
        phone: &Phone,
        ids: &[String],
        progress: impl FnMut(usize, usize),
    ) -> Removed {
        let raw = "content://com.android.contacts/raw_contacts";
        let store = ("com.android.contacts", raw, "contact_id");
        remove(phone, store, ids, progress)
    }

    /// Removes calls from the call log by row id, in chunks; `progress(done, of)` after each.
    pub fn remove_calls(
        phone: &Phone,
        ids: &[String],
        progress: impl FnMut(usize, usize),
    ) -> Removed {
        let calls = "content://call_log/calls";
        remove(phone, ("call_log", calls, "_id"), ids, progress)
    }

    /// Removes texts by id (`mms:<id>` for a picture message, else the SMS row's), in chunks; `progress(done, of)`
    /// after each. Only the default texting app may.
    pub fn remove_texts(
        phone: &Phone,
        ids: &[String],
        mut progress: impl FnMut(usize, usize),
    ) -> Removed {
        let (mut sms, mut mms) = (Vec::new(), Vec::new());
        for id in ids {
            match text_store(id) {
                ("mms", m) => mms.push(m.to_string()),
                (_, s) => sms.push(s.to_string()),
            }
        }
        let all = ids.len();
        let sms_store = ("sms", "content://sms", "_id");
        let mms_store = ("mms", "content://mms", "_id");
        let a = remove(phone, sms_store, &sms, |n, _| progress(n, all));
        let before = a.done;
        let b = remove(phone, mms_store, &mms, |n, _| progress(before + n, all));
        let mut failed = a.failed;
        failed.extend(b.failed.into_iter().map(|m| format!("mms:{m}")));
        Removed {
            done: a.done + b.done,
            failed,
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{remove_calls, remove_contacts, remove_texts};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{i}")).collect()
    }

    #[test]
    fn three_thousand_go_in_chunks_of_400() {
        let all = ids(3000);
        let mut sizes = Vec::new();
        let mut seen = Vec::new();
        let gone = in_chunks(
            &all,
            |c| {
                sizes.push(c.len());
                Some(c.len())
            },
            |n, of| seen.push((n, of)),
        );
        assert_eq!(gone.done, 3000);
        assert!(gone.failed.is_empty());
        assert_eq!(sizes.len(), 8);
        assert!(sizes.iter().all(|s| *s <= CHUNK));
        assert_eq!(sizes.last(), Some(&200));
        assert_eq!(seen.last(), Some(&(3000, 3000)));
    }

    #[test]
    fn a_failed_chunk_loses_none_of_the_rest() {
        let all = ids(1000);
        let mut call = 0;
        let gone = in_chunks(
            &all,
            |c| {
                call += 1;
                (call != 2).then_some(c.len())
            },
            |_, _| {},
        );
        assert_eq!(gone.done, 600);
        assert_eq!(gone.failed.len(), 400);
        assert_eq!(gone.failed[0], "400");
        assert_eq!(gone.failed[399], "799");
    }

    #[test]
    fn nothing_to_remove_is_nothing_done() {
        let gone = in_chunks(&[], |_| Some(0), |_, _| panic!("no chunks"));
        assert_eq!(gone, Removed::default());
    }

    #[test]
    fn each_delete_names_its_row() {
        let ops = delete_ops("content://call_log/calls", "_id", &ids(2));
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[1].op, "delete");
        let want = Some(("_id = ?".to_string(), vec!["1".to_string()]));
        assert_eq!(ops[1].filter, want);
        assert_eq!(text_store("mms:12"), ("mms", "12"));
        assert_eq!(text_store("sms:7"), ("sms", "7"));
        assert_eq!(text_store("9"), ("sms", "9"));
    }
}
