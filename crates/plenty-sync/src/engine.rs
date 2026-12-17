//! Push and pull for an app whose records live in a [`SyncSource`] (`docs/PLENTY-CORE.md` §10): everything waiting
//! is sent (up to 1000 a send, on top of the server's rev, the last change winning), then everything new on the
//! server is fetched a page at a time and applied. Refusals come back as [`RecordProblem`]s with plain words, and
//! stay waiting to be sent.

use plenty_model::record::{Change, Record};
use plenty_model::source::{Pending, SyncSource};
use plenty_protocol::problem::RecordProblem;
use serde_json::{json, Value};

use crate::client::Client;
use crate::error::SyncError;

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
}

/// The engine for one app.
pub struct Engine<'a> {
    client: &'a Client,
    source: &'a dyn SyncSource,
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
        Engine { client, source }
    }

    /// Sends what's waiting, then fetches what's new.
    pub fn sync(&self) -> Result<Report, SyncError> {
        let mut report = Report::default();
        self.push(&mut report)?;
        self.pull(&mut report)?;
        Ok(report)
    }

    /// A sync that first takes your own things back after a reinstall or on a new phone (`Client::restore`, the
    /// Kotlin `ConnectRestore`), then sends and fetches. Every app that syncs its own things syncs this way (Plenty
    /// Core 0.32.0: no app called the restore, so a reinstall left your things on the old install's name; Recipes'
    /// Household check). The restore does nothing unless there's something to take back. An app whose records are
    /// in `plenty-store` passes `plenty_store::StoreRestore::new(&store, &prefix, &collections)`.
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
    /// prefix), then `rekey` gives them their ids (`plenty_store::rekey::on_join`). Nothing is sent until that's done;
    /// call it before [`Engine::sync`] (Plenty Core 0.32.0, from the seven apps' own `ready`). Its words come back as
    /// the problem when `rekey` fails.
    pub fn ready_to_push(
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
    pub fn push(&self, report: &mut Report) -> Result<(), SyncError> {
        let prefix = self.client.prefix().ok_or_else(SyncError::not_joined)?;
        for c in self.source.collections() {
            let pending: Vec<Pending> = self
                .source
                .pending(&c)
                .map_err(SyncError::store)?
                .into_iter()
                .filter(|p| !self.source.stays_here(&p.change))
                .collect();
            for batch in pending.chunks(BATCH) {
                let retry = self.send(batch, &prefix, report)?;
                if !retry.is_empty() {
                    // an older server (no lastWins) had a newer copy: this phone's goes on top of it once
                    let again = self.send(&retry, &prefix, report)?;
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
        }
        Ok(())
    }

    fn send(
        &self,
        batch: &[Pending],
        prefix: &str,
        report: &mut Report,
    ) -> Result<Vec<Pending>, SyncError> {
        let changes: Vec<&Change> = batch.iter().map(|p| &p.change).collect();
        let answer = self.client.call(
            "POST",
            "/api/v1/sync",
            Some(&json!({ "lastWins": true, "changes": changes })),
        )?;
        let Some(results) = answer.get("results").and_then(Value::as_array) else {
            report.failed += batch.len();
            return Ok(Vec::new());
        };
        let mut retry = Vec::new();
        for (p, result) in batch.iter().zip(results.iter()) {
            let ch = &p.change;
            if result.get("ok").and_then(Value::as_bool) == Some(true) {
                let rev = result.get("rev").and_then(Value::as_i64).unwrap_or(0);
                self.source
                    .sent(&ch.c, &ch.id, rev, p.mark)
                    .map_err(SyncError::store)?;
                if ch.deleted {
                    report.deleted += 1;
                } else {
                    report.sent += 1;
                }
            } else if result.get("conflict").and_then(Value::as_bool) == Some(true) {
                let current = result.get("current");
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
        Ok(retry)
    }

    /// Fetches everything new on the server for the app's collections, a page at a time, and applies it. Remembers
    /// how far it got after every page.
    pub fn pull(&self, report: &mut Report) -> Result<(), SyncError> {
        let collections = self.source.collections();
        if collections.is_empty() {
            return Ok(());
        }
        let key = pull_key(&collections);
        let ledger = self.client.ledger();
        let mut since: i64 = ledger
            .get(&key)
            .map_err(SyncError::store)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        for _ in 0..MAX_PAGES {
            let answer = self.client.call(
                "GET",
                &format!(
                    "/api/v1/sync?c={}&since={since}&limit={PAGE}",
                    collections.join(",")
                ),
                None,
            )?;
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
                self.source.apply(&record).map_err(SyncError::store)?;
                report.received += 1;
            }
            since = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
            ledger
                .put(&key, &since.to_string())
                .map_err(SyncError::store)?;
            if answer.get("more").and_then(Value::as_bool) != Some(true) {
                break;
            }
        }
        Ok(())
    }

    /// Starts every pull from the beginning next time (a forced resync).
    pub fn reset_pull(&self) -> Result<(), SyncError> {
        self.client
            .ledger()
            .remove(&pull_key(&self.source.collections()))
            .map_err(SyncError::store)
    }
}
