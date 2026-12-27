//! Push and pull for an app whose records live in a [`SyncSource`] (`docs/PLENTY-CORE.md` §10): everything waiting
//! is sent (up to 1000 a send, on top of the server's rev, the last change winning), then everything new on the
//! server is fetched a page at a time and applied. Refusals come back as [`RecordProblem`]s with plain words, and
//! stay waiting to be sent.
//!
//! Every page is asked with `totals=1` and `kept=1` (Plenty Core 0.34.7, Plenty Connect 0.35.5; an older server
//! ignores both): the server's `total` gives the whole pull's size for "N of M" ([`Engine::so_far`]), and a delete
//! made from Plenty Connect only (`gone: "kept"`) is never applied: the phone keeps its copy and never sends it again
//! ([`crate::kept_here`]).
//!
//! ```
//! use plenty_sync::engine::{page_total, whole};
//! use serde_json::json;
//! // 300 already in this pull, and the server counts 1,000 from this page on: 1,300 in all
//! let t = page_total(&json!({ "changes": [], "total": 1000 }));
//! assert_eq!(whole(300, t), Some(1300));
//! // an older server says no total: "N so far"
//! assert_eq!(whole(300, page_total(&json!({ "changes": [] }))), None);
//! ```

use std::cell::Cell;

use plenty_model::record::{Change, Record};
use plenty_model::source::{Pending, SyncSource};
use plenty_protocol::problem::RecordProblem;
use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;
use crate::kept_here::Found;

/// The most changes in one send (the server takes 1000).
pub const BATCH: usize = 1000;
/// The most pages fetched in one pull.
pub const MAX_PAGES: usize = 50;
/// Changes asked for in one page.
pub const PAGE: usize = 1000;

/// What a sync did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Changes the server kept.
    pub sent: usize,
    /// Deletes the server kept.
    pub deleted: usize,
    /// Changes from the server applied here.
    pub received: usize,
    /// Changes the server didn't keep (each with a problem, when it said why).
    pub failed: usize,
    /// Why, one each, with words to show.
    pub problems: Vec<RecordProblem>,
    /// Kinds whose deletes wait for the person's answer (Plenty Core 0.35.0, ENG-10, [`crate::brake`]): held back
    /// by this phone's brake, or by the server's. They stay waiting here and aren't counted as failed.
    pub held: Vec<crate::brake::Held>,
    /// Things whose delete the person said to keep (the server answered `kept`), back on this phone.
    pub kept_back: usize,
}

/// The engine for one app: the round's sending and fetching ([`crate::round::run`] drives it; Plenty Core 0.34.0).
pub struct Engine<'a> {
    client: &'a Client,
    source: &'a dyn SyncSource,
    /// Changes had from the server so far, by this engine's pulls.
    seen: Cell<usize>,
    /// The whole of them, as the server last counted (`total`); None from an older server.
    of: Cell<Option<usize>>,
    /// The collections whose clashes are kept for the person (Plenty Core 0.35.0, K8): the round sets its things
    /// (`Kind::Things`); none until then.
    clashes_for: std::cell::RefCell<Option<Vec<String>>>,
}

/// The question for one page of a pull from `since` (Plenty Core 0.34.7: `totals=1` for "N of M", `kept=1` for
/// deletes made from Plenty Connect only; an older server ignores both).
pub fn page_path(collections: &[String], since: i64) -> String {
    format!(
        "/api/v1/sync?c={}&since={since}&limit={PAGE}&totals=1&kept=1",
        collections.join(",")
    )
}

/// How many changes this page and every page after it hold, as the server counted them (`total`, Plenty Connect
/// 0.35.5's `sync-totals`); None from an older server.
pub fn page_total(answer: &Value) -> Option<usize> {
    answer
        .get("total")
        .and_then(Value::as_u64)
        .and_then(|t| usize::try_from(t).ok())
}

/// The whole pull's size: `received` already in this pull and the server's `total` from this page on (M = N + T).
pub fn whole(received: usize, total: Option<usize>) -> Option<usize> {
    total.map(|t| received.saturating_add(t))
}

/// Where the engine keeps how far its pull got for these collections (`connect.pull.alarms`): a takeover puts the
/// Kotlin `ConnectPull`'s mark here, so nothing comes down twice.
pub fn pull_key(collections: &[String]) -> String {
    let mut c = collections.to_vec();
    c.sort();
    format!("connect.pull.{}", c.join(","))
}

