//! The one join runner (Plenty Core 0.34.0, plan 1.2), the part that runs off the screen: join, hello, the schedule,
//! then the first restoring round, in that order, with a word for each step and one honest result. The join page
//! (`plenty_ui::join_start`) stays up with the loading bar until [`join_and_sync`] returns; it never goes back to the
//! first-open screen. Every return is logged with why (Talk's silent Join, 20 Dec: "connect: took over 0 details"
//! and nothing else).
//!
//! Joining through another app ([`join_through_donors`]) asks the donors in plan 1.5's order first.

use crate::family::{code_from_donors, Bundle, NoDonor, Status};
use crate::link::JoinLink;
use crate::round::{self, SyncApp, Why};
use crate::state::SyncState;

/// Where the runner is, for the page's line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Asking the other Plenty apps here for a code.
    Asking,
    /// Joining the server.
    Joining,
    /// Bringing your things down from the household (its name).
    Getting(String),
}

/// What joining did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    /// The household's name.
    pub house: String,
    /// Things that came down: fetched and taken back.
    pub brought_back: usize,
    /// Joined, but the first round didn't bring everything (its words; the next round tries again).
    pub problem: Option<String>,
    /// What came down but can't go into the phone yet, in the app's words (Plenty Core 0.34.6;
    /// [`SyncApp::waiting`]): the Got it page says it.
    pub waiting: Option<String>,
}

/// Why joining didn't happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotJoined {
    /// No app here could give a code (the page offers Scan and Paste, saying so).
    NoDonor(NoDonor),
    /// The server said no or couldn't be reached: its words, with the address tried.
    Failed(String),
}

/// Joins `app` with `link` as `device_name`, then runs its first round. `scheduled`: the shell's schedule, called
/// once joined; `progress`: each step; `log`: a line for the phone's log (ids and counts only).
pub fn join_and_sync(
    app: &dyn SyncApp,
    link: &JoinLink,
    device_name: &str,
    scheduled: &dyn Fn(),
    progress: &dyn Fn(Step),
    log: &dyn Fn(&str),
) -> Result<Joined, NotJoined> {
    let c = app.client();
    progress(Step::Joining);
    log("join: joining");
    if let Err(e) = c.join(link, device_name, None) {
        log(&format!(
            "join: stopped, the server said {} ({})",
            e.code, e.status
        ));
        return Err(NotJoined::Failed(e.message));
    }
    if let Err(e) = c.hello() {
        log(&format!("join: joined, hello said {}", e.code));
    }
    SyncState::update(&app.dir(), |s| {
        s.removed = false;
        s.first_pull_for = None;
        // a new join's first pull counts from nothing (the join-progress hook, Plenty Core 0.35.4)
        s.getting = None;
    });
    // the first pull fetches everything of yours, whatever an earlier join had fetched
    let names = crate::kinds::in_order(&app.collections());
    if let Err(e) = crate::engine::Engine::new(c, app.source()).reset_pull(&names) {
        log(&format!(
            "join: the pull mark couldn't be reset ({})",
            e.code
        ));
    }
    scheduled();
    let house = c.server_name().unwrap_or_default();
    progress(Step::Getting(house.clone()));
    let mut out = round::run(app, Why::Joined);
    // a round started a moment earlier (the schedule's first run) finishes first; then this one runs
    for _ in 0..240 {
        match &out {
            Err(e) if e.code == "busy" => {
                c.clock().sleep_ms(500);
                out = round::run(app, Why::Joined);
            }
            _ => break,
        }
    }
    let joined = match out {
        Ok(o) => Joined {
            house,
            brought_back: o.counts().brought_down(),
            problem: o
                .restore_problem
                .clone()
                .or_else(|| o.report.problems.first().map(|p| p.words())),
            waiting: o.waiting.clone(),
        },
        Err(e) => {
            log(&format!("join: joined, the first sync stopped: {}", e.code));
            Joined {
                house,
                brought_back: 0,
                problem: Some(e.message),
                waiting: app.waiting(),
            }
        }
    };
    log(&format!(
        "join: done, brought back {}{}",
        joined.brought_back,
        if joined.problem.is_some() {
            ", with a problem"
        } else {
            ""
        }
    ));
    Ok(joined)
}

