//! Plenty Core 0.35.0's lock pieces in the sample (Settings › Sample checks): App lock's growing waits after wrong
//! tries (outside review SEC-04), worked out by Core's own `plenty_ui::lock` on a made-up lock, never the sample's.

use plenty_ui::lock::{Asking, Lock, Outcome, Purpose};

use slint::ComponentHandle;

use crate::core0347::phone_log;
use crate::SampleWindow;

/// The waits Core gives for wrong tries on a made-up six-digit lock: the first three wrong tries, then one wrong
/// try after each wait. Each answer goes in the phone's log ("lock waits: …"); the message line says them all.
pub fn waits(w: &SampleWindow) {
    let mut lock = Lock {
        on: true,
        // kept as an old plain hash, so the six tries are quick on the screen's thread
        hash: plenty_crypto::applock::entered("246810"),
        ..Lock::default()
    };
    let mut asking = Asking::new(Purpose::Open, &lock);
    let mut now = 1_000_000;
    let mut said = Vec::new();
    for _ in 0..5 {
        if let Outcome::Wait(_) = asking.typed(&mut lock, "111111", now) {
            let secs = lock.wait(now);
            said.push(plenty_ui::format::duration(u64::try_from(secs).unwrap_or(0)));
            now += secs * 1_000;
        }
    }
    // one more: the phone's own unlock, or on a phone without a screen lock (the test emulators) 30 minutes again
    said.push(if plenty_ui::lock::phone_unlock_ready() {
        "the phone's own unlock".to_string()
    } else {
        "30 min again (this phone has no screen lock)".to_string()
    });
    let line = format!("Wrong tries wait {}", said.join(", then "));
    phone_log(&format!("lock waits: {line}"));
    w.set_message(line.into());
}

/// Lock the data on this phone (Plenty Core 0.35.0, C4), proved on a made-up store of the sample's own: 200 made-up
/// notes kept plain, then locked with this phone's data key from the Keystore (`apply_data_lock`), then the store's
/// files read byte by byte for the notes' words. The message line says how many were sealed and whether any plain
/// words were left; the phone's log says it too ("data lock: …"). Since Plenty Core 0.35.5 it also says what the
/// Keystore says of the key (open, once made) and starts the made-up store again as a lost key would, checking the old
/// copy is kept whole beside it and removed only when asked. Off the screen's thread.
pub fn data_lock(w: &SampleWindow) {
    let Some(phone) = crate::system::phone() else {
        w.set_message("No phone here".into());
        return;
    };
    let Some(dir) = phone.files().map(|d| d.join("sample-data-lock")) else {
        w.set_message("No folder for the made-up store".into());
        return;
    };
    w.set_message(plenty_ui::words::word("plenty_core_data_lock_working").into());
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let said = locked_store(phone, &dir);
        phone_log(&format!("data lock: {said}"));
        let _ = weak.upgrade_in_event_loop(move |w| w.set_message(said.into()));
    });
}

fn locked_store(phone: &'static plenty_shell::phone::Phone, dir: &std::path::Path) -> String {
    let _ = std::fs::remove_dir_all(dir);
    let store = match plenty_store::Store::open(dir) {
        Ok(s) => s,
        Err(e) => return format!("The made-up store didn't open: {e}"),
    };
    for i in 0..200 {
        let note = serde_json::json!({ "title": format!("Riley's made-up quince note {i}") });
        if let Err(e) = store.put("notes", &format!("n{i}"), note, 0) {
            return format!("A made-up note wasn't kept: {e}");
        }
    }
    let sealed = match plenty_shell::secret::apply_data_lock(phone, &store, true) {
        Ok(n) => n,
        Err(e) => return format!("Not locked: {e}"),
    };
    let back = store
        .get("notes", "n7")
        .ok()
        .flatten()
        .is_some_and(|s| s.data.get("title").and_then(|t| t.as_str()) == Some("Riley's made-up quince note 7"));
    drop(store);
    let mut bytes = Vec::new();
    for name in ["store.db", "store.db-wal"] {
        if let Ok(b) = std::fs::read(dir.join(name)) {
            bytes.extend(b);
        }
    }
    let plain = bytes.windows(6).any(|w| w == b"quince");
    let state = plenty_shell::secret::data_key_state(phone);
    let kept = again_keeps_the_old_copy(dir);
    let _ = std::fs::remove_dir_all(dir);
    match (plain, back) {
        (false, true) => {
            format!("{sealed} made-up notes locked, no plain words left in the files; the key is {state:?}; {kept}")
        }
        (true, _) => "Plain words were left in the files".to_string(),
        (false, false) => "Locked, but a note didn't read back".to_string(),
    }
}

/// The made-up store started again as a lost key would (`Store::start_again`; the app's own key is never touched):
/// the store empty, its old copy kept whole beside it and listed, then removed as Settings › Your data would.
fn again_keeps_the_old_copy(dir: &std::path::Path) -> String {
    let inner = dir.join("again");
    let store = match plenty_store::Store::open(&inner) {
        Ok(s) => s,
        Err(e) => return format!("starting again didn't open: {e}"),
    };
    if store.put("notes", "n1", serde_json::json!({ "title": "Sam's made-up note" }), 0).is_err() {
        return "starting again: a note wasn't kept".to_string();
    }
    // a made-up key gone for good: the same decision the app's start makes, then the words it shows once
    use plenty_store::datakey::{step, KeyState, Step};
    let sealed = match plenty_crypto::keys::Key::from_slice(&[5; 32]) {
        Ok(made_up) => store.lock_data(made_up).is_ok(),
        Err(_) => false,
    };
    if !sealed || step(KeyState::Gone, store.holds_sealed()) != Step::StartAgain {
        return "a lost key didn't start again".to_string();
    }
    let aside = match store.start_again("20270102-101500") {
        Ok(a) => a,
        Err(e) => return format!("didn't start again: {e}"),
    };
    let (title, _, (button, _)) = plenty_ui::data_lock::started_again("Sample", false);
    if title.is_empty() || button != "Bring in a backup" {
        return "the lost key's words are missing".to_string();
    }
    let empty = store.list("notes").map(|l| l.is_empty()).unwrap_or(false);
    let whole = aside.join("store.db").exists();
    let listed = plenty_store::Store::kept_aside(&inner).len() == 1;
    let removed = plenty_store::Store::remove_kept_aside(&inner, &aside).is_ok() && !aside.exists();
    match (empty, whole, listed, removed) {
        (true, true, true, true) => "a lost key keeps the old copy whole".to_string(),
        _ => format!("starting again went wrong (empty {empty}, kept {whole}, listed {listed}, removed {removed})"),
    }
}
