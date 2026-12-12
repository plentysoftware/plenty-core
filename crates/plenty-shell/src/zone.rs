//! The phone's time zone, from Android's `TimeZone` (its name, and its offset at any moment, summer time included),
//! for `plenty_sync::calendar_bridge` and anything else that needs the person's local day.

use jni::objects::{JString, JValue};
use plenty_sync::calendar_bridge::Zone;

use crate::phone::Phone;

/// The phone's time zone as it is now.
pub struct PhoneZone<'a>(&'a Phone);

impl<'a> PhoneZone<'a> {
    /// The phone's zone.
    pub fn new(phone: &'a Phone) -> Self {
        PhoneZone(phone)
    }
}

impl Zone for PhoneZone<'_> {
    fn id(&self) -> String {
        self.0
            .with("the time zone couldn't be read", |env, _| {
                let tz = env
                    .call_static_method(
                        "java/util/TimeZone",
                        "getDefault",
                        "()Ljava/util/TimeZone;",
                        &[],
                    )?
                    .l()?;
                let id: JString = env
                    .call_method(&tz, "getID", "()Ljava/lang/String;", &[])?
                    .l()?
                    .into();
                let s: String = env.get_string(&id)?.into();
                Ok(s)
            })
            .unwrap_or_else(|_| "UTC".into())
    }

    fn offset(&self, at: i64) -> i64 {
        self.0
            .with("the time zone couldn't be read", |env, _| {
                let tz = env
                    .call_static_method(
                        "java/util/TimeZone",
                        "getDefault",
                        "()Ljava/util/TimeZone;",
                        &[],
                    )?
                    .l()?;
                Ok(i64::from(
                    env.call_method(&tz, "getOffset", "(J)I", &[JValue::Long(at)])?
                        .i()?,
                ))
            })
            .unwrap_or(0)
    }
}
