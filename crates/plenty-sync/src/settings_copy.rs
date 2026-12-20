//! Every app's settings kept on Plenty Connect (the Kotlin `ConnectSettingsCopy`, 0.21.3): one private record per
//! person per app in `settings`, `<app>-<person id>`. It's the app's settings file, so the same rules hold as for a
//! settings file (`plenty-backup`'s settings rules, applied by the app). A new phone takes the server's copy; after
//! that the last change wins. Runs after the app's own sync, only on a server with `settings-copy`.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::client::Client;
use crate::error::SyncError;

/// The collection.
pub const COLL: &str = "settings";
/// The server's feature.
pub const FEATURE: &str = "settings-copy";

/// The app's settings file as JSON, and putting a copy back (through the settings rules).
pub trait SettingsFile {
    /// The settings file (secrets and this phone's own left out).
    fn settings_json(&self) -> Value;
    /// Puts settings back from a copy, through the settings rules.
    fn take_copy(&self, settings: &Value);
}

/// What to do this sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Nothing changed.
    Nothing,
    /// Take the server's copy.
    TakeTheirs,
    /// Send this phone's.
    SendOurs,
}

/// Decides from hashes: `ours` now; `sent` right after this phone last sent or took a copy (`None`: a new phone);
/// `theirs` the server's copy now (`None`: none yet); `seen` the server's copy the last time this phone looked.
///
/// ```
/// use plenty_sync::settings_copy::{plan, Step};
/// assert_eq!(plan("a", None, Some("b"), None), Step::TakeTheirs);
/// assert_eq!(plan("a", None, None, None), Step::SendOurs);
/// ```
pub fn plan(ours: &str, sent: Option<&str>, theirs: Option<&str>, seen: Option<&str>) -> Step {
    match (theirs, sent) {
        (None, _) => {
            if Some(ours) != sent {
                Step::SendOurs
            } else {
                Step::Nothing
            }
        }
        (Some(t), None) => {
            if t == ours {
                Step::Nothing
            } else {
                Step::TakeTheirs
            }
        }
        (Some(t), Some(s)) => {
            if ours != s {
                Step::SendOurs
            } else if Some(t) != seen {
                Step::TakeTheirs
            } else {
                Step::Nothing
            }
        }
    }
}

/// A stable fingerprint of a settings file (without its `app`).
pub fn hash(settings: &Value) -> String {
    let mut copy = settings.clone();
    if let Value::Object(m) = &mut copy {
        m.remove("app");
    }
    URL_SAFE_NO_PAD.encode(Sha256::digest(copy.to_string().as_bytes()))
}

const REV: &str = "connect.settings_copy.rev";
const SENT: &str = "connect.settings_copy.sent";
const SEEN: &str = "connect.settings_copy.seen";
const THEIRS: &str = "connect.settings_copy.theirs";
const PULL: &str = "connect.settings_copy.since";

impl Client {
    /// Keeps this app's settings in step with the server's copy. Returns what it did.
    pub fn settings_copy(&self, file: &dyn SettingsFile) -> Result<Step, SyncError> {
        let hello = self.hello()?;
        if !hello
            .get("features")
            .and_then(Value::as_array)
            .is_some_and(|f| f.iter().any(|x| x == FEATURE))
        {
            return Ok(Step::Nothing);
        }
        let me = self.person_id().ok_or_else(SyncError::not_joined)?;
        let id = format!("{}-{me}", self.app());
        let l = self.ledger();
        let get = |k: &str| l.get(k).ok().flatten();
        let put = |k: &str, v: &str| l.put(k, v).map_err(SyncError::store);
        let mut rev: i64 = get(REV).and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut theirs: Option<Value> = None;
        let mut since: i64 = get(PULL).and_then(|v| v.parse().ok()).unwrap_or(0);
        for _ in 0..50 {
            let a = self.call_sync(
                "GET",
                &format!("/api/v1/sync?c={COLL}&since={since}&limit=1000"),
                None,
            )?;
            for ch in a
                .get("changes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if ch.get("id").and_then(Value::as_str) == Some(&id)
                    && ch.get("owner").and_then(Value::as_str) == Some(&me)
                {
                    rev = ch.get("rev").and_then(Value::as_i64).unwrap_or(rev);
                    theirs = if ch.get("deleted").and_then(Value::as_bool) == Some(true) {
                        None
                    } else {
                        ch.get("data")
                            .and_then(|d| d.get("settings"))
                            .filter(|s| s.is_object())
                            .cloned()
                    };
                }
            }
            since = a.get("until").and_then(Value::as_i64).unwrap_or(since);
            put(PULL, &since.to_string())?;
            if a.get("more").and_then(Value::as_bool) != Some(true) {
                break;
            }
        }
        if theirs.is_none() {
            // nothing new since last time: the copy last seen is still the server's
            theirs = get(THEIRS).and_then(|t| serde_json::from_str(&t).ok());
        }
        let ours_json = file.settings_json();
        let ours = hash(&ours_json);
        let theirs_hash = theirs.as_ref().map(hash);
        let step = plan(
            &ours,
            get(SENT).as_deref(),
            theirs_hash.as_deref(),
            get(SEEN).as_deref(),
        );
        match step {
            Step::Nothing => {
                put(REV, &rev.to_string())?;
                match &theirs_hash {
                    Some(h) => put(SEEN, h)?,
                    None => l.remove(SEEN).map_err(SyncError::store)?,
                }
                if get(SENT).is_none() {
                    put(SENT, &ours)?;
                }
            }
            Step::TakeTheirs => {
                let Some(t) = theirs else {
                    return Ok(Step::Nothing);
                };
                file.take_copy(&t);
                // what's here now (protected and this phone's own settings can differ) counts as sent
                put(SENT, &hash(&file.settings_json()))?;
                put(SEEN, theirs_hash.as_deref().unwrap_or(""))?;
                put(THEIRS, &t.to_string())?;
                put(REV, &rev.to_string())?;
            }
            Step::SendOurs => {
                let change = json!({ "c": COLL, "id": id, "base": rev, "share": "private", "data": { "kind": "settings", "app": self.app(), "changed": self.clock().now_ms(), "settings": ours_json } });
                let a = self.call_sync(
                    "POST",
                    "/api/v1/sync",
                    Some(&json!({ "lastWins": true, "changes": [change] })),
                )?;
                let r = a
                    .get("results")
                    .and_then(Value::as_array)
                    .and_then(|x| x.first())
                    .cloned()
                    .unwrap_or(Value::Null);
                if r.get("ok").and_then(Value::as_bool) == Some(true) {
                    put(SENT, &ours)?;
                    put(SEEN, &ours)?;
                    put(THEIRS, &ours_json.to_string())?;
                    put(
                        REV,
                        &r.get("rev")
                            .and_then(Value::as_i64)
                            .unwrap_or(rev)
                            .to_string(),
                    )?;
                }
            }
        }
        Ok(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan() {
        assert_eq!(plan("a", Some("a"), None, None), Step::Nothing);
        assert_eq!(plan("a", None, Some("a"), None), Step::Nothing);
        assert_eq!(plan("b", Some("a"), Some("a"), Some("a")), Step::SendOurs);
        assert_eq!(plan("a", Some("a"), Some("c"), Some("a")), Step::TakeTheirs);
        assert_eq!(plan("a", Some("a"), Some("a"), Some("a")), Step::Nothing);
        assert_eq!(
            hash(&json!({ "app": "x", "Prefs": {} })),
            hash(&json!({ "app": "y", "Prefs": {} }))
        );
    }
}
