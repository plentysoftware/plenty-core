//! Android's own date and time pickers (as today's Plenty apps use them: To Do's due dates, Calendar, Warranty),
//! through the shell's `PlentyPickers`. The answer comes back to `then` on Android's main thread: hand anything for
//! the screen to the screen's own.

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use jni::objects::{JClass, JValue};
use jni::JNIEnv;

use crate::phone::{class, Phone};

type DateAnswer = Box<dyn FnOnce(Option<(i32, u32, u32)>) + Send>;
type TimeAnswer = Box<dyn FnOnce(Option<(u32, u32)>) + Send>;
static DATES: Mutex<Vec<(i32, DateAnswer)>> = Mutex::new(Vec::new());
static TIMES: Mutex<Vec<(i32, TimeAnswer)>> = Mutex::new(Vec::new());
static NEXT: AtomicI32 = AtomicI32::new(1);

/// Android's date picker, open on `year`, `month` (1 to 12) and `day`; `then` gets the date picked, or None.
pub fn date(
    phone: &Phone,
    (year, month, day): (i32, u32, u32),
    then: impl FnOnce(Option<(i32, u32, u32)>) + Send + 'static,
) -> Result<(), String> {
    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    DATES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((request, Box::new(then)));
    let out = phone.with_screen("the date picker couldn't be opened", |env, a| {
        let c = class(env, a, "org.plentysoftware.shell.PlentyPickers")?;
        let (m, d) = (
            i32::try_from(month).unwrap_or(1),
            i32::try_from(day).unwrap_or(1),
        );
        env.call_static_method(
            &c,
            "date",
            "(Landroid/app/Activity;IIII)V",
            &[
                JValue::Object(a),
                JValue::Int(request),
                JValue::Int(year),
                JValue::Int(m),
                JValue::Int(d),
            ],
        )?;
        Ok(())
    });
    if out.is_err() {
        DATES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(r, _)| *r != request);
    }
    out
}

/// Android's time picker, open on `hour` (0 to 23) and `minute`, in 24-hour form or not as the person chose; `then`
/// gets the time picked, or None.
pub fn time(
    phone: &Phone,
    (hour, minute): (u32, u32),
    h24: bool,
    then: impl FnOnce(Option<(u32, u32)>) + Send + 'static,
) -> Result<(), String> {
    let request = NEXT.fetch_add(1, Ordering::Relaxed);
    TIMES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((request, Box::new(then)));
    let out = phone.with_screen("the time picker couldn't be opened", |env, a| {
        let c = class(env, a, "org.plentysoftware.shell.PlentyPickers")?;
        let (h, m) = (
            i32::try_from(hour).unwrap_or(0),
            i32::try_from(minute).unwrap_or(0),
        );
        env.call_static_method(
            &c,
            "time",
            "(Landroid/app/Activity;IIIZ)V",
            &[
                JValue::Object(a),
                JValue::Int(request),
                JValue::Int(h),
                JValue::Int(m),
                JValue::Bool(u8::from(h24)),
            ],
        )?;
        Ok(())
    });
    if out.is_err() {
        TIMES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(r, _)| *r != request);
    }
    out
}

fn take<T>(list: &Mutex<Vec<(i32, T)>>, request: i32) -> Option<T> {
    let mut w = list.lock().unwrap_or_else(|e| e.into_inner());
    w.iter()
        .position(|(r, _)| *r == request)
        .map(|i| w.remove(i).1)
}

/// Called by `PlentyPickers` with the date picked.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyPickers"): only reads the numbers JNI hands it.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyPickers_datePicked<'a>(
    _env: JNIEnv<'a>,
    _class: JClass<'a>,
    request: i32,
    year: i32,
    month: i32,
    day: i32,
) {
    if let Some(then) = take(&DATES, request) {
        let got = (year > 0).then(|| {
            (
                year,
                u32::try_from(month).unwrap_or(1),
                u32::try_from(day).unwrap_or(1),
            )
        });
        then(got);
    }
}

/// Called by `PlentyPickers` with the time picked.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyPickers"): only reads the numbers JNI hands it.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyPickers_timePicked<'a>(
    _env: JNIEnv<'a>,
    _class: JClass<'a>,
    request: i32,
    hour: i32,
    minute: i32,
) {
    if let Some(then) = take(&TIMES, request) {
        let got = (hour >= 0).then(|| {
            (
                u32::try_from(hour).unwrap_or(0),
                u32::try_from(minute).unwrap_or(0),
            )
        });
        then(got);
    }
}