/// Joins through another Plenty app on this phone: asks each donor (in order, [`crate::family::donors`]) for a
/// code with `ask`, then [`join_and_sync`].
pub fn join_through_donors(
    app: &dyn SyncApp,
    donors: &[(String, Status)],
    ask: &mut dyn FnMut(&str) -> Option<Bundle>,
    device_name: &str,
    scheduled: &dyn Fn(),
    progress: &dyn Fn(Step),
    log: &dyn Fn(&str),
) -> Result<Joined, NotJoined> {
    progress(Step::Asking);
    let (from, link) = match code_from_donors(donors, ask) {
        Ok(found) => found,
        Err(no) => {
            log(&format!(
                "join: no code from the apps here ({})",
                no.log_line()
            ));
            return Err(NotJoined::NoDonor(no));
        }
    };
    log(&format!("join: a code from {from}"));
    join_and_sync(app, &link, device_name, scheduled, progress, log)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use crate::door::{Around, CoreDoor};
    use crate::fake::{client_kept, FakeServer, MemLedger, MemSource, TestClock};
    use crate::family::{answer, donors, Door, CONNECT};
    use crate::kinds::Collection;
    use plenty_model::source::{RestoreApp, SyncSource};
    use serde_json::json;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    struct App {
        client: crate::Client,
        source: MemSource,
        dir: PathBuf,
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
    }

    struct Phone {
        server: Arc<FakeServer>,
        ledger: Arc<MemLedger>,
        dir: tempfile::TempDir,
        app: &'static str,
        group: &'static str,
    }

    impl Phone {
        fn new(server: &Arc<FakeServer>, app: &'static str, group: &'static str) -> Phone {
            Phone {
                server: server.clone(),
                ledger: Arc::new(MemLedger::default()),
                dir: tempfile::tempdir().unwrap(),
                app,
                group,
            }
        }
        /// The app started (again): a new client over what's kept.
        fn open(&self) -> Arc<App> {
            Arc::new(App {
                client: client_kept(
                    &self.server,
                    self.app,
                    self.group,
                    Arc::new(TestClock::default()),
                    self.ledger.clone(),
                ),
                source: MemSource::new(&["notes"]),
                dir: self.dir.path().to_path_buf(),
            })
        }
    }

    fn quiet(_: &str) {}

    fn steps() -> (Arc<Mutex<Vec<Step>>>, impl Fn(Step)) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        (seen, move |st| s.lock().unwrap().push(st))
    }

    #[test]
    fn yes_joins_then_gets_your_things_then_got_it() {
        let server = FakeServer::new("Declan");
        server.put(
            "notes",
            "dev_77777777.1",
            json!({"title": "From the tablet"}),
        );
        let phone = Phone::new(&server, "notes", "pixel");
        let app = phone.open();
        let (seen, progress) = steps();
        let scheduled = Mutex::new(0);
        let logged = Mutex::new(Vec::<String>::new());
        let j = join_and_sync(
            app.as_ref(),
            &server.invite(),
            "Pixel 9a",
            &|| *scheduled.lock().unwrap() += 1,
            &progress,
            &|l| logged.lock().unwrap().push(l.to_string()),
        )
        .unwrap();
        assert_eq!(j.house, "Home");
        assert_eq!(j.brought_back, 1);
        assert!(j.problem.is_none());
        assert_eq!(
            *seen.lock().unwrap(),
            [Step::Joining, Step::Getting("Home".into())]
        );
        assert_eq!(*scheduled.lock().unwrap(), 1);
        // every return says why in the log
        assert!(logged
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .starts_with("join: done"));
        // the home screen is filled before Got it: the thing is on the phone already
        assert_eq!(app.source.all("notes").len(), 1);
    }

    #[test]
    fn a_server_that_cant_be_reached_says_where_it_tried() {
        let server = FakeServer::new("Declan");
        let phone = Phone::new(&server, "notes", "pixel");
        let app = phone.open();
        server.down.store(true, std::sync::atomic::Ordering::SeqCst);
        let logged = Mutex::new(Vec::<String>::new());
        let e = join_and_sync(
            app.as_ref(),
            &server.invite(),
            "Pixel 9a",
            &|| {},
            &|_| {},
            &|l| logged.lock().unwrap().push(l.to_string()),
        )
        .unwrap_err();
        match e {
            NotJoined::Failed(w) => assert!(w.contains("192.168.1.2:8787"), "{w}"),
            other => panic!("{other:?}"),
        }
        assert!(!app.client.is_joined());
        assert!(logged
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.starts_with("join: stopped")));
    }

    #[test]
    fn swiped_away_while_joining_finishes_when_opened_again() {
        let server = FakeServer::new("Declan");
        server.put(
            "notes",
            "dev_77777777.1",
            json!({"title": "From the tablet"}),
        );
        let phone = Phone::new(&server, "notes", "pixel");
        // the join went through, then Android ended the app before its first round (and a round it began was cut
        // off: the state file still says syncing)
        {
            let app = phone.open();
            app.client.join(&server.invite(), "Pixel 9a", None).unwrap();
            SyncState {
                syncing: true,
                ..SyncState::default()
            }
            .write(phone.dir.path())
            .unwrap();
        }
        // a cold start: still joined (Talk must not forget it joined), not syncing, and its first pull is due
        let app = phone.open();
        assert!(app.client.is_joined());
        assert!(!SyncState::read(phone.dir.path()).syncing);
        assert!(round::first_pull_due(app.as_ref()));
        let o = round::run(app.as_ref(), Why::Opened).unwrap();
        assert_eq!(o.counts().brought_down(), 1);
        assert!(!round::first_pull_due(app.as_ref()));
    }

    #[test]
    fn a_removed_device_rejoins_through_the_connect_app_with_its_things() {
        let server = FakeServer::new("Declan");
        // the Connect app and Notes, joined on one phone; Notes has a note
        let connect_phone = Phone::new(&server, "connect", "pixel");
        let connect = connect_phone.open();
        connect
            .client
            .join(&server.invite(), "Pixel 9a", None)
            .unwrap();
        let notes_phone = Phone::new(&server, "notes", "pixel");
        let notes = notes_phone.open();
        join_and_sync(
            notes.as_ref(),
            &server.invite(),
            "Pixel 9a",
            &|| {},
            &|_| {},
            &quiet,
        )
        .unwrap();
        let p = notes.client.prefix().unwrap();
        notes
            .source
            .put("notes", &format!("{p}1"), json!({"title": "Shopping"}));
        round::run(notes.as_ref(), Why::SyncNow).unwrap();
        // the web page removes the whole phone; the Connect app joins again with a new QR code
        server.remove(&notes.client.device_id().unwrap(), true);
        assert!(round::run(notes.as_ref(), Why::Scheduled).is_err());
        assert!(SyncState::read(notes_phone.dir.path()).removed);
        connect
            .client
            .join(&server.invite(), "Pixel 9a", None)
            .unwrap();
        // a stale app still thinks it's joined and is asked too: it says removed, and the Connect app is asked first
        let stale_phone = Phone::new(&server, "restock", "pixel");
        let stale = stale_phone.open();
        stale
            .client
            .join(&server.invite(), "Pixel 9a", None)
            .unwrap();
        server.remove(&stale.client.device_id().unwrap(), false);
        let door_of = |a: &Arc<App>| {
            CoreDoor::new(
                a.clone(),
                Around {
                    group: Some("pixel".into()),
                    device_name: "Pixel 9a".into(),
                    reschedule: Box::new(|| {}),
                    log: Arc::new(quiet),
                },
            )
        };
        let (connect_door, stale_door) = (door_of(&connect), door_of(&stale));
        let ask_status = |d: &CoreDoor| Some(d.status().to_bundle());
        let order = donors(vec![
            ("org.plentysoftware.restock".into(), ask_status(&stale_door)),
            (CONNECT.into(), ask_status(&connect_door)),
        ]);
        assert_eq!(order[0].0, CONNECT);
        // one tap: Join again
        let mut asked = Vec::new();
        let j = join_through_donors(
            notes.as_ref(),
            &order,
            &mut |pkg| {
                asked.push(pkg.to_string());
                let d: &dyn Door = if pkg == CONNECT {
                    &connect_door
                } else {
                    &stale_door
                };
                answer(d, "code", None, &Bundle::new(), "org.plentysoftware.notes")
            },
            "Pixel 9a",
            &|| {},
            &|_| {},
            &quiet,
        )
        .unwrap();
        assert_eq!(asked, [CONNECT]);
        // the note came back under the new install's name
        assert_eq!(
            j.brought_back,
            1 + 1,
            "taken back, then fetched under its new name"
        );
        let q = notes.client.prefix().unwrap();
        assert!(notes
            .source
            .all("notes")
            .iter()
            .any(|(id, d)| id.starts_with(&q) && d["title"] == "Shopping"));
        assert!(!SyncState::read(notes_phone.dir.path()).removed);
    }

    #[test]
    fn no_app_can_give_a_code() {
        let server = FakeServer::new("Declan");
        let phone = Phone::new(&server, "notes", "pixel");
        let app = phone.open();
        let e = join_through_donors(
            app.as_ref(),
            &[],
            &mut |_| None,
            "Pixel 9a",
            &|| {},
            &|_| {},
            &quiet,
        )
        .unwrap_err();
        assert_eq!(e, NotJoined::NoDonor(NoDonor::default()));
    }
}
