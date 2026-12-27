//! The sample's use of plenty-shell: the phone, background work, notifications and permissions.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use plenty_shell::background::{schedule, When};
use plenty_shell::notify::{self, Note};
use plenty_shell::permission;
use plenty_shell::phone::Phone;
use slint::ComponentHandle;

use crate::settings::State;
use crate::{
    AnswerRowData, PickerChip, PickerLine, PickerTile, SampleWindow, SharePerson, SharePlace,
};

static PHONE: OnceLock<&'static Phone> = OnceLock::new();

/// The phone made at start, for answers that come back later (a picker's). The shell keeps it up to date when Android
/// starts the screen again in the same process (`Phone::kept`).
pub fn phone() -> Option<&'static Phone> {
    PHONE.get().copied()
}

/// At start: the phone, the notification channel, and a one-off job in five seconds. Gives whether that was
/// scheduled, and what the last job wrote down.
pub fn start(app: &slint::android::AndroidApp) -> (Result<(), String>, Option<String>) {
    let phone = match Phone::kept(app) {
        Ok(p) => *PHONE.get_or_init(|| p),
        Err(e) => return (Err(e), None),
    };
    let _ = notify::channel(phone, "sample", "Sample", false);
    // the crash note: what went wrong is kept on the phone, and offered once next time
    if let Some(dir) = phone.files() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let offset = plenty_sync::calendar_bridge::Zone::offset(
            &plenty_shell::zone::PhoneZone::new(phone),
            now,
        );
        if let Some(text) = plenty_shell::crash::take(&dir) {
            *CRASH.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
        }
        plenty_shell::crash::install(plenty_shell::crash::about(phone), dir, offset);
    }
    let ran = phone
        .files()
        .and_then(|d| std::fs::read_to_string(d.join("background-ran")).ok());
    // the checks the first screen doesn't need wait for its first frame (Plenty Core 0.34.4)
    plenty_ui::first_frame::after_first_frame(move || start_checks(phone));
    (schedule(phone, "sample-check", When::Once(5), false), ran)
}

/// The sample's start checks, once its first frame is drawn: the family door, the time zone, links out and in (only
/// what was found goes in the log).
fn start_checks(phone: &'static Phone) {
    // the family door: ask the second copy of the sample, if it's here (ids and counts only in the log)
    let other = "org.plentysoftware.sample.two";
    if let Some(b) = plenty_shell::family::ask(phone, other, "status", None, None) {
        let s = plenty_sync::family::Status::from_bundle(&b);
        phone.log(&format!(
            "family: status from the other app: {} values, joined {}, can {}",
            b.len(),
            s.joined,
            s.can.len()
        ));
        let answer = plenty_shell::family::ask(phone, other, "interval", Some("30"), None);
        phone.log(&format!(
            "family: interval: {:?}",
            plenty_sync::family::said(answer.as_ref(), "failed")
        ));
        let answer = plenty_shell::family::ask(
            phone,
            other,
            "join",
            None,
            Some(&plenty_sync::family::join_extras(
                "nonsense", "Pixel", 15, None,
            )),
        );
        phone.log(&format!(
            "family: join with a bad link: {:?}",
            plenty_sync::family::said(answer.as_ref(), "failed")
        ));
    } else {
        phone.log("family: no answer from the other app");
    }
    phone.log(&format!(
        "family: trusted Plenty apps here: {}",
        plenty_shell::family::others(phone).len()
    ));
    // the phone's time zone (the calendar bridge's all-day days): the zone's name isn't logged, only its offset's shape
    let z = plenty_shell::zone::PhoneZone::new(phone);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let off = plenty_sync::calendar_bridge::Zone::offset(&z, now);
    phone.log(&format!(
        "zone: offset is whole quarter hours {}, named {}",
        off % 900_000 == 0,
        !plenty_sync::calendar_bridge::Zone::id(&z).is_empty()
    ));
    // Send feedback: is there an email app for its link, and a browser for a web page (nothing is opened)
    let link = plenty_ui::feedback::mailto(
        plenty_ui::feedback::SUPPORT_EMAIL,
        &plenty_ui::feedback::subject("Plenty sample", Some("0.1")),
        "",
    );
    phone.log(&format!(
        "links: an email app {}, a browser {}",
        plenty_shell::files::can_open(phone, &link),
        plenty_shell::files::can_open(phone, "https://plentysoftware.org")
    ));
    // links handed in by other apps: the app's own are refused
    let ask = |u: &str| plenty_shell::inbound::allowed(phone, Some(u));
    phone.log(&format!(
        "inbound: own provider {}, own files {}, other provider {}, shared file {}",
        ask("content://org.plentysoftware.sample.plentyfiles/plenty/x.zip"),
        ask("file:///data/user/0/org.plentysoftware.sample/files/../files/a"),
        ask("content://com.android.externalstorage.documents/document/primary%3ADownload"),
        ask("file:///sdcard/Download/a.zip"),
    ));
}

