//! Handing a code's details to another app's own screen (Plenty Code Scanner, branch `codes-core`): a Wi-Fi network
//! through Android's "add networks" question (Android 11 and newer; on older phones the app copies the password and
//! opens Wi-Fi settings through `files::open_system("wifi")`), a new contact and a new event through Android's insert
//! screens, which Plenty Contacts and Plenty Calendar answer when they're on the phone. The person confirms each one
//! there; nothing is saved by this. Calls, messages, emails, maps and links go through `files::open_link`.

/// Whether a Wi-Fi code's security means WPA3 (`T:SAE` or `T:WPA3`).
///
/// ```
/// assert!(plenty_shell::handoff::wpa3("SAE"));
/// assert!(!plenty_shell::handoff::wpa3("WPA"));
/// ```
pub fn wpa3(security: &str) -> bool {
    matches!(security.to_ascii_uppercase().as_str(), "SAE" | "WPA3")
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use crate::phone::{class, Phone};

    const HANDOFF: &str = "org.plentysoftware.shell.PlentyHandoff";

    /// Asks Android to add a Wi-Fi network (Android 11 and newer). False on older phones, or when it couldn't open.
    pub fn wifi(phone: &Phone, ssid: &str, password: &str, security: &str, hidden: bool) -> bool {
        phone
            .with_screen("Wi-Fi couldn't be added", |env, a| {
                let cls = class(env, a, HANDOFF)?;
                let s = env.new_string(ssid)?;
                let p = env.new_string(password)?;
                env.call_static_method(
                    &cls,
                    "wifi",
                    "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;ZZ)Z",
                    &[
                        JValue::Object(a),
                        JValue::Object(&s),
                        JValue::Object(&p),
                        JValue::Bool(u8::from(super::wpa3(security))),
                        JValue::Bool(u8::from(hidden)),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Opens a new contact, filled in, in the phone's contacts app.
    pub fn contact(
        phone: &Phone,
        name: &str,
        mobile: &str,
        email: &str,
        work: &str,
        address: &str,
    ) -> bool {
        phone
            .with_screen("contacts couldn't open", |env, a| {
                let cls = class(env, a, HANDOFF)?;
                let n = env.new_string(name)?;
                let m = env.new_string(mobile)?;
                let e = env.new_string(email)?;
                let w = env.new_string(work)?;
                let ad = env.new_string(address)?;
                let args = [
                    JValue::Object(a),
                    JValue::Object(&n),
                    JValue::Object(&m),
                    JValue::Object(&e),
                    JValue::Object(&w),
                    JValue::Object(&ad),
                ];
                env.call_static_method(
                    &cls,
                    "contact",
                    "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
                    &args,
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Opens a new event, filled in, in the phone's calendar (`start` and `end` in ms; 0 for not given).
    pub fn event(
        phone: &Phone,
        title: &str,
        start: i64,
        end: i64,
        all_day: bool,
        place: &str,
        notes: &str,
    ) -> bool {
        phone
            .with_screen("the calendar couldn't open", |env, a| {
                let cls = class(env, a, HANDOFF)?;
                let t = env.new_string(title)?;
                let p = env.new_string(place)?;
                let n = env.new_string(notes)?;
                env.call_static_method(
                    &cls,
                    "event",
                    "(Landroid/app/Activity;Ljava/lang/String;JJZLjava/lang/String;Ljava/lang/String;)Z",
                    &[
                        JValue::Object(a),
                        JValue::Object(&t),
                        JValue::Long(start),
                        JValue::Long(end),
                        JValue::Bool(u8::from(all_day)),
                        JValue::Object(&p),
                        JValue::Object(&n),
                    ],
                )?
                .z()
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "android")]
pub use android::{contact, event, wifi};
