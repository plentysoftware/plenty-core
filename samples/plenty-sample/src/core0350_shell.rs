//! Plenty Core 0.35.0's shell pieces in the sample (Settings › Sample checks): the emergency numbers the phone
//! knows, instant sync's push apps, and looking for TVs to cast to (not yet proven on a real Chromecast).

use std::time::Duration;

use slint::ComponentHandle;

use crate::SampleWindow;

/// How long the sample looks for TVs.
const LOOK: Duration = Duration::from_secs(4);

/// Answers one of the rows.
pub fn tap(w: &SampleWindow, id: &str) {
    match id {
        "sample_emergency" => emergency(w),
        "sample_push_apps" => push_apps(w),
        _ => tvs(w),
    }
}

/// The emergency numbers the phone knows (000, 112 and 106 always, then Android's for the SIM), and whether
/// blocking is paused after a call to one.
fn emergency(w: &SampleWindow) {
    let Some(phone) = crate::system::phone() else {
        w.set_message("The phone isn't reachable.".into());
        return;
    };
    let list = plenty_shell::telecom::emergency_numbers(phone);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let paused = plenty_shell::telecom::blocking_paused(phone, now);
    w.set_message(
        format!(
            "Emergency numbers: {}. Blocking {}.",
            list.join(", "),
            if paused {
                "paused after an emergency call"
            } else {
                "not paused"
            }
        )
        .into(),
    );
}

/// The push apps on the phone that instant sync can use.
fn push_apps(w: &SampleWindow) {
    let Some(phone) = crate::system::phone() else {
        w.set_message("The phone isn't reachable.".into());
        return;
    };
    let found = plenty_shell::push::distributors(phone);
    w.set_message(
        if found.is_empty() {
            "No push app on this phone: apps sync on their schedule.".to_string()
        } else {
            format!("Push apps for instant sync: {}.", found.join(", "))
        }
        .into(),
    );
}

/// Looks for TVs on the Wi-Fi for a few seconds, off the screen's thread, and says what it found.
fn tvs(w: &SampleWindow) {
    w.set_message("Looking for TVs on this Wi-Fi…".into());
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let said = match plenty_cast::Caster::new() {
            Ok(c) => {
                let found = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
                let f = found.clone();
                c.find(
                    move |tv| {
                        let mut all = f.lock().unwrap_or_else(|e| e.into_inner());
                        let name = format!("{} ({})", tv.name, plenty_cast::kind_words(tv.kind));
                        if !all.contains(&name) {
                            all.push(name);
                        }
                    },
                    |_| {},
                );
                std::thread::sleep(LOOK);
                drop(c);
                let all = found.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if all.is_empty() {
                    "No TVs found on this Wi-Fi. Casting isn't tested on a real TV yet.".to_string()
                } else {
                    format!(
                        "TVs found: {}. Casting isn't tested on a real TV yet.",
                        all.join(", ")
                    )
                }
            }
            Err(e) => e,
        };
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = weak.upgrade() {
                w.set_message(said.into());
            }
        });
    });
}