/// The sample's door: not joined, and says what it was asked (ids and counts only).
pub struct SampleDoor<'a>(&'a Phone);

impl<'a> SampleDoor<'a> {
    /// The door.
    pub fn new(phone: &'a Phone) -> Self {
        SampleDoor(phone)
    }
}

impl plenty_sync::family::Door for SampleDoor<'_> {
    fn status(&self) -> plenty_sync::family::Status {
        self.0.log("door: asked for status");
        plenty_sync::family::Status {
            device: Some("Pixel 9a".into()),
            ..Default::default()
        }
    }
    fn can_sync_now(&self) -> bool {
        true
    }
    fn sync(&self, resync: bool) -> plenty_sync::family::Started {
        self.0.log(&format!("door: sync (resync {resync})"));
        plenty_sync::family::Started::Queued
    }
    fn code(&self, _app: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn join(
        &self,
        _link: &plenty_sync::link::JoinLink,
        _device: &str,
        _interval: Option<i32>,
    ) -> Result<(), String> {
        Err("the sample doesn't join through its door".into())
    }
    fn leave(&self) {}
    fn interval(&self, minutes: i32) {
        self.0.log(&format!("door: interval {minutes}"));
    }
}

/// Whether the app has `perm`.
pub fn has(perm: &str) -> bool {
    PHONE.get().is_some_and(|p| permission::has(p, perm))
}

/// Asks for a permission, then watches for the answer for 30 seconds and redraws the page when it comes. When
/// notifications are allowed, a job in five seconds says so in a notification (close the app to see it run alone).
pub fn ask(w: &SampleWindow, st: &Rc<RefCell<State>>, id: &str) {
    let Some(phone) = PHONE.get() else { return };
    let perm = if id == "camera" {
        permission::CAMERA
    } else {
        permission::NOTIFICATIONS
    };
    if let Err(e) = permission::ask(phone, &[perm]) {
        w.set_message(e.into());
        return;
    }
    let before = permission::has(phone, perm);
    let timer = Rc::new(slint::Timer::default());
    let (weak, st, t2, ticks) = (
        w.as_weak(),
        st.clone(),
        timer.clone(),
        Rc::new(std::cell::Cell::new(0)),
    );
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(500),
        move || {
            ticks.set(ticks.get() + 1);
            let now = permission::has(phone, perm);
            if now != before || ticks.get() > 60 {
                t2.stop();
                if let Some(w) = weak.upgrade() {
                    crate::show_settings(&w, &st.borrow());
                    if now && perm == permission::NOTIFICATIONS {
                        let _ = schedule(phone, "sample-check", When::Once(5), false);
                    }
                }
            }
        },
    );
}