impl<'a> Engine<'a> {
    /// The engine for an app's `source`, talking through `client`.
    pub fn new(client: &'a Client, source: &'a dyn SyncSource) -> Engine<'a> {
        Engine {
            client,
            source,
            seen: Cell::new(0),
            of: Cell::new(None),
            clashes_for: std::cell::RefCell::new(None),
        }
    }

    /// Keeps sync clashes (Plenty Core 0.35.0, K8) only for these collections; the round gives its things
    /// (`Kind::Things`), whose changes go whole. Until it's set, none are (the send says lastWins, as before).
    pub fn watch_clashes(&self, collections: &[String]) {
        *self.clashes_for.borrow_mut() = Some(collections.to_vec());
    }

    fn watches(&self, c: &str) -> bool {
        self.clashes_for
            .borrow()
            .as_ref()
            .is_some_and(|l| l.iter().any(|x| x == c))
    }

    /// How many changes this engine's pulls have had from the server, and how many there are in all when the server
    /// counts them (M, from its `total`; None from an older server), for "N of M" (Plenty Core 0.34.7).
    pub fn so_far(&self) -> (usize, Option<usize>) {
        (self.seen.get(), self.of.get())
    }

    /// One page's changes: a delete made from Plenty Connect only is kept here ([`crate::kept_here`]), every other
    /// change goes to `apply`. Whether anything came.
    fn take_page(
        &self,
        answer: &Value,
        report: &mut Report,
        apply: &mut dyn FnMut(&Record) -> Result<(), SyncError>,
    ) -> Result<bool, SyncError> {
        self.of.set(whole(self.seen.get(), page_total(answer)));
        let mut found = Found::default();
        let mut any = false;
        for change in answer
            .get("changes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            // a record this version can't read is skipped, never a crash
            let Ok(record) = serde_json::from_value::<Record>(change.clone()) else {
                continue;
            };
            self.seen.set(self.seen.get().saturating_add(1));
            any = true;
            if found.note(&record) {
                continue;
            }
            apply(&record)?;
            report.received += 1;
        }
        found.save(self.client)?;
        Ok(any)
    }

    /// Sends what's waiting, then fetches what's new. For tests and test programs only: an app syncs through
    /// [`crate::round::run`] (Plenty Core 0.34.0), which restores first and keeps the honest status.
    #[cfg(any(test, feature = "testkit"))]
    pub fn sync(&self) -> Result<Report, SyncError> {
        let mut report = Report::default();
        self.push(&mut report)?;
        self.pull(&mut report)?;
        Ok(report)
    }

    /// A sync that first takes your own things back after a reinstall or on a new phone (`Client::restore`), then
    /// sends and fetches. For tests only: [`crate::round::run`] does this for every app (Plenty Core 0.34.0).
    #[cfg(any(test, feature = "testkit"))]
    pub fn sync_restoring(
        &self,
        app: &dyn plenty_model::source::RestoreApp,
    ) -> Result<(Report, crate::restore::Restored), SyncError> {
        let restored = self.client.restore(app)?;
        let report = self.sync()?;
        Ok((report, restored))
    }

    /// Before the first push to a server, when `due` (records made before joining still have this phone's old ids,
    /// `plenty_store::rekey::due`): what's there comes down first (a paired phone's records, already sent under its
    /// prefix), then `rekey` gives them their ids (`plenty_store::rekey::on_join`). Nothing is sent until that's done.
    /// The round calls it through [`crate::round::SyncApp::rekey_due`]; tests reach it with the `testkit` feature.
    #[cfg(any(test, feature = "testkit"))]
    pub fn ready_to_push(
        &self,
        due: bool,
        rekey: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), SyncError> {
        self.ready(due, rekey)
    }

    pub(crate) fn ready(
        &self,
        due: bool,
        rekey: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), SyncError> {
        if !due {
            return Ok(());
        }
        let mut report = Report::default();
        self.pull(&mut report)?;
        rekey().map_err(|e| SyncError::new("rekey", e))
    }

    /// Sends everything waiting, in every collection.
    #[cfg_attr(not(any(test, feature = "testkit")), allow(dead_code))]
    pub(crate) fn push(&self, report: &mut Report) -> Result<(), SyncError> {
        let all = self.source.collections();
        self.push_these(&all, report)
    }

    /// Sends everything waiting in `collections` (the round leaves out what mustn't go yet).
    pub(crate) fn push_these(
        &self,
        collections: &[String],
        report: &mut Report,
    ) -> Result<(), SyncError> {
        let prefix = self.client.prefix().ok_or_else(SyncError::not_joined)?;
        // deleted from Plenty Connect only: kept here, never sent again (Plenty Core 0.34.7)
        let kept = crate::kept_here::all(self.client, collections);
        let is_kept = |c: &str, id: &str| kept.get(c).is_some_and(|ids| ids.contains(id));
        let now = self.client.clock().now_ms();
        let held_before = report.held.len();
        for c in collections {
            let mut pending: Vec<Pending> = self
                .source
                .pending(c)
                .map_err(SyncError::store)?
                .into_iter()
                .filter(|p| !self.source.stays_here(&p.change))
                .filter(|p| !is_kept(c.as_str(), p.change.id.as_str()))
                .collect();
            // this phone's own brake on mass deletes (Plenty Core 0.35.0, ENG-10): most of a kind deleted at once
            // waits for the person's Go ahead; the kind's other changes still go
            let deletes = pending.iter().filter(|p| p.change.deleted).count();
            if let Some(here) = self.source.count(c) {
                let total = here.saturating_add(deletes);
                if crate::brake::too_many(deletes, total)
                    && !crate::brake::allowed(self.client, c, now)
                {
                    pending.retain(|p| !p.change.deleted);
                    report.held.push(crate::brake::Held {
                        c: c.clone(),
                        count: deletes,
                        total,
                        hold: None,
                    });
                }
            }
            self.send_all(&pending, &prefix, report)?;
        }
        let found = report.held.get(held_before..).unwrap_or(&[]).to_vec();
        let settled: Vec<String> = collections
            .iter()
            .filter(|c| !found.iter().any(|h| &h.c == *c))
            .cloned()
            .collect();
        crate::brake::note(self.client, &found, &settled)
    }

    /// Sends `pending` a batch at a time; an older server's conflict goes on top once.
    pub(crate) fn send_all(
        &self,
        pending: &[Pending],
        prefix: &str,
        report: &mut Report,
    ) -> Result<(), SyncError> {
        for batch in pending.chunks(BATCH) {
            let retry = self.send(batch, prefix, report)?;
            if !retry.is_empty() {
                // an older server (no lastWins) had a newer copy: this phone's goes on top of it once
                let again = self.send(&retry, prefix, report)?;
                for p in again {
                    report.failed += 1;
                    report.problems.push(RecordProblem {
                        collection: p.change.c.clone(),
                        id: p.change.id.clone(),
                        local_id: p.change.id.clone(),
                        code: "conflict".into(),
                        message: None,
                    });
                }
            }
        }
        Ok(())
    }

    pub(crate) fn send(
        &self,
        batch: &[Pending],
        prefix: &str,
        report: &mut Report,
    ) -> Result<Vec<Pending>, SyncError> {
        let changes: Vec<&Change> = batch.iter().map(|p| &p.change).collect();
        // a watched collection asks the server to say when it has a newer copy (Plenty Core 0.35.0, K8): the clash
        // is kept for the person, and this phone's change goes on top of it straight after, as with lastWins
        let watched = !batch.is_empty() && batch.iter().all(|p| self.watches(&p.change.c));
        let answer = self.client.call_sync(
            "POST",
            "/api/v1/sync",
            Some(&json!({ "lastWins": !watched, "changes": changes })),
        )?;
        let Some(results) = answer.get("results").and_then(Value::as_array) else {
            report.failed += batch.len();
            return Ok(Vec::new());
        };
        let mut retry = Vec::new();
        let mut dropped: Vec<(String, String)> = Vec::new();
        let now = self.client.clock().now_ms();
        let mut answered: Vec<String> = Vec::new();
        for (p, result) in batch.iter().zip(results.iter()) {
            let ch = &p.change;
            let error = result.get("error").and_then(Value::as_str);
            if ch.deleted && error == Some("held") {
                // the server's brake (Plenty Connect 0.36.0): waiting for the person, so it stays waiting here and
                // goes again next round (the server takes that as the same question). Asked once: a Go ahead given
                // on this phone within the hour answers the server too, and the delete goes again now
                let hold = result
                    .get("hold")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if crate::brake::allowed(self.client, &ch.c, now) {
                    if let Some(id) = &hold {
                        if !answered.contains(id)
                            && crate::brake::answer(self.client, id, true).is_ok()
                        {
                            answered.push(id.clone());
                        }
                        if answered.contains(id) {
                            retry.push(p.clone());
                            continue;
                        }
                    }
                }
                match report.held.iter_mut().find(|h| h.c == ch.c) {
                    Some(h) => {
                        h.count += 1;
                        if h.hold.is_none() {
                            h.hold = hold;
                        }
                    }
                    None => report.held.push(crate::brake::Held {
                        c: ch.c.clone(),
                        count: 1,
                        total: self.source.count(&ch.c).unwrap_or(0).saturating_add(1),
                        hold,
                    }),
                }
                continue;
            }
            if ch.deleted && error == Some("kept") {
                // the person said Keep them: the thing comes back here, and its delete no longer waits
                if self
                    .source
                    .keep_back(&ch.c, &ch.id, p.mark)
                    .map_err(SyncError::store)?
                {
                    report.kept_back += 1;
                }
                continue;
            }
            if result.get("ok").and_then(Value::as_bool) == Some(true) {
                let rev = result.get("rev").and_then(Value::as_i64).unwrap_or(0);
                self.source
                    .sent(&ch.c, &ch.id, rev, p.mark)
                    .map_err(SyncError::store)?;
                // deleted from Plenty Connect only (Plenty Connect 0.35.5): taken, not stored; kept here from now on
                if result.get("dropped").and_then(Value::as_bool) == Some(true) {
                    dropped.push((ch.c.clone(), ch.id.clone()));
                }
                if ch.deleted {
                    report.deleted += 1;
                } else {
                    report.sent += 1;
                }
            } else if result.get("conflict").and_then(Value::as_bool) == Some(true) {
                let current = result.get("current");
                // two phones changed it: both versions kept for the person to choose (K8)
                if let Some(cur) = current
                    .filter(|c| watched && c.get("deleted").and_then(Value::as_bool) != Some(true))
                {
                    let theirs = cur.get("data").cloned().unwrap_or(Value::Null);
                    if let Some(mine) = ch.data.as_ref().filter(|m| !ch.deleted && **m != theirs) {
                        crate::clash::note(
                            self.client,
                            crate::clash::Clash {
                                c: ch.c.clone(),
                                id: ch.id.clone(),
                                mine: mine.clone(),
                                theirs,
                                at: now,
                            },
                        )?;
                    }
                }
                let rev = current
                    .and_then(|c| c.get("rev"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let already_gone =
                    current.is_none_or(|c| c.get("deleted").and_then(Value::as_bool) == Some(true));
                if ch.deleted && already_gone {
                    self.source
                        .sent(&ch.c, &ch.id, rev, p.mark)
                        .map_err(SyncError::store)?;
                    report.deleted += 1;
                } else {
                    let mut again = p.clone();
                    again.change.base = Some(rev);
                    retry.push(again);
                }
            } else {
                report.failed += 1;
                if let Some(problem) = RecordProblem::of(result, &ch.id, &ch.c, prefix) {
                    report.problems.push(problem);
                }
            }
        }
        // results the server left out: not kept
        report.failed += batch.len().saturating_sub(results.len());
        crate::kept_here::keep(self.client, &dropped)?;
        Ok(retry)
    }

    /// Fetches everything new on the server for the app's collections, a page at a time, and applies it. Remembers
    /// how far it got after every page.
    #[cfg_attr(not(any(test, feature = "testkit")), allow(dead_code))]
    pub(crate) fn pull(&self, report: &mut Report) -> Result<(), SyncError> {
        let collections = self.source.collections();
        self.pull_these(&collections, report, &mut |r| {
            self.source.apply(r).map_err(SyncError::store)
        })
    }

    /// Fetches everything new in `collections` and hands each record to `apply` (the round applies each by its
    /// kind). Remembers how far it got after every page, under [`pull_key`] of `collections`.
    pub(crate) fn pull_these(
        &self,
        collections: &[String],
        report: &mut Report,
        apply: &mut dyn FnMut(&Record) -> Result<(), SyncError>,
    ) -> Result<(), SyncError> {
        if collections.is_empty() {
            return Ok(());
        }
        let key = pull_key(collections);
        let ledger = self.client.ledger();
        let mut since: i64 = ledger
            .get(&key)
            .map_err(SyncError::store)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        for _ in 0..MAX_PAGES {
            let path = page_path(collections, since);
            let answer = self.client.call_sync("GET", &path, None)?;
            self.take_page(&answer, report, apply)?;
            let until = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
            ledger
                .put(&key, &until.to_string())
                .map_err(SyncError::store)?;
            if answer.get("more").and_then(Value::as_bool) != Some(true) || until <= since {
                break;
            }
            since = until;
        }
        Ok(())
    }

    /// Where the next pull of `collections` starts (0: from the beginning).
    pub(crate) fn pull_mark(&self, collections: &[String]) -> Result<i64, SyncError> {
        Ok(self
            .client
            .ledger()
            .get(&pull_key(collections))
            .map_err(SyncError::store)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0))
    }

    /// Sets where the next pull of `collections` starts.
    pub(crate) fn set_pull_mark(
        &self,
        collections: &[String],
        until: i64,
    ) -> Result<(), SyncError> {
        self.client
            .ledger()
            .put(&pull_key(collections), &until.to_string())
            .map_err(SyncError::store)
    }

    /// Fetches `collections` from `since` and applies each record, keeping no mark (Plenty Core 0.34.6: the
    /// collections a restore didn't bring down, on the first pull after it). Where it got to, whether anything came,
    /// and whether every page came.
    pub(crate) fn pull_pages(
        &self,
        collections: &[String],
        mut since: i64,
        report: &mut Report,
        apply: &mut dyn FnMut(&Record) -> Result<(), SyncError>,
    ) -> Result<(i64, bool, bool), SyncError> {
        let mut any = false;
        for _ in 0..MAX_PAGES {
            let path = page_path(collections, since);
            let answer = self.client.call_sync("GET", &path, None)?;
            any |= self.take_page(&answer, report, apply)?;
            let until = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
            if answer.get("more").and_then(Value::as_bool) != Some(true) || until <= since {
                return Ok((until.max(since), any, true));
            }
            since = until;
        }
        Ok((since, any, false))
    }

    /// Starts every pull of `collections` from the beginning next time (a forced resync).
    pub(crate) fn reset_pull(&self, collections: &[String]) -> Result<(), SyncError> {
        self.client
            .ledger()
            .remove(&pull_key(collections))
            .map_err(SyncError::store)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_pull_is_what_came_and_what_the_server_still_counts() {
        // Plenty Connect 0.35.5's `total` counts this page and every page after it
        let page = json!({ "changes": [], "until": 9, "more": true,
            "totals": { "calls": 5120 }, "total": 5120 });
        assert_eq!(page_total(&page), Some(5120));
        assert_eq!(whole(1000, page_total(&page)), Some(6120));
        // an older server: "N so far"
        assert_eq!(page_total(&json!({ "changes": [], "more": false })), None);
        assert_eq!(whole(1000, None), None);
    }

    #[test]
    fn every_page_asks_for_totals_and_deletes_kept_here() {
        let cols = ["contacts".to_string(), "calls".to_string()];
        let path = page_path(&cols, 42);
        assert_eq!(
            path,
            "/api/v1/sync?c=contacts,calls&since=42&limit=1000&totals=1&kept=1"
        );
    }

    #[test]
    fn a_kept_delete_is_told_apart() {
        let v = json!({ "c": "notes", "id": "x", "rev": 9, "owner": "p_1", "share": "private",
            "deleted": true, "data": null, "gone": "kept" });
        let kept: Record = serde_json::from_value(v).unwrap();
        assert!(crate::kept_here::is_kept_delete(&kept));
        let mut ordinary = kept.clone();
        ordinary.gone = None;
        assert!(!crate::kept_here::is_kept_delete(&ordinary));
        let mut unshared = kept;
        unshared.gone = Some("unshared".into());
        assert!(!crate::kept_here::is_kept_delete(&unshared));
    }
}
