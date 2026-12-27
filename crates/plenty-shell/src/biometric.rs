//! App lock's fingerprint (docs/SHELL.md "Biometric"): Android's own `BiometricPrompt`, through the shell's helper
//! `PlentyBiometric` (Android 9 and newer). The answer comes back once, on Android's main thread.
//!
//! [`unlock`] unlocks one thing, apart from App lock (Wallet's ID cards; later locked notes): the same prompt, but a
//! fingerprint, face or the phone's own PIN, pattern or password will do, as Wallet 0.20.4's `BIOMETRIC_WEAK |
//! DEVICE_CREDENTIAL`. Android 8 and 9 show the phone's confirm-your-PIN screen instead.

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use jni::objects::{JClass, JValue};
use jni::JNIEnv;

use crate::phone::{class, Phone};

/// What the prompt said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Recognised.
    Yes,
    /// Cancelled, or not recognised in the end.
    No,
    /// No fingerprint set up, or none on this phone (or Android older than 9).
    NotHere,
}

/// What unlocking one thing said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlock {
    /// Unlocked: show it.
    Yes,
    /// Cancelled, or not recognised in the end: keep it locked.
    No,
    /// The phone has no screen lock, so nothing can be locked ("This phone has no screen lock, so ID cards can't be
    /// locked. Set one in your phone's settings.").
    NoLock,
}

type Waiting = Box<dyn FnOnce(Answer) + Send>;
static WAITING: Mutex<Vec<(i32, Waiting)>> = Mutex::new(Vec::new());
static NEXT: AtomicI32 = AtomicI32::new(1);

/// Shows Android's fingerprint prompt over the app, titled `title`, with `cancel` as its button.
pub fn ask(
    phone: &Phone,
    title: &str,
    cancel: &str,
    then: impl FnOnce(Answer) + Send + 'static,
) -> Result<(), String> {
    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    WAITING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((request, Box::new(then)));
    let out = phone.with_screen("the fingerprint prompt couldn't be shown", |env, a| {
        let c = class(env, a, "org.plentysoftware.shell.PlentyBiometric")?;
        let (t, x) = (env.new_string(title)?, env.new_string(cancel)?);
        env.call_static_method(
            &c,
            "ask",
            "(Landroid/app/Activity;ILjava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::Object(a),
                JValue::Int(request),
                JValue::Object(&t),
                JValue::Object(&x),
            ],
        )?;
        Ok(())
    });
    if out.is_err() {
        WAITING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(r, _)| *r != request);
    }
    out
}

/// Whether the phone has a screen lock (a PIN, pattern or password; `KeyguardManager.isDeviceSecure`), which
/// [`unlock`] needs. False when it can't be asked.
pub fn has_lock(phone: &Phone) -> bool {
    phone
        .with_screen("the screen lock couldn't be checked", |env, a| {
            let c = class(env, a, "org.plentysoftware.shell.PlentyBiometric")?;
            env.call_static_method(
                &c,
                "hasLock",
                "(Landroid/app/Activity;)Z",
                &[JValue::Object(a)],
            )?
            .z()
        })
        .unwrap_or(false)
}

/// Unlocks one thing (an ID card): Android's prompt titled `title` ("Unlock to show"), with `subtitle` under it (the
/// card's name, or ""), taking a fingerprint, a face or the phone's PIN, pattern or password. `then` gets the answer
/// once, on Android's main thread. Needs the app open.
pub fn unlock(
    phone: &Phone,
    title: &str,
    subtitle: &str,
    then: impl FnOnce(Unlock) + Send + 'static,
) -> Result<(), String> {
    if crate::phone::sdk(phone) < 29 {
        // Android 8 and 9: the phone's own confirm-your-PIN screen, whose answer comes back to an activity
        return crate::files::pick(
            phone,
            &crate::files::Pick::Unlock(title.to_string(), subtitle.to_string()),
            move |a| {
                then(match a.as_deref() {
                    Some("1") => Unlock::Yes,
                    Some("-1") => Unlock::NoLock,
                    _ => Unlock::No,
                })
            },
        );
    }
    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    WAITING.lock().unwrap_or_else(|e| e.into_inner()).push((
        request,
        Box::new(move |a: Answer| {
            then(match a {
                Answer::Yes => Unlock::Yes,
                Answer::No => Unlock::No,
                Answer::NotHere => Unlock::NoLock,
            })
        }),
    ));
    let out = phone.with_screen("the unlock prompt couldn't be shown", |env, a| {
        let c = class(env, a, "org.plentysoftware.shell.PlentyBiometric")?;
        let (t, s) = (env.new_string(title)?, env.new_string(subtitle)?);
        env.call_static_method(
            &c,
            "unlock",
            "(Landroid/app/Activity;ILjava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::Object(a),
                JValue::Int(request),
                JValue::Object(&t),
                JValue::Object(&s),
            ],
        )?;
        Ok(())
    });
    if out.is_err() {
        WAITING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(r, _)| *r != request);
    }
    out
}

/// App lock's way to the phone's own unlock (Plenty Core 0.35.0; the Standard 5.0.1 §8.12, outside review SEC-04):
/// whether the phone has a screen lock, and [`unlock`]'s prompt (a fingerprint, a face or the phone's own PIN,
/// pattern or password). `Phone::kept` sets it, so every app's App lock prefers the phone's unlock where there is
/// one, and asks for it once every wait after wrong tries is used up.
pub(crate) fn wire_app_lock() {
    plenty_ui::lock::set_phone_unlock(app_lock_ready, app_lock_ask);
}

fn app_lock_ready() -> bool {
    crate::phone::kept_phone().is_some_and(has_lock)
}

fn app_lock_ask(done: Box<dyn FnOnce(bool) + Send + 'static>) {
    let Some(phone) = crate::phone::kept_phone() else {
        done(false);
        return;
    };
    let title = plenty_ui::words::word("plenty_core_lock_phone_title");
    // a prompt that couldn't be shown leaves the button on App lock's page, to be tapped again
    let _ = unlock(phone, title, "", move |u| done(u == Unlock::Yes));
}

/// `PlentyBiometric` answering a prompt (reviewed in docs/SHELL.md).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyBiometric_answered<'a>(
    _env: JNIEnv<'a>,
    _class: JClass<'a>,
    request: i32,
    answer: i32,
) {
    let then = {
        let mut w = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        w.iter()
            .position(|(r, _)| *r == request)
            .map(|i| w.remove(i).1)
    };
    if let Some(then) = then {
        then(match answer {
            1 => Answer::Yes,
            0 => Answer::No,
            _ => Answer::NotHere,
        });
    }
}