/// The background job: writes down that it ran, and says so in a notification when they're allowed.
pub fn job(job: &str, phone: &Phone) -> bool {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let Some(dir) = phone.files() else {
        return false;
    };
    if notify::allowed(phone) {
        let _ = notify::channel(phone, "sample", "Sample", false);
        // the crash note: what went wrong is kept on the phone, and offered once next time
        if let Some(dir) = phone.files() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let offset = plenty_sync::calendar_bridge::Zone::offset(
                &plenty_shell::zone::PhoneZone::new(phone),
                now,
            );
            if let Some(text) = plenty_shell::crash::take(&dir) {
                *CRASH.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
            }
            plenty_shell::crash::install(plenty_shell::crash::about(phone), dir, offset);
        }
        let _ = notify::show(
            phone,
            &Note {
                id: 1,
                channel: "sample".into(),
                title: "Plenty sample".into(),
                text: format!("The background job \"{job}\" ran by itself."),
                actions: vec![("done".into(), "Got it".into())],
            },
        );
    }
    std::fs::write(dir.join("background-ran"), format!("{job} {secs}\n")).is_ok()
}

/// Says `line` in the message bar (from any thread).
fn say(weak: slint::Weak<SampleWindow>, line: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(w) = weak.upgrade() {
            w.set_message(line.into());
        }
    });
}

/// Choose what to export's made-up kinds (Plenty Core 0.34.6): a few notes, two dozen calls by month, the settings
/// and the Plenty Connect details.
fn choose_source() -> plenty_ui::choose::Lists {
    use plenty_ui::choose::{Item, Kind, Lists};
    let notes = ["Shopping", "Holiday plans", "Recipes to try", "Garden", "Books"]
        .iter()
        .enumerate()
        .map(|(i, t)| Item::new(&format!("n{i}"), t))
        .collect();
    let calls = (0..24)
        .map(|i| {
            Item::new(&format!("c{i}"), &format!("Call {}", i + 1))
                .line(if i % 3 == 0 { "Missed" } else { "Answered" })
                .group(if i < 10 { "December" } else { "November" })
        })
        .collect();
    Lists::new()
        .kind(Kind::new("notes", "Notes", "note"), notes)
        .kind(Kind::new("calls", "Calls", "call"), calls)
        // an empty kind: "None to choose", never ticked or opened (Talk's "Texts. All 0", 25 Dec)
        .kind(Kind::new("texts", "Texts", "message"), vec![])
        .kind(Kind::settings(), vec![])
        .kind(Kind::connect(), vec![])
}

/// The files rows: choose a folder (and check it: write, list, read back, remove a test file), choose what to export
/// and then a file for it, and open it again.
pub fn files(w: &SampleWindow, id: &str) {
    use plenty_shell::files::{self, Pick, TreeFolder};
    use plenty_sync::phone::folder::Folder;
    let Some(phone) = PHONE.get() else { return };
    let weak = w.as_weak();
    // Choose what to export (Plenty Core 0.34.6): the kinds and their single items first, then where the file goes
    if id == "choose_export" {
        let to = plenty_ui::choose::For::Export;
        crate::open_choose(w, to, choose_source(), move |choice| {
            let Some(choice) = choice else { return };
            let what = if choice.is_everything() {
                "everything"
            } else {
                "what you ticked"
            };
            let told = weak.clone();
            let out = files::pick(
                phone,
                &Pick::Create("application/zip".into(), "Plenty sample.zip".into()),
                move |got| {
                    let Some(at) = got else { return };
                    let line = match crate::moving::file() {
                        Some(bytes) => files::write(phone, &at, &bytes)
                            .map(|()| format!("Saved {what} ({} bytes)", bytes.len()))
                            .unwrap_or_else(|e| e),
                        None => "Nothing to save".into(),
                    };
                    say(told, line);
                },
            );
            if let Err(e) = out {
                say(weak, e);
            }
        });
        return;
    }
    let out = match id {
        "sample_share" => {
            let made = files::shared_file(phone, "Plenty sample.zip")
                .zip(crate::moving::file())
                .and_then(|(path, bytes)| std::fs::write(&path, bytes).ok().map(|()| path));
            match made {
                Some(path) => files::share_file(phone, &path, "application/zip", "Share"),
                None => Err("The file couldn't be made".into()),
            }
        }
        "choose_folder" => files::pick(phone, &Pick::Folder, move |got| {
            let Some(tree) = got else {
                return say(weak, "Nothing picked".into());
            };
            let f = TreeFolder::new(phone, &tree);
            let check = || -> std::io::Result<String> {
                let name = "plenty-sample-check.txt";
                f.write(None, name)?.write_all(b"hello from Rust")?;
                let listed = f.list(None)?.iter().any(|l| l.name == name);
                let mut back = String::new();
                f.read(None, name)?.read_to_string(&mut back)?;
                f.remove(None, name)?;
                let gone = !f.list(None)?.iter().any(|l| l.name == name);
                Ok(format!(
                    "The folder works: listed {listed}, read back {}, removed {gone}",
                    back == "hello from Rust"
                ))
            };
            let line = check().unwrap_or_else(|e| e.to_string());
            phone.log(&format!("folder check done: {line}"));
            say(weak, line);
        }),
        _ => files::pick(phone, &Pick::Open("application/zip".into()), move |got| {
            let Some(at) = got else { return };
            say(
                weak,
                files::read(phone, &at)
                    .map(crate::moving::opened)
                    .unwrap_or_else(|e| e),
            );
        }),
    };
    if let Err(e) = out {
        w.set_message(e.into());
    }
}

