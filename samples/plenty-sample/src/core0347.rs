//! Plenty Core 0.34.7's pieces in the sample: thousands deleted off the screen's thread, the share menu, and the
//! screenshot notice (Settings › Sample checks). Plenty Core 0.34.8: the share menu's roomy rows, the QR code with
//! the sharing app's logo, and the notice's Allow screenshot once.

use std::time::Duration;

use plenty_ui::lock::{Asking, Lock, Outcome, Purpose};
use plenty_ui::share_menu::{self, Way};
use slint::ComponentHandle;

use crate::SampleWindow;

/// How long each made-up chunk takes, so the progress line shows.
const PAUSE: Duration = Duration::from_millis(120);

/// Deletes 3,000 made-up rows as Talk deletes selected contacts: chunks of 400 on a thread of its own, the message
/// saying how far it is, then how many went. The screens walk checks the app stays and says "3,000 deleted".
pub fn bulk_delete(w: &SampleWindow) {
    let ids: Vec<String> = (0..3000).map(|i| format!("made-up-{i}")).collect();
    let work = move |tell: &mut dyn FnMut(usize, usize)| {
        let remove = |chunk: &[String]| {
            std::thread::sleep(PAUSE);
            Some(chunk.len())
        };
        let gone = plenty_shell::bulk::in_chunks(&ids, remove, tell);
        (gone.done, gone.failed.len())
    };
    // each line in the phone's log too ("bulk: 3,000 deleted"): the screens walk reads it there, as the message is
    // gone before a slow emulator's next look
    let progress = |w: &SampleWindow, n: usize, of: usize| {
        let said = plenty_ui::bulk::deleting(n, of);
        phone_log(&format!("bulk: {}", said.to_lowercase()));
        w.set_message(said.into());
    };
    let finished = |w: &SampleWindow, done: usize, failed: usize| {
        let said = plenty_ui::bulk::deleted(done, failed);
        phone_log(&format!("bulk: {said}"));
        w.set_message(said.into());
    };
    crate::run_bulk(w, work, progress, finished);
}

/// Opens Settings › Sample checks › Core 0.34.8 pieces: the redesign's pieces with made-up data (the dial pad on a
/// page of its own under it).
pub fn open_look(w: &SampleWindow) {
    w.set_c4_said("Tap something to try it.".into());
    w.set_lk_sheet(false);
    w.set_lk_number("".into());
    w.set_screen(48);
}

/// A made-up contact's card.
const CARD: (&str, &str, &str) = ("Cafe Plenty", "+61 2 5550 0100", "hello@example.org");

/// The share menu for a made-up contact: the QR code of its vCard, Android's share sheet with its `.vcf`, or (when
/// joined) the family, which an app answers with its share sheet.
pub fn share_card(w: &SampleWindow) {
    let weak = w.as_weak();
    let title = format!("Share {}", CARD.0);
    crate::open_share(w, &title, true, move |way| {
        let Some(w) = weak.upgrade() else { return };
        let card = share_menu::vcard(CARD.0, &[CARD.1], &[CARD.2]);
        match way {
            Way::Family => {
                w.set_message("Family: an app opens its share sheet here".into());
            }
            Way::Qr => {
                // the sharing app's own logo in the code's middle (Plenty Core 0.34.8): the sample's is the family's
                let logo = plenty_ui::icons::svg("plenty-software").unwrap_or_default();
                crate::set_qr_logo(&w, logo, "Plenty Sample");
                if !crate::open_qr(&w, CARD.0, &card, "Scan it with another phone's camera") {
                    w.set_message("Too long for a QR code".into());
                }
            }
            Way::Elsewhere => w.set_message(share_elsewhere(&card).into()),
        }
    });
}

/// Android's share sheet with the card as a `.vcf`: what happened, in words.
fn share_elsewhere(card: &str) -> String {
    let Some(phone) = crate::system::phone() else {
        return "No phone to share from".into();
    };
    let name = share_menu::file_name(CARD.0, "vcf");
    let made = plenty_shell::files::shared_file(phone, &name)
        .and_then(|path| std::fs::write(&path, card).ok().map(|()| path));
    match made {
        Some(path) => plenty_shell::files::share_file(phone, &path, "text/x-vcard", "Share")
            .map(|()| "Shared".to_string())
            .unwrap_or_else(|e| e),
        None => "The card couldn't be made".into(),
    }
}

