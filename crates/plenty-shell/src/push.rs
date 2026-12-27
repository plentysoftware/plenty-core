//! Instant sync on Android (Plenty Core 0.35.0, C1 and K1; docs/SHELL.md "Instant sync"): the shell's
//! `PlentyPush` speaks UnifiedPush to the phone's push app (ntfy, the Plenty Connect app, any distributor; no
//! Google), and this hands what it hears to [`plenty_sync::push`]: the endpoint (told to Plenty Connect), and each
//! ping, which starts a round at once as a one-off WorkManager job ([`plenty_sync::push::JOB`], under the same
//! Only on Wi-Fi and Only while charging as the repeat). The 15-minute repeat stays as the fallback.
//!
//! Nothing for an app to call: [`crate::sync_job::ensure`] (at start and after joining) registers or stops it, and
//! Settings › Plenty Connect's Instant sync switch is answered by Core.

use std::path::Path;
use std::sync::Arc;

use jni::objects::{JClass, JObject, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use plenty_sync::push::{self as p, Instant, PushState};
use plenty_sync::round::SyncApp;

use crate::background::{schedule_needing, Needs, When};
use crate::jcall::{self, Arg};
use crate::phone::Phone;

const PUSH: &str = "org.plentysoftware.shell.PlentyPush";

/// Every UnifiedPush distributor on the phone (package names).
pub fn distributors(phone: &Phone) -> Vec<String> {
    let t = jcall::text(phone, PUSH, "distributors", true, &[]).unwrap_or_default();
    serde_json::from_str(&t).unwrap_or_default()
}

/// Registers with the push app (or again: the spec asks for it at each start), or stops listening when the app
/// isn't joined or the person turned instant sync off; then tells the server, on a thread. Returns what it's doing.
pub fn start(phone: &Phone, app: &Arc<dyn SyncApp>) -> Instant {
    let dir = &app.dir();
    let client = app.client();
    let s = PushState::read(dir);
    let joined = client.is_joined();
    let found = distributors(phone);
    if joined && s.on {
        if let Some(d) = p::pick_distributor(s.distributor.as_deref(), &found) {
            let token = p::token(dir);
            let name = crate::phone::package(phone).unwrap_or_default();
            if jcall::yes(
                phone,
                PUSH,
                "register",
                true,
                &[Arg::S(&d), Arg::S(&token), Arg::S(&name)],
            ) {
                PushState::update(dir, |s| s.distributor = Some(d.clone()));
            }
        }
    } else if let Some(d) = s.distributor.clone() {
        if !s.token.is_empty() {
            jcall::yes(
                phone,
                PUSH,
                "unregister",
                true,
                &[Arg::S(&d), Arg::S(&s.token)],
            );
        }
        PushState::update(dir, |s| {
            s.distributor = None;
            s.endpoint = None;
        });
    }
    tell_later(phone, app);
    p::status(
        &PushState::read(dir),
        found.len(),
        joined,
        client.heard_feature(p::FEATURE),
    )
}

/// Tells the server the endpoint (or that it stopped) on a thread of its own, then redraws Settings' line.
fn tell_later(phone: &Phone, app: &Arc<dyn SyncApp>) {
    if p::to_tell(&PushState::read(&app.dir())).is_none() {
        return;
    }
    let app = app.clone();
    let phone = phone.without_screen().ok();
    std::thread::spawn(move || {
        if let Err(e) = p::tell_server(&app.dir(), app.client()) {
            if let Some(ph) = &phone {
                ph.log(&format!(
                    "instant sync: the server wasn't told ({})",
                    e.code
                ));
            }
        }
        if let Some(ph) = &phone {
            crate::sync_job::refresh_settings(ph);
        }
    });
}

/// What a ping starts: a one-off round, under the person's Only on Wi-Fi and Only while charging.
fn sync_soon(phone: &Phone, dir: &Path) {
    let n = plenty_sync::schedule::needs(dir);
    let needs = Needs {
        network: true,
        wifi: n.wifi_only,
        charging: n.charging_only,
    };
    if let Err(e) = schedule_needing(phone, p::JOB, When::Once(0), needs) {
        phone.log(&format!(
            "instant sync: the round couldn't be started ({e})"
        ));
    }
}

/// Called by the shell's `PlentyPush` for each answer from the push app, on its worker thread.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "Instant sync"): only reads what JNI hands it.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyPush_event<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    context: JObject<'a>,
    kind: JString<'a>,
    token: JString<'a>,
    value: JString<'a>,
) -> jboolean {
    let read = |env: &mut JNIEnv<'a>, s: &JString<'a>| -> String {
        if s.is_null() {
            return String::new();
        }
        env.get_string(s).map(String::from).unwrap_or_default()
    };
    let (kind, token, value) = (
        read(&mut env, &kind),
        read(&mut env, &token),
        read(&mut env, &value),
    );
    let Ok(phone) = Phone::from_context(&mut env, &context) else {
        return JNI_FALSE;
    };
    let Some(app) = crate::sync_job::app(&phone) else {
        return JNI_FALSE;
    };
    let dir = app.dir();
    // anything not sent with this app's own token is someone else's (the receiver is exported, as the spec needs)
    if !p::is_mine(&dir, &token) {
        return JNI_FALSE;
    }
    match kind.as_str() {
        "endpoint" => {
            p::new_endpoint(&dir, &value);
            if let Err(e) = p::tell_server(&dir, app.client()) {
                phone.log(&format!(
                    "instant sync: the server wasn't told ({})",
                    e.code
                ));
            }
        }
        "message" => {
            let now = plenty_sync::Clock::now_ms(&plenty_sync::SystemClock);
            p::pinged(&dir, now);
            sync_soon(&phone, &dir);
        }
        "unregistered" => p::lost(&dir, None),
        "failed" => p::lost(&dir, Some(&value)),
        _ => return JNI_FALSE,
    }
    crate::sync_job::refresh_settings(&phone);
    JNI_TRUE
}
