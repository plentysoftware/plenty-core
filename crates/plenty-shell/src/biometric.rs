//! App lock's fingerprint (docs/SHELL.md "Biometric"): Android's own `BiometricPrompt`, through the shell's helper
//! `PlentyBiometric` (Android 9 and newer). The answer comes back once, on Android's main thread.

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
