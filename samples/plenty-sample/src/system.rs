//! The sample's use of plenty-shell: the phone, background work, notifications and permissions.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use plenty_shell::background::{schedule, When};
use plenty_shell::notify::{self, Note};
use plenty_shell::permission;
use plenty_shell::phone::Phone;
use slint::ComponentHandle;

use crate::settings::State;
use crate::SampleWindow;

static PHONE: OnceLock<Phone> = OnceLock::new();

/// At start: the phone, the notification channel, and a one-off job in five seconds. Gives whether that was
/// scheduled, and what the last job wrote down.
pub fn start(app: &slint::android::AndroidApp) -> (Result<(), String>, Option<String>) {
    let phone = match Phone::from_app(app) {
        Ok(p) => PHONE.get_or_init(|| p),
        Err(e) => return (Err(e), None),
    };
    let _ = notify::channel(phone, "sample", "Sample", false);
    let ran = phone
        .files()
        .and_then(|d| std::fs::read_to_string(d.join("background-ran")).ok());
    (schedule(phone, "sample-check", When::Once(5), false), ran)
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
        let _ = notify::show(
            phone,
            &Note {
                id: 1,
                channel: "sample".into(),
                title: "Plenty sample".into(),
                text: format!("The background job \"{job}\" ran by itself."),
            },
        );
    }
    std::fs::write(dir.join("background-ran"), format!("{job} {secs}\n")).is_ok()
}
