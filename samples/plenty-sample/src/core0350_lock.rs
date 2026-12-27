//! Plenty Core 0.35.0's lock pieces in the sample (Settings › Sample checks): App lock's growing waits after wrong
//! tries (outside review SEC-04), worked out by Core's own `plenty_ui::lock` on a made-up lock, never the sample's.

use plenty_ui::lock::{Asking, Lock, Outcome, Purpose};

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