/// The camera for another phone's pairing code: says how long the code it read was (never the code itself).
pub fn scan_code(w: &SampleWindow) {
    let Some(phone) = PHONE.get() else { return };
    let weak = w.as_weak();
    let prompt = plenty_ui::words::word("plenty_sync_scan_prompt").to_string();
    let out = plenty_shell::files::pick(
        phone,
        &plenty_shell::files::Pick::Code(prompt),
        move |got| {
            say(
                weak,
                match got {
                    Some(code) => format!("Read a code ({} characters)", code.chars().count()),
                    None => "Nothing scanned".into(),
                },
            );
        },
    );
    if let Err(e) = out {
        w.set_message(e.into());
    }
}

/// A button on the sample's notification: takes it away (ids only in the log).
pub fn notice(action: &str, note: i32, phone: &Phone) {
    phone.log(&format!("notice: button {action} on notification {note}"));
    let _ = notify::cancel(phone, note);
}

/// The sample's family door.
pub fn door(phone: &Phone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    Some(Box::new(SampleDoor::new(phone)))
}

/// Send once from the sample: a note goes in the code itself; a long recipe goes over the Wi-Fi, and the sample then
/// fetches it itself over its Wi-Fi address (standing in for the other phone), logging how much came.
pub fn send_once(w: &SampleWindow, big: bool) {
    let Some(phone) = PHONE.get() else { return };
    let text = if big {
        "Pumpkin soup. ".repeat(400)
    } else {
        "Bins out on Tuesday".to_string()
    };
    let title = if big { "Pumpkin soup" } else { "Bins" };
    let s = plenty_ui::send_once::plan(title, &text, || {
        let host = plenty_shell::net::local_address(phone)?.to_string();
        let (offer, sender) = plenty_backup::lan::send(
            &host,
            "org.plentysoftware.sample",
            title,
            text.clone().into_bytes(),
        )
        .ok()?;
        let fetch = offer.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let mut got = Vec::new();
            let ok = plenty_backup::lan::receive(&fetch, &mut got).is_ok();
            if let Some(p) = PHONE.get() {
                p.log(&format!(
                    "send once over Wi-Fi: fetched {ok}, {} bytes, sender done {:?}",
                    got.len(),
                    sender.join().ok()
                ));
            }
        });
        Some(offer.link())
    });
    phone.log(&format!(
        "send once: in the code {}, over Wi-Fi {}",
        s.qr.is_some(),
        s.wifi
    ));
    if let Some((wd, ht, px)) = s.qr.as_deref().and_then(|q| plenty_ui::qr::rgba(q, 6)) {
        w.set_qr(slint::Image::from_rgba8(slint::SharedPixelBuffer::<
            slint::Rgba8Pixel,
        >::clone_from_slice(
            &px, wd, ht
        )));
    }
    *SENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some((title.to_string(), text));
    w.set_send_has_code(s.qr.is_some());
    w.set_send_another(s.another_way.into());
    w.set_send_done(s.done.into());
    w.set_qr_title(s.title.into());
    w.set_qr_label(s.qr_label.into());
    w.set_qr_hint(s.line.into());
    w.set_dialog(9);
}

