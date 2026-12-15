//! The phone's light sensor while a screen asks for it (branch `plants-core`; Plenty Plants' light meter, handover
//! §12.1 item 2): start it when the meter opens, ask for the latest reading every so often (a Slint timer), and stop
//! it when the screen closes or the app goes to the background. The shell's small `PlentySensor` listens; the
//! keeping and the maths are plain Rust ([`Readings`]), tested on the computer. No permission is needed.

use std::collections::VecDeque;

/// Readings kept over a time, oldest first, as (milliseconds, lux): the meter's average and the last minute's graph.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Readings {
    kept: VecDeque<(i64, f32)>,
    /// How long readings are kept, in milliseconds.
    pub window: i64,
}

impl Readings {
    /// Readings kept for `window` milliseconds.
    pub fn new(window: i64) -> Readings {
        Readings {
            kept: VecDeque::new(),
            window,
        }
    }

    /// Adds a reading taken at `at`; anything older than the window goes. Readings that aren't real (below 0, not a
    /// number) are left out.
    pub fn add(&mut self, at: i64, lux: f32) {
        if !lux.is_finite() || lux < 0.0 {
            return;
        }
        self.kept.push_back((at, lux));
        while self
            .kept
            .front()
            .is_some_and(|(t, _)| at - *t > self.window)
        {
            self.kept.pop_front();
        }
    }

    /// The average of the readings since `since` (None with none).
    pub fn average_since(&self, since: i64) -> Option<f32> {
        let v: Vec<f32> = self
            .kept
            .iter()
            .filter(|(t, _)| *t >= since)
            .map(|(_, l)| *l)
            .collect();
        (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
    }

    /// Every reading kept, oldest first.
    pub fn all(&self) -> Vec<(i64, f32)> {
        self.kept.iter().copied().collect()
    }

    /// The lowest and highest kept.
    pub fn range(&self) -> Option<(f32, f32)> {
        let lo = self.kept.iter().map(|(_, l)| *l).reduce(f32::min)?;
        let hi = self.kept.iter().map(|(_, l)| *l).reduce(f32::max)?;
        Some((lo, hi))
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use crate::phone::{class, Phone};

    const SENSOR: &str = "org.plentysoftware.shell.PlentySensor";

    /// Whether the phone has a light sensor.
    pub fn has_light(phone: &Phone) -> bool {
        phone
            .with_screen("the light sensor couldn't be found", |env, a| {
                let cls = class(env, a, SENSOR)?;
                env.call_static_method(
                    &cls,
                    "hasLight",
                    "(Landroid/app/Activity;)Z",
                    &[JValue::Object(a)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Starts the light sensor; false when the phone has none.
    pub fn start_light(phone: &Phone) -> bool {
        phone
            .with_screen("the light sensor couldn't be started", |env, a| {
                let cls = class(env, a, SENSOR)?;
                env.call_static_method(
                    &cls,
                    "startLight",
                    "(Landroid/app/Activity;)Z",
                    &[JValue::Object(a)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Stops the light sensor.
    pub fn stop_light(phone: &Phone) {
        let _ = phone.with_screen("the light sensor couldn't be stopped", |env, a| {
            let cls = class(env, a, SENSOR)?;
            env.call_static_method(&cls, "stopLight", "()V", &[])?;
            Ok(())
        });
    }

    /// The latest reading in lux and how old it is in milliseconds, or None before the first (or with no sensor).
    pub fn light(phone: &Phone) -> Option<(f32, i64)> {
        phone
            .with_screen("the light sensor couldn't be read", |env, a| {
                let cls = class(env, a, SENSOR)?;
                let lux = env.call_static_method(&cls, "lightLux", "()F", &[])?.f()?;
                let age = env.call_static_method(&cls, "lightAge", "()J", &[])?.j()?;
                Ok((lux >= 0.0 && age >= 0).then_some((lux, age)))
            })
            .ok()
            .flatten()
    }
}

#[cfg(target_os = "android")]
pub use android::{has_light, light, start_light, stop_light};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_over_a_window() {
        let mut r = Readings::new(60_000);
        r.add(0, 100.0);
        r.add(10_000, 300.0);
        r.add(20_000, f32::NAN);
        r.add(20_000, -1.0);
        assert_eq!(r.all().len(), 2);
        assert_eq!(r.average_since(0), Some(200.0));
        assert_eq!(r.average_since(5_000), Some(300.0));
        r.add(69_000, 500.0);
        assert_eq!(r.all(), vec![(10_000, 300.0), (69_000, 500.0)]);
        assert_eq!(r.range(), Some((300.0, 500.0)));
        assert_eq!(Readings::new(1).average_since(0), None);
    }
}
