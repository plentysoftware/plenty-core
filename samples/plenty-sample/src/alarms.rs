//! The sample's try-out of the shell's Clock pieces (docs/SHELL.md "Alarms and ringing" and the rest): opened with a
//! place (`plenty_open`), it sets an alarm, rings, reads aloud, reads the calendar or reports what Android allows, all
//! in the phone's log (tag `plenty`, ids and counts only). For example, an alarm in two minutes:
//!
//! ```text
//! adb shell am start -n org.plentysoftware.sample/android.app.NativeActivity --es plenty_open alarm:120
//! ```

use std::time::{SystemTime, UNIX_EPOCH};

use plenty_shell::alarm::{self, Event, Ring, Vibration};
use plenty_shell::notify::{self, Channel, Importance};
use plenty_shell::phone::Phone;
use plenty_shell::{calendar, device, ring, screen, sound, speech};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The channels, with the Kotlin Clock's ids.
pub fn channels(phone: &Phone) {
    let _ = notify::make_channel(
        phone,
        &Channel::ringing("ringing", "Alarms and timers ringing"),
    );
    let _ = notify::make_channel(
        phone,
        &Channel::new("readout", "Morning read-out", Importance::Low),
    );
    let _ = notify::make_channel(
        phone,
        &Channel::new("missed", "Missed alarms", Importance::Default),
    );
}

/// A test ring, `secs` from now: heartbeat vibration, a 20-second fade from quiet, stops after 3 minutes.
fn test_ring(id: &str, secs: i64) -> Ring {
    Ring {
        title: "Sample alarm".into(),
        text: "A test of the shell's ringing".into(),
        snooze: "Snooze 10 min".into(),
        stop: "Stop".into(),
        fade_secs: 20,
        fade_from: 0.1,
        // the Kotlin Clock's heartbeat
        vibration: Vibration::new(&[0, 110, 120, 160, 900], &[]).unwrap_or_default(),
        stop_after_min: 3,
        flip: true,
        shake: true,
        background: 0x0B_4F_6C,
        accent: 0xF2_99_4A,
        open: "alarms".into(),
        ..Ring::new(id, now() + secs * 1000)
    }
}

/// Does what the place asks; true when it was one of these.
pub fn try_out(phone: &Phone, place: &str) -> bool {
    channels(phone);
    let (what, arg) = place.split_once(':').unwrap_or((place, ""));
    match what {
        "alarm" => {
            let secs = arg.parse::<i64>().unwrap_or(120);
            let r = alarm::set(phone, &test_ring("test", secs));
            phone.log(&format!(
                "alarm: set test in {secs} s: {:?}, next shown in {:?} s",
                r.is_ok(),
                alarm::next_shown(phone).map(|t| (t - now()) / 1000)
            ));
        }
        "plan" => {
            // two rings at once, replacing the plan
            let r = alarm::plan(phone, &[test_ring("a", 600), test_ring("b", 900)]);
            phone.log(&format!(
                "alarm: plan of 2: {:?}, planned {}",
                r.is_ok(),
                alarm::planned(phone).rings.len()
            ));
        }
        "cancel" => {
            let _ = alarm::cancel(phone, arg);
            phone.log(&format!(
                "alarm: cancelled, planned {}",
                alarm::planned(phone).rings.len()
            ));
        }
        "ringnow" => {
            let mut r = test_ring("now", 0);
            r.sound = arg.to_string();
            r.at = now();
            let ok = ring::start(phone, &r);
            phone.log(&format!("alarm: ring now: {:?}", ok.is_ok()));
        }
        "stopring" => {
            let _ = ring::stop(phone);
            phone.log("alarm: stopped");
        }
        "status" => status(phone),
        "speak" => {
            let r = speech::speak(
                phone,
                &speech::Reading {
                    lines: vec![
                        "Good morning.".into(),
                        "This is the Plenty sample reading aloud.".into(),
                    ],
                    voice: String::new(),
                    speed: 1.0,
                    pause_ms: 350,
                    channel: "readout".into(),
                    title: "Reading aloud".into(),
                    stop: "Stop reading".into(),
                },
            );
            phone.log(&format!("speech: speak {:?}", r.is_ok()));
        }
        "voices" => {
            // on a thread of its own: Android's speech engine answers on Android's main thread, which waits for the
            // screen's thread while the app starts, so waiting on the screen's thread would hold both up
            if let Some(p) = phone_static() {
                std::thread::spawn(move || {
                    let v = speech::voices(p);
                    let best = speech::best_voice(&v, "", "en-AU").map(|v| v.name.clone());
                    p.log(&format!(
                        "speech: {} voices, best for en-AU {best:?}",
                        v.len()
                    ));
                });
            }
        }
        "calendar" => {
            if !calendar::allowed(phone) {
                let _ = calendar::ask(phone);
                phone.log("calendar: asked");
            } else {
                let cals = calendar::calendars(phone);
                let t = now();
                let week = calendar::events(phone, t - 7 * 86_400_000, t + 7 * 86_400_000, None);
                let next = calendar::next(phone, t);
                let today = calendar::today(phone, t);
                let days = cals
                    .first()
                    .map(|c| {
                        let d = calendar::Day::local(t, 0);
                        let to = calendar::Day::from_number(d.number() + 365);
                        calendar::days_with_events(phone, c.id, d, to).len()
                    })
                    .unwrap_or(0);
                phone.log(&format!(
                    "calendar: {} calendars, {} events this fortnight, next {}, today {}, days with events in the first calendar this year {days}",
                    cals.len(),
                    week.len(),
                    next.is_some(),
                    today.len()
                ));
            }
        }
        "sound" | "soundfile" => {
            let p = phone_static();
            let then = |picked: Option<(String, String)>| {
                if let Some(p) = phone_static() {
                    p.log(&format!(
                        "sound: picked {}, title {} letters",
                        picked.is_some(),
                        picked.map(|(_, t)| t.chars().count()).unwrap_or(0)
                    ));
                }
            };
            let r = match p {
                Some(p) if what == "sound" => {
                    sound::pick_sound(p, sound::SoundKind::Alarm, None, then)
                }
                Some(p) => sound::pick_sound_file(p, then),
                None => Err("no phone".into()),
            };
            phone.log(&format!("sound: picker open {:?}", r.is_ok()));
        }
        "screen" => {
            let a = screen::keep_on(phone, true);
            let b = screen::brightness(phone, Some(0.2));
            let c = screen::over_lock(phone, true);
            phone.log(&format!(
                "screen: keep on {:?}, brightness {:?}, over lock {:?}",
                a.is_ok(),
                b.is_ok(),
                c.is_ok()
            ));
        }
        "nightstand" => {
            let _ = screen::over_lock(phone, true);
            let _ = screen::keep_on(phone, true);
            phone.log("screen: opened by the screen saver");
        }
        "page" => {
            let r = match arg {
                "exact" => alarm::open_exact_page(phone),
                "full" => ring::open_full_screen_page(phone),
                "battery" => notify::open_battery_page(phone),
                _ => notify::open_channel_page(phone, "ringing"),
            };
            phone.log(&format!("page {arg}: {:?}", r.is_ok()));
        }
        _ => return false,
    }
    true
}