static SENDING: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// "Bluetooth or another app": Android's share sheet with what's being sent.
pub fn send_another_way() {
    let Some(phone) = PHONE.get() else { return };
    if let Some((title, text)) = SENDING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = plenty_shell::files::share_text(phone, &title, &text);
    }
}

thread_local! {
    static SHEET: RefCell<Option<plenty_ui::share::Sheet>> = const { RefCell::new(None) };
}

fn show_sheet(w: &SampleWindow) {
    use plenty_ui::words::word;
    SHEET.with(|s| {
        let Some(sh) = s.borrow().clone() else { return };
        let places: Vec<SharePlace> = sh
            .place_rows()
            .into_iter()
            .map(|r| SharePlace {
                title: r.title.into(),
                info: r.info.into(),
                on: r.on,
                warn: r.warn,
            })
            .collect();
        let people: Vec<SharePerson> = sh
            .people_rows()
            .into_iter()
            .map(|r| SharePerson {
                name: r.name.into(),
                sub: r.sub.into(),
                right: r.right,
                allow_off: r.allow_off,
            })
            .collect();
        w.set_sh_places(slint::ModelRc::new(slint::VecModel::from(places)));
        w.set_sh_people(slint::ModelRc::new(slint::VecModel::from(people)));
        w.set_sh_note(sh.family_note().unwrap_or_default().into());
        w.set_sh_info(word("plenty_share_rights_info").into());
        w.set_sh_off(word("plenty_share_off").into());
        w.set_sh_view(word("plenty_share_view").into());
        w.set_sh_edit(word("plenty_share_edit").into());
        w.set_sh_done(word("plenty_share_done").into());
    });
}

/// The share sheet, with two stand-in people on the server.
pub fn share_sheet(w: &SampleWindow) {
    let people = vec![
        ("per_emily0001".to_string(), "Emily".to_string()),
        ("per_dad000001".to_string(), "Dad".to_string()),
    ];
    SHEET.with(|s| {
        *s.borrow_mut() = Some(plenty_ui::share::Sheet::new(
            Some("private"),
            plenty_ui::share::Place::Account,
            &people,
            true,
            true,
            true,
        ))
    });
    let weak = w.as_weak();
    w.on_sh_place(move |i| {
        SHEET.with(|s| {
            if let Some(sh) = s.borrow_mut().as_mut() {
                if let Some(row) = sh
                    .place_rows()
                    .get(usize::try_from(i).unwrap_or(usize::MAX))
                {
                    sh.set_place(row.place);
                }
            }
        });
        if let Some(w) = weak.upgrade() {
            show_sheet(&w);
        }
    });
    let weak = w.as_weak();
    w.on_sh_right(move |i, r| {
        SHEET.with(|s| {
            if let Some(sh) = s.borrow_mut().as_mut() {
                sh.set_right(usize::try_from(i).unwrap_or(usize::MAX), r);
            }
        });
        if let Some(w) = weak.upgrade() {
            show_sheet(&w);
        }
    });
    let weak = w.as_weak();
    w.on_sh_finish(move || {
        let said = SHEET.with(|s| {
            s.borrow().as_ref().map(|sh| {
                let (share, place) = sh.result();
                let names = |id: &str| match id {
                    "per_emily0001" => Some("Emily".to_string()),
                    "per_dad000001" => Some("Dad".to_string()),
                    _ => None,
                };
                format!(
                    "{:?}: {}",
                    place,
                    plenty_ui::share::label(Some(&share), names)
                )
            })
        });
        if let (Some(w), Some(said)) = (weak.upgrade(), said) {
            w.set_message(said.into());
        }
    });
    show_sheet(w);
    w.set_dialog(10);
}

