//! Core's own family door, made from an app's [`SyncApp`] (Plenty Core 0.34.0, plan 1.3): no app writes its own
//! door again. It answers status from the client and the kept state, starts Sync now as a round on a thread (the
//! answer comes once the state says syncing), answers `state`, gives codes (the bare word `removed` when the server
//! took this app off, so the asker moves on), joins (then runs the first round), leaves (always, even when the server
//! can't be reached), and keeps the interval in Core's schedule. Talk, Phone, Messages and Contacts get a door this
//! way too (TALK-06).

use std::sync::Arc;

use crate::family::{Door, Pairing, Started, Status, REMOVED};
use crate::link::JoinLink;
use crate::round::{self, SyncApp, Why};
use crate::state::SyncState;

/// What the phone does around the door: the shell fills these in.
pub struct Around {
    /// This phone's group (`plenty_shell::phone::group`), for status.
    pub group: Option<String>,
    /// This phone's name, for a join that names none.
    pub device_name: String,
    /// Schedules the background round again after the interval changed (the shell's `sync_job::ensure`).
    pub reschedule: Box<dyn Fn() + Send + Sync>,
    /// A line in the phone's log (ids and counts only).
    pub log: Arc<dyn Fn(&str) + Send + Sync>,
}

/// The door for one app.
pub struct CoreDoor {
    app: Arc<dyn SyncApp>,
    around: Around,
}

impl CoreDoor {
    /// The door for `app`.
    pub fn new(app: Arc<dyn SyncApp>, around: Around) -> CoreDoor {
        CoreDoor { app, around }
    }

    /// Starts a round on a thread now, unless one runs already. Returns once the state says syncing.
    pub fn start(
        app: &Arc<dyn SyncApp>,
        why: Why,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> Started {
        let Some(running) = round::claim(app.as_ref()) else {
            return Started::Already;
        };
        let app = app.clone();
        std::thread::spawn(move || {
            let out = round::run_claimed(app.as_ref(), why, running);
            log(&match out {
                Ok(o) => format!(
                    "sync ({}): sent {}, brought down {}, refused {}",
                    why.word(),
                    o.report.sent + o.report.deleted,
                    o.counts().brought_down(),
                    o.report.failed
                ),
                Err(e) => format!("sync ({}): stopped, {}", why.word(), e.code),
            });
        });
        Started::Now
    }
}

impl Door for CoreDoor {
    fn status(&self) -> Status {
        let c = self.app.client();
        let s = SyncState::read(&self.app.dir());
        Status {
            joined: c.is_joined(),
            server: c.server_id(),
            house: c.server_name(),
            person: c.person_name(),
            device: c.device_name(),
            last_sync: s.last_ok,
            problem: s
                .problem
                .clone()
                .or_else(|| s.restore_problem.clone())
                .or_else(|| s.refused.first().cloned()),
            can: Vec::new(),
            group: self.around.group.clone(),
            syncing: s.syncing,
            last_try: s.last_try,
            received: i64::try_from(s.last.map(|l| l.brought_down()).unwrap_or(0)).unwrap_or(0),
            removed: s.removed,
            checked: c.last_heard(),
        }
    }

    fn can_sync_now(&self) -> bool {
        true
    }

    fn sync(&self, resync: bool) -> Started {
        (self.around.log)(&format!("door: sync (resync {resync})"));
        CoreDoor::start(
            &self.app,
            if resync { Why::Resync } else { Why::SyncNow },
            self.around.log.clone(),
        )
    }

    fn state(&self) -> Option<SyncState> {
        Some(SyncState::read(&self.app.dir()))
    }

    fn code(&self, app: &str) -> Result<Option<String>, String> {
        let c = self.app.client();
        match c.join_codes(&[app]) {
            Ok(codes) => Ok(codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l)),
            Err(e) if matches!(e.code.as_str(), "removed" | "replaced" | "auth") => {
                SyncState::update(&self.app.dir(), |s| s.removed = true);
                Err(REMOVED.into())
            }
            Err(e) => Err(e.message),
        }
    }

    fn join(&self, link: &JoinLink, device: &str, interval: Option<i32>) -> Result<(), String> {
        let name = if device.trim().is_empty() {
            self.around.device_name.clone()
        } else {
            device.to_string()
        };
        let c = self.app.client();
        c.join(link, &name, None).map_err(|e| e.message)?;
        let _ = c.hello();
        SyncState::update(&self.app.dir(), |s| s.removed = false);
        if let Some(m) = interval {
            crate::schedule::set_minutes(&self.app.dir(), i64::from(m));
        }
        (self.around.reschedule)();
        CoreDoor::start(&self.app, Why::Joined, self.around.log.clone());
        Ok(())
    }

    fn leave(&self) {
        let _ = self.app.client().leave(false);
        SyncState::update(&self.app.dir(), SyncState::forget_server);
        self.app.left();
        (self.around.log)("door: left");
    }

    fn interval(&self, minutes: i32) {
        crate::schedule::set_minutes(&self.app.dir(), i64::from(minutes));
        (self.around.reschedule)();
    }

    fn pairings(&self) -> Vec<Pairing> {
        self.app.pairings()
    }

    fn unpair(&self, id: &str) -> bool {
        self.app.unpair(id)
    }