fn phone_static() -> Option<&'static Phone> {
    crate::system::phone()
}

/// What Android allows, for the warning card's checks.
fn status(phone: &Phone) {
    let (vol, most) = notify::alarm_volume(phone);
    phone.log(&format!(
        "status: unlocked {}, exact {}, full screen {}, ringing blocked {}, notifications {}, alarm volume {vol}/{most}, battery restricted {}, device dir {}, planned {}",
        device::unlocked(phone),
        alarm::exact_allowed(phone),
        ring::full_screen_allowed(phone),
        notify::channel_blocked(phone, "ringing"),
        notify::allowed(phone),
        notify::battery_restricted(phone),
        device::dir(phone).is_some(),
        alarm::planned(phone).rings.len()
    ));
    // the device store, round trip
    let mut kv = device::values(phone, "sample-locked.json");
    let n = kv
        .get("opened")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
        + 1;
    kv.set("opened", &n.to_string());
    let saved = device::save_values(phone, "sample-locked.json", &kv);
    phone.log(&format!(
        "status: device store opened {n} times, saved {:?}",
        saved.is_ok()
    ));
}

/// The shell's alarm events (ids and counts only in the log).
pub fn event(e: &Event, phone: &Phone) {
    let unlocked = device::unlocked(phone);
    match e {
        Event::Fired { id } => phone.log(&format!("alarm event: fired {id}, unlocked {unlocked}")),
        Event::Missed { id, at } => phone.log(&format!(
            "alarm event: missed {id}, {} s ago",
            (now() - at) / 1000
        )),
        Event::Reset { why } => {
            phone.log(&format!(
                "alarm event: reset {why:?}, unlocked {unlocked}, planned {}",
                alarm::planned(phone).rings.len()
            ));
            // the device store is readable before the first unlock
            let kv = device::values(phone, "sample-locked.json");
            phone.log(&format!(
                "alarm event: device store readable, opened {:?}",
                kv.get("opened")
            ));
        }
        Event::Snooze { id } => {
            // snooze: the same ring again in a minute (Clock: its snooze length)
            let r = alarm::set(phone, &test_ring(id, 60));
            phone.log(&format!(
                "alarm event: snooze {id}, set again {:?}",
                r.is_ok()
            ));
        }
        Event::Stop { id } => phone.log(&format!("alarm event: stop {id}")),
        Event::TimedOut { id } => phone.log(&format!("alarm event: timed out {id}")),
        Event::VolumeKey { id, up } => {
            // the sample's choice: a volume key stops it (Clock: Settings decide)
            let _ = ring::stop(phone);
            phone.log(&format!("alarm event: volume key {id} up {up}: stopped"));
        }
        Event::Flipped { id } => phone.log(&format!("alarm event: flipped {id}")),
        Event::Shaken { id, count } => phone.log(&format!("alarm event: shaken {id} {count}")),
        Event::SpeechDone => phone.log("alarm event: speech done"),
        Event::Due { id } => phone.log(&format!("alarm event: due {id}")),
        Event::BeepsEnded { stopped } => {
            phone.log(&format!("alarm event: beeps ended, stopped {stopped}"))
        }
    }
}