/// What went wrong last time, if the sample crashed.
pub static CRASH: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Shows the crash note once, if there is one.
pub fn crash_note(w: &SampleWindow) {
    if CRASH.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        return;
    }
    let (title, body, copy, _) = plenty_ui::first_open::crash_note("Plenty sample");
    w.set_crash_title(title.into());
    w.set_crash_body(body.into());
    w.set_crash_copy(copy.into());
    w.set_dialog(11);
}

/// Copy details.
pub fn crash_copy() {
    let Some(phone) = PHONE.get() else { return };
    if let Some(text) = CRASH.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let (title, ..) = plenty_ui::first_open::crash_note("Plenty sample");
        let _ = plenty_shell::crash::copy_details(phone, &title, &text);
        phone.log(&format!(
            "crash note: copied {} characters",
            text.chars().count()
        ));
    }
}

/// Android's date picker, then its time picker; what was picked goes in the message.
pub fn pick_date(w: &SampleWindow) {
    let Some(phone) = PHONE.get() else { return };
    let weak = w.as_weak();
    let out = plenty_shell::pickers::date(phone, (2026, 12, 25), move |got| match got {
        Some((y, m, d)) => {
            let weak2 = weak.clone();
            let _ = plenty_shell::pickers::time(phone, (9, 30), true, move |t| {
                let at = t
                    .map(|(h, mi)| format!(" at {h:02}:{mi:02}"))
                    .unwrap_or_default();
                say(weak2, format!("Picked {y}-{m:02}-{d:02}{at}"));
            });
        }
        None => say(weak, "No date picked".into()),
    });
    if let Err(e) = out {
        w.set_message(e.into());
    }
}

