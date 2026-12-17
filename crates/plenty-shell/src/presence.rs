//! The screen signals (Plenty Core branch `find-core`, for Plenty Find's "phone in use while driving"; Declan's yes,
//! new apps answer A1): "screen unlocked" (`USER_PRESENT`), "screen on" and "screen off". Android only delivers
//! them to receivers registered while the app runs, so the shell's `PlentyPresence` registers one only while Rust
//! asks (Find: only while driving), and Rust takes what it heard as lines. [`Uses`] turns them into the times the
//! phone was unlocked and on, tested on the computer. No permission is needed.
//!
//! ```
//! use plenty_shell::presence::{Signal, Uses};
//! let mut u = Uses::default();
//! for line in ["off 0", "on 1000", "unlocked 2000", "off 9000"] {
//!     u.add(Signal::from_line(line).unwrap());
//! }
//! assert_eq!(u.take_finished(), vec![(2000, 9000)]);
//! ```

/// One screen signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// The screen came on (maybe still locked).
    On(i64),
    /// The phone was unlocked.
    Unlocked(i64),
    /// The screen went off.
    Off(i64),
}

impl Signal {
    /// From the shell's line (`on 1000`, `unlocked 2000`, `off 9000`).
    pub fn from_line(line: &str) -> Option<Signal> {
        let (k, t) = line.split_once(' ')?;
        let t = t.trim().parse().ok()?;
        match k {
            "on" => Some(Signal::On(t)),
            "unlocked" => Some(Signal::Unlocked(t)),
            "off" => Some(Signal::Off(t)),
            _ => None,
        }
    }
}

/// The times the phone was unlocked and on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uses {
    since: Option<i64>,
    done: Vec<(i64, i64)>,
}

impl Uses {
    /// Takes one signal.
    pub fn add(&mut self, s: Signal) {
        match s {
            Signal::Unlocked(t) => {
                self.since.get_or_insert(t);
            }
            Signal::Off(t) => {
                if let Some(from) = self.since.take() {
                    if t > from {
                        self.done.push((from, t));
                    }
                }
            }
            Signal::On(_) => {}
        }
    }

    /// Whether the phone is in use now (unlocked and on).
    pub fn in_use(&self) -> bool {
        self.since.is_some()
    }

    /// The finished uses so far (from, to), taken.
    pub fn take_finished(&mut self) -> Vec<(i64, i64)> {
        std::mem::take(&mut self.done)
    }

    /// Ends a use still going at `now` (the drive ended), giving everything finished.
    pub fn close(&mut self, now: i64) -> Vec<(i64, i64)> {
        self.add(Signal::Off(now));
        self.take_finished()
    }
}

#[cfg(target_os = "android")]
pub use android::*;

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObjectArray, JString, JValue};

    use super::Signal;
    use crate::phone::{class, Phone};

    const CLASS: &str = "org.plentysoftware.shell.PlentyPresence";

    fn call(phone: &Phone, method: &str) -> Result<(), String> {
        phone.with("the screen signals couldn't change", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                method,
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        })
    }

    /// Starts hearing the screen signals (the first line says how the screen is now).
    pub fn start(phone: &Phone) -> Result<(), String> {
        call(phone, "start")
    }

    /// Stops hearing them (an "off" line ends any use).
    pub fn stop(phone: &Phone) -> Result<(), String> {
        call(phone, "stop")
    }

    /// Takes what was heard since the last time.
    pub fn take(phone: &Phone) -> Vec<Signal> {
        phone
            .with("the screen signals couldn't be read", |env, c| {
                let cls = class(env, c, CLASS)?;
                let got = env
                    .call_static_method(
                        &cls,
                        "take",
                        "(Landroid/content/Context;)[Ljava/lang/String;",
                        &[JValue::Object(c)],
                    )?
                    .l()?;
                if got.is_null() {
                    return Ok(Vec::new());
                }
                let arr = JObjectArray::from(got);
                let n = env.get_array_length(&arr)?;
                let mut out = Vec::new();
                for i in 0..n {
                    let o = env.get_object_array_element(&arr, i)?;
                    if !o.is_null() {
                        let s: String = env.get_string(&JString::from(o))?.into();
                        if let Some(sig) = Signal::from_line(&s) {
                            out.push(sig);
                        }
                    }
                }
                Ok(out)
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn uses() {
        let mut u = Uses::default();
        u.add(Signal::On(0));
        assert!(!u.in_use(), "on but locked");
        u.add(Signal::Unlocked(10));
        u.add(Signal::Unlocked(20));
        assert!(u.in_use());
        u.add(Signal::Off(100));
        u.add(Signal::Off(200));
        assert_eq!(u.take_finished(), vec![(10, 100)]);
        u.add(Signal::Unlocked(300));
        assert_eq!(u.close(400), vec![(300, 400)]);
        assert!(Signal::from_line("bright 1").is_none());
        assert!(Signal::from_line("on x").is_none());
    }
}