    fn family_store(&self) -> Option<crate::family_store::Shared<'_>> {
        self.app.family_store()
    }

    fn my_card(&self) -> Option<crate::family::MyCard> {
        self.app.my_card()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use crate::fake::{client, FakeServer, MemSource, TestClock};
    use crate::family::{answer, Bundle, Value};
    use crate::kinds::Collection;
    use crate::state::is_running;
    use plenty_model::source::{RestoreApp, SyncSource};
    use std::path::PathBuf;

    struct App {
        client: crate::Client,
        source: MemSource,
        dir: PathBuf,
        gate: std::sync::Mutex<()>,
    }

    impl SyncApp for App {
        fn collections(&self) -> Vec<Collection> {
            vec![Collection::things("notes")]
        }
        fn source(&self) -> &dyn SyncSource {
            &self.source
        }
        fn restore(&self) -> Box<dyn RestoreApp + '_> {
            Box::new(
                self.source
                    .restore_for(&self.client.prefix().unwrap_or_default()),
            )
        }
        fn client(&self) -> &crate::Client {
            &self.client
        }
        fn dir(&self) -> PathBuf {
            self.dir.clone()
        }
        fn before_push(&self) -> Result<(), crate::SyncError> {
            // a test holds the round here, to see the door's answer while it runs
            drop(self.gate.lock().unwrap());
            Ok(())
        }
    }

    fn door(server: &Arc<FakeServer>, dir: &std::path::Path) -> (Arc<App>, CoreDoor) {
        let app = Arc::new(App {
            client: client(server, "notes", "pixel", Arc::new(TestClock::default())),
            source: MemSource::new(&["notes"]),
            dir: dir.to_path_buf(),
            gate: std::sync::Mutex::new(()),
        });
        let d = CoreDoor::new(
            app.clone(),
            Around {
                group: Some("pixel".into()),
                device_name: "Pixel 9a".into(),
                reschedule: Box::new(|| {}),
                log: Arc::new(|_: &str| {}),
            },
        );
        (app, d)
    }

    fn wait_until_idle(dir: &std::path::Path) {
        for _ in 0..500 {
            if !is_running(dir) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the round never ended");
    }

    #[test]
    fn sync_now_answers_once_the_state_says_syncing() {
        let server = FakeServer::new("Declan");
        let d = tempfile::tempdir().unwrap();
        let (app, door) = door(&server, d.path());
        app.client.join(&server.invite(), "Pixel 9a", None).unwrap();
        let held = app.gate.lock().unwrap();
        let b = answer(
            &door,
            "sync",
            None,
            &Bundle::new(),
            "org.plentysoftware.connect",
        )
        .unwrap();
        assert_eq!(b.get("started"), Some(&Value::Bool(true)));
        // the answer came with the round running, and the state says so
        let s = answer(
            &door,
            "state",
            None,
            &Bundle::new(),
            "org.plentysoftware.connect",
        )
        .unwrap();
        assert_eq!(s.get("syncing"), Some(&Value::Bool(true)));
        assert!(
            Status::from_bundle(&answer(&door, "status", None, &Bundle::new(), "x").unwrap())
                .syncing
        );
        // a second Sync now joins the one running
        assert_eq!(door.sync(false), Started::Already);
        drop(held);
        wait_until_idle(d.path());
        let s = door.state().unwrap();
        assert!(!s.syncing && s.problem.is_none());
    }

    #[test]
    fn a_removed_app_answers_the_bare_word() {
        let server = FakeServer::new("Declan");
        let d = tempfile::tempdir().unwrap();
        let (app, door) = door(&server, d.path());
        app.client.join(&server.invite(), "Pixel 9a", None).unwrap();
        assert!(door.code("org.plentysoftware.todo").unwrap().is_some());
        server.remove(&app.client.device_id().unwrap(), true);
        let b = answer(
            &door,
            "code",
            None,
            &Bundle::new(),
            "org.plentysoftware.todo",
        )
        .unwrap();
        assert_eq!(b.get("problem"), Some(&Value::Text(REMOVED.into())));
        assert!(door.status().removed);
    }

    #[test]
    fn leaving_always_works_even_with_the_server_down() {
        let server = FakeServer::new("Declan");
        let d = tempfile::tempdir().unwrap();
        let (app, door) = door(&server, d.path());
        app.client.join(&server.invite(), "Pixel 9a", None).unwrap();
        server.down.store(true, std::sync::atomic::Ordering::SeqCst);
        door.leave();
        assert!(!app.client.is_joined());
        // and through the client, the server couldn't be told and the phone left anyway
        let app2 = client(&server, "notes", "tablet", Arc::new(TestClock::default()));
        server
            .down
            .store(false, std::sync::atomic::Ordering::SeqCst);
        app2.join(&server.invite(), "Pixel 9a", None).unwrap();
        server.down.store(true, std::sync::atomic::Ordering::SeqCst);
        let left = app2.leave_server(true).unwrap();
        assert!(!left.told && !app2.is_joined());
    }

    #[test]
    fn joining_through_the_door_runs_the_first_round() {
        let server = FakeServer::new("Declan");
        server.put(
            "notes",
            "dev_99999999.1",
            serde_json::json!({"title": "Hi"}),
        );
        let d = tempfile::tempdir().unwrap();
        let (app, door) = door(&server, d.path());
        let link = server.invite();
        door.join(&link, "", Some(60)).unwrap();
        wait_until_idle(d.path());
        assert!(app.client.is_joined());
        assert_eq!(crate::schedule::minutes(d.path()), 60);
        let s = door.state().unwrap();
        assert!(
            s.first_pull_done(app.client.device_id().as_deref()),
            "{s:?}"
        );
    }
}