thread_local! {
    static PICKER_RECENT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn picker_groups() -> Vec<plenty_ui::picker::Group> {
    use plenty_ui::picker::{Group, Mode};
    let g = |label: &str, modes: Vec<Mode>| Group {
        label: label.into(),
        modes,
    };
    vec![
        g(
            "Calculator",
            vec![
                Mode::new("basic", "Basic", &[]),
                Mode::new("scientific", "Scientific", &["sin", "log"]),
            ],
        ),
        g(
            "Convert",
            vec![Mode::new("converter", "Converter", &["units", "currency"])],
        ),
        g(
            "Money",
            vec![
                Mode::new("gst", "GST", &["tax"]),
                Mode::new("percent", "Percent and discount", &["sale"]),
                Mode::new("split", "Tip and split", &["bill"]),
                Mode::new("pay", "Pay", &["wage", "salary"]),
            ],
        ),
        g(
            "Time",
            vec![
                Mode::new("dates", "Date maths", &[]),
                Mode::new("time", "Time maths", &["shift"]),
            ],
        ),
    ]
}

fn show_picker(w: &SampleWindow, query: &str) {
    use plenty_ui::picker::{view, Line};
    let icon = slint::Image::load_from_svg_data(include_bytes!(
        "../../../crates/plenty-ui/ui/icons/check.svg"
    ))
    .unwrap_or_default();
    let v = PICKER_RECENT.with(|r| view(&picker_groups(), &r.borrow(), "basic", query));
    let tile = |(id, name, on): &(String, String, bool)| PickerTile {
        id: id.clone().into(),
        name: name.clone().into(),
        icon: icon.clone(),
        on: *on,
        detail: "".into(),
    };
    let empty = PickerTile {
        id: "".into(),
        name: "".into(),
        icon: icon.clone(),
        on: false,
        detail: "".into(),
    };
    let lines: Vec<PickerLine> = v
        .lines
        .iter()
        .map(|l| match l {
            Line::Label(s) => PickerLine {
                label: s.clone().into(),
                left: empty.clone(),
                right: empty.clone(),
                two: false,
            },
            Line::Row(ms) => PickerLine {
                label: "".into(),
                left: ms.first().map(tile).unwrap_or(empty.clone()),
                right: ms.get(1).map(tile).unwrap_or(empty.clone()),
                two: ms.len() > 1,
            },
        })
        .collect();
    let recent: Vec<PickerChip> = v
        .recent
        .into_iter()
        .map(|(id, name)| PickerChip {
            id: id.into(),
            name: name.into(),
        })
        .collect();
    w.set_mp_lines(slint::ModelRc::new(slint::VecModel::from(lines)));
    w.set_mp_recent(slint::ModelRc::new(slint::VecModel::from(recent)));
    w.set_mp_nothing(v.nothing);
}

/// The mode picker, with Calculator's groups: picking one says which, and it's recent next time. Back and a pick go
/// back to the screen it was opened `from` (Settings, 1, or Pay's switcher, 7).
pub fn open_picker(w: &SampleWindow, from: i32) {
    show_picker(w, "");
    let weak = w.as_weak();
    w.on_mp_searched(move |q| {
        if let Some(w) = weak.upgrade() {
            show_picker(&w, &q);
        }
    });
    let weak = w.as_weak();
    w.on_mp_picked(move |id| {
        PICKER_RECENT.with(|r| plenty_ui::picker::used(&mut r.borrow_mut(), &id, 8));
        if let Some(w) = weak.upgrade() {
            w.set_screen(w.get_mp_from());
            w.set_message(format!("Picked {id}").into());
        }
    });
    w.set_mp_from(from);
    w.set_screen(6);
}

fn money(v: f64) -> String {
    let cents = (v * 100.0).round() as i64;
    let (whole, part) = (cents / 100, (cents % 100).abs());
    let digits = whole.abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{}${grouped}.{part:02}", if cents < 0 { "-" } else { "" })
}

/// The tool pieces, as Pay (the handover's example: $32.50 an hour, 38 hours, 5 days), with a stepper.
pub fn show_pay(w: &SampleWindow) {
    use plenty_ui::tools::{number, Answer};
    let n = |s: slint::SharedString| number(&s, '.', ',').and_then(|v| v.parse::<f64>().ok());
    let (pay, hours, days) = (
        n(w.get_pay_pay()),
        n(w.get_pay_hours()),
        n(w.get_pay_days()),
    );
    let rows: Vec<Answer> = match (pay, hours, days) {
        (Some(p), Some(h), Some(d)) if h > 0.0 && d > 0.0 => {
            let week = p * h;
            let people = f64::from(w.get_pay_people().max(1));
            vec![
                ("Hourly", p, false),
                ("Daily", week / d, false),
                ("Weekly", week, true),
                ("Fortnightly", week * 2.0, false),
                ("Monthly", week * 52.0 / 12.0, false),
                ("Yearly", week * 52.0, false),
                ("Each person, weekly", week / people, false),
            ]
            .into_iter()
            .map(|(l, v, m)| Answer {
                label: l.into(),
                value: Some(money(v)),
                main: m,
            })
            .collect()
        }
        _ => [
            "Hourly",
            "Daily",
            "Weekly",
            "Fortnightly",
            "Monthly",
            "Yearly",
            "Each person, weekly",
        ]
        .into_iter()
        .map(|l| Answer {
            label: l.into(),
            value: None,
            main: l == "Weekly",
        })
        .collect(),
    };
    let data: Vec<AnswerRowData> = rows
        .iter()
        .map(|a| AnswerRowData {
            label: a.label.clone().into(),
            value: a.shown().into(),
            main: a.main,
        })
        .collect();
    w.set_pay_rows(slint::ModelRc::new(slint::VecModel::from(data)));
}

/// Opens the Pay screen and wires its pieces.
pub fn open_pay(w: &SampleWindow) {
    let weak = w.as_weak();
    w.on_pay_edited(move || {
        if let Some(w) = weak.upgrade() {
            show_pay(&w);
        }
    });
    let weak = w.as_weak();
    w.on_pay_stepped(move |by| {
        if let Some(w) = weak.upgrade() {
            w.set_pay_people(plenty_ui::tools::step(
                i64::from(w.get_pay_people()),
                i64::from(by),
                1,
                50,
            ) as i32);
            show_pay(&w);
        }
    });
    let weak = w.as_weak();
    w.on_pay_copied(move |i| {
        let Some(w) = weak.upgrade() else { return };
        // the sample says what it would copy (the phone's clipboard is left alone while testing)
        let row = slint::Model::row_data(&w.get_pay_rows(), usize::try_from(i).unwrap_or(0));
        if let Some(r) = row {
            w.set_message(format!("Would copy {}", r.value).into());
        }
    });
    show_pay(w);
    w.set_screen(7);
}

/// The sample's home-screen widget: a tiny adding machine (1, 2, 3, +, =, C), its sum this phone's own.
#[cfg(target_os = "android")]
pub fn widget_view(
    id: i32,
    tap: Option<&str>,
    phone: &plenty_shell::phone::Phone,
) -> Option<plenty_shell::widget::WidgetView> {
    // the second kind, a list widget (To Do's pieces)
    if plenty_shell::widget::provider_of(phone, id)
        .is_some_and(|p| p.ends_with(".SampleListWidget"))
    {
        return crate::todo_shell::list_widget(tap, phone);
    }
    let file = phone.files()?.join("widget_sum.txt");
    let mut sum = std::fs::read_to_string(&file).unwrap_or_default();
    match tap {
        Some("C") => sum.clear(),
        Some("=") => {
            let total: i64 = sum
                .split('+')
                .filter_map(|n| n.trim().parse::<i64>().ok())
                .sum();
            sum = total.to_string();
        }
        Some(k @ ("1" | "2" | "3" | "+")) if sum.len() < 24 => sum.push_str(k),
        _ => {}
    }
    let _ = std::fs::write(&file, &sum);
    // see-through, so the wallpaper shows (Weather's widget background; branch weather-core)
    let back = plenty_shell::widget::Backdrop::SeeThrough;
    let mut v = plenty_shell::widget::WidgetView::new("sample_widget")
        .backdrop("root", back)
        .text_colour("display", back.text())
        .text("display", if sum.is_empty() { "0" } else { &sum })
        .open("display", "widget");
    for k in ["1", "2", "3", "+", "=", "C"] {
        let view = match k {
            "+" => "key_plus".to_string(),
            "=" => "key_equals".to_string(),
            "C" => "key_clear".to_string(),
            d => format!("key_{d}"),
        };
        v = v.tap(&view, k);
    }
    Some(v)
}

/// Opens a web page in the browser (first open's full privacy policy).
pub fn open_link(url: &str) {
    #[cfg(target_os = "android")]
    if let Some(p) = PHONE.get() {
        let _ = plenty_shell::files::open_link(p, url);
    }
    #[cfg(not(target_os = "android"))]
    let _ = url;
}

/// The screens check's self-test (the `selftest` feature only, never in a release): opens Android's accessibility
/// settings, then closes the sample half a second later, so Back from there can't find the page the walk was on.
#[cfg(feature = "selftest")]
pub fn stay_away() {
    #[cfg(target_os = "android")]
    if let Some(p) = PHONE.get() {
        let _ = plenty_shell::files::open_system(p, "accessibility");
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(500));
        std::process::exit(0);
    });
}

/// The shell's `Phone::with` 20,000 times on the screen's thread, which stays attached (Plenty Core 0.34.0, from
/// Camera's phone check): each read of the cache folder makes Java local references, and each call now frees them
/// in its own local frame, so none pile up. Says how many reads answered and how long they took.
pub fn many_reads(w: &SampleWindow) {
    let Some(phone) = phone() else {
        return;
    };
    let started = std::time::Instant::now();
    let answered = (0..20_000).filter(|_| phone.cache().is_some()).count();
    w.set_message(
        format!(
            "{answered} of 20000 folder reads answered in {:.1} s",
            started.elapsed().as_secs_f32()
        )
        .into(),
    );
}