/// The screenshot notice, opened by hand (the walk can't take a screenshot): what was chosen, in words.
pub fn screenshot_notice(w: &SampleWindow) {
    let weak = w.as_weak();
    crate::open_screenshot_notice(w, move |a| {
        let Some(w) = weak.upgrade() else { return };
        if a.once {
            allow_once(&w);
            return;
        }
        let what = if a.turn_on {
            "Turn screenshots on"
        } else {
            "Keep screenshots blocked"
        };
        let tick = if a.never_again {
            ", not shown again"
        } else {
            ""
        };
        w.set_message(format!("Chose {what}{tick}").into());
    });
}

/// The made-up lock, kept for the whole process (Plenty Core 0.34.9's Screens: Back on App lock closes Android's
/// screen, and the screen made again runs on a new thread, so a thread's own copy came back unlocked).
static SAMPLE_APP_LOCK: std::sync::Mutex<Option<Lock>> = std::sync::Mutex::new(None);

thread_local! {
    static RELOCK_ENDS: std::cell::RefCell<Option<slint::Timer>> = const { std::cell::RefCell::new(None) };
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// The sample's made-up App lock (Plenty Core 0.34.9): PIN 2580, set as Settings › App lock sets one (typed twice),
/// off until Lock again after 2 seconds arms it. Kept while the sample runs; never on the phone's storage.
fn sample_lock() -> Lock {
    let mut kept = SAMPLE_APP_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.get_or_insert_with(|| {
        let mut lock = Lock {
            after_ms: 2_000,
            ..Lock::default()
        };
        let mut asking = Asking::new(Purpose::TurnOn, &lock);
        let _ = asking.typed(&mut lock, "2580", 0);
        let _ = asking.typed(&mut lock, "2580", 0);
        lock.on = false;
        lock
    })
    .clone()
}

fn keep_sample_lock(lock: Lock) {
    let mut kept = SAMPLE_APP_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *kept = Some(lock);
}

/// Core's own App lock in the sample (`lock_glue!`, Plenty Core 0.34.9), drawn by the window over everything: what
/// the screens walk checks. The phone's log says "sample lock: unlocked" or "sample lock: wrong" (the walk reads it).
pub fn wire_sample_lock(w: &SampleWindow) {
    crate::wire_lock(
        w,
        sample_lock,
        |mut lock, outcome| {
            match outcome {
                Some(Outcome::Opened) => {
                    phone_log("sample lock: unlocked");
                    // Lock again after locks once a time it's armed, so the rest of a walk isn't locked out
                    lock.on = false;
                }
                Some(Outcome::Wrong(_)) => phone_log("sample lock: wrong"),
                _ => {}
            }
            keep_sample_lock(lock);
        },
        |done| done(false),
    );
    // an app with App lock on opens locked, as every app does at a cold start
    if sample_lock().on {
        open_sample_lock(w);
    }
}

/// The app lock row: Core's PIN pad over everything, as an app opening locked shows it.
pub fn open_sample_lock(w: &SampleWindow) {
    crate::open_lock(w, Purpose::Open, &sample_lock());
}

/// App lock's Lock again after, as every app has it (Plenty Core 0.34.9; Connect's phone check found an app that
/// locked only at a cold start): the made-up lock on, locking again after 2 seconds away. Leave the sample (Home) for
/// longer and come back: Core's PIN pad is up before the page under it shows, through the shell's PlentyAway on
/// Android's Start. Armed for a minute, so the rest of a walk that taps the row isn't locked out.
pub fn arm_relock(_w: &SampleWindow) {
    let mut lock = sample_lock();
    lock.on = true;
    keep_sample_lock(lock);
    let ends = slint::Timer::default();
    ends.start(slint::TimerMode::SingleShot, Duration::from_secs(60), || {
        let mut lock = sample_lock();
        lock.on = false;
        keep_sample_lock(lock);
    });
    RELOCK_ENDS.with(|t| *t.borrow_mut() = Some(ends));
    phone_log("sample lock: armed");
}

/// The words of the made-up reminder [`locked_notice`] posts.
pub const LOCKED_NOTICE: &str = "Sample reminder: water the fern";

/// A reminder-style notification carrying data (a place to open, as To Do's and Wallet's do), posted with Lock again
/// after armed (Plenty Core 0.34.9): leave the sample, tap it, and Core's PIN pad must be up before anything under it
/// shows, and Back must never land on the sample unlocked (the screens walk checks both).
pub fn locked_notice() {
    let Some(phone) = crate::system::phone() else {
        return;
    };
    let notice = plenty_shell::notify::Notice {
        id: 349,
        channel: "sample".into(),
        title: LOCKED_NOTICE.into(),
        text: "Made-up: the fern on the sample's shelf".into(),
        open: "plant:sample-fern".into(),
        ..plenty_shell::notify::Notice::default()
    };
    match plenty_shell::notify::show_notice(phone, &notice) {
        Ok(()) => phone_log("sample lock: reminder posted"),
        Err(e) => phone_log(&format!("sample lock: no reminder ({e})")),
    }
}

/// The screenshot notice opened twice, as a second screenshot while it's open does (Plenty Core 0.34.8): the first is
/// answered when the second opens over it, and must be Keep screenshots blocked. Its line in the phone's log
/// ("screenshot twice: kept blocked") is what the screens walk reads; the second is answered by hand.
pub fn screenshot_notice_twice(w: &SampleWindow) {
    crate::open_screenshot_notice(w, |a| {
        let line = if a.turn_on {
            "screenshot twice: turned screenshots on"
        } else if a.once {
            "screenshot twice: allowed once"
        } else {
            "screenshot twice: kept blocked"
        };
        phone_log(line);
    });
    screenshot_notice(w);
}

/// Hide from screenshots switched (Settings › Privacy and security): Android's FLAG_SECURE follows it, and while
/// it's on a screenshot tried on Android 14 and newer opens the notice.
pub fn hide_screens(w: &SampleWindow, on: bool) {
    let Some(phone) = crate::system::phone() else {
        return;
    };
    let _ = plenty_shell::files::secure_screen(phone, on);
    if !on {
        return;
    }
    let _ = plenty_shell::files::watch_screenshots(phone);
    let tried = move || plenty_shell::files::screenshot_tried(phone);
    crate::watch_for_screenshots(w, tried, |w| {
        phone_log("a screenshot was tried: the notice opens");
        let weak = w.as_weak();
        crate::open_screenshot_notice(w, move |a| {
            let Some(w) = weak.upgrade() else { return };
            if a.once {
                allow_once(&w);
                return;
            }
            if a.turn_on {
                hide_screens_off(&w);
            }
            let tick = if a.never_again {
                " (not shown again)"
            } else {
                ""
            };
            w.set_message(format!("Screenshot notice answered{tick}").into());
        });
    });
}

/// Allow screenshot once (Plenty Core 0.34.8): the one screenshot taken and saved, nothing else changed. Its line in
/// the phone's log ("screenshot once: saved") is what the screens walk reads.
fn allow_once(w: &SampleWindow) {
    w.set_message("Chose Allow screenshot once".into());
    let Some(phone) = crate::system::phone() else {
        return;
    };
    if let Err(e) = plenty_shell::files::screenshot_once(phone, "Plenty Sample") {
        phone_log(&format!("screenshot once: not taken ({e})"));
        return;
    }
    // how it went, a moment later (the picture waits for the notice to close)
    let weak = w.as_weak();
    let tries = std::rc::Rc::new(std::cell::Cell::new(0u8));
    let timer = std::rc::Rc::new(slint::Timer::default());
    let keep = timer.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            tries.set(tries.get().saturating_add(1));
            let said = plenty_shell::files::screenshot_once_saved(phone);
            if said.is_none() && tries.get() < 40 {
                return;
            }
            keep.stop();
            let line = match said {
                Some(true) => "screenshot once: saved",
                Some(false) => "screenshot once: not taken",
                None => "screenshot once: no answer",
            };
            phone_log(line);
            if let Some(w) = weak.upgrade() {
                w.set_message(line.replace("screenshot once: ", "Screenshot ").into());
            }
        },
    );
}

/// Turn screenshots on: FLAG_SECURE off.
fn hide_screens_off(w: &SampleWindow) {
    if let Some(phone) = crate::system::phone() {
        let _ = plenty_shell::files::secure_screen(phone, false);
    }
    w.set_message("Screenshots are on".into());
}

pub(crate) fn phone_log(line: &str) {
    if let Some(phone) = crate::system::phone() {
        phone.log(line);
    }
}
