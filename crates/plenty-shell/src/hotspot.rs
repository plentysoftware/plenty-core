//! A private Wi-Fi link (Declan's answer P3; docs/SHELL.md "Nearby without shared Wi-Fi"): Android's local-only
//! hotspot, with no internet, so mobile data keeps working. Start it, poll [`state`] until it's on, show its name and
//! password as a QR code (`plenty_sync::ways::HotspotCode`), and [`stop`] it when the send is done. The other phone
//! joins with `wifi_join`. Asked for only the first time someone picks it: [`needed`].
//!
//! ```
//! use plenty_shell::hotspot::needed;
//! assert_eq!(needed(34), vec!["android.permission.NEARBY_WIFI_DEVICES"]);
//! assert_eq!(needed(31), vec!["android.permission.ACCESS_FINE_LOCATION"]);
//! assert!(needed(25).is_empty());
//! ```

/// Nearby devices' Wi-Fi permission (Android 13 and newer).
pub const NEARBY_WIFI: &str = "android.permission.NEARBY_WIFI_DEVICES";
/// Precise location (Android 8 to 12 need it for a hotspot).
pub const FINE_LOCATION: &str = "android.permission.ACCESS_FINE_LOCATION";

/// The permissions a private Wi-Fi link needs on Android `sdk` (none before Android 8, which can't make one).
pub fn needed(sdk: i32) -> Vec<&'static str> {
    match sdk {
        33.. => vec![NEARBY_WIFI],
        26..=32 => vec![FINE_LOCATION],
        _ => vec![],
    }
}

/// Where the link is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hotspot {
    /// Not started.
    Idle,
    /// Asked for; Android hasn't answered yet.
    Starting,
    /// Up, with its name and password.
    On {
        /// Its name (SSID).
        name: String,
        /// Its password.
        password: String,
    },
    /// The phone's own hotspot is on, so a private link can't be made ("Turn off your hotspot first").
    OwnHotspotOn,
    /// Android said no for another reason (Wi-Fi off, a permission missing, no channel free).
    Failed,
    /// Android closed it.
    Stopped,
}

/// The state from the shell's numbers (`PlentyHotspot`).
///
/// ```
/// use plenty_shell::hotspot::{from_java, Hotspot};
/// assert_eq!(from_java(3, 3, None, None), Hotspot::OwnHotspotOn);
/// assert_eq!(from_java(2, 0, Some("A".into()), None), Hotspot::Failed);
/// ```
pub fn from_java(
    state: i32,
    reason: i32,
    name: Option<String>,
    password: Option<String>,
) -> Hotspot {
    match state {
        1 => Hotspot::Starting,
        2 => match (name, password) {
            (Some(name), Some(password)) if !name.is_empty() && password.len() >= 8 => {
                Hotspot::On { name, password }
            }
            _ => Hotspot::Failed,
        },
        3 if reason == 3 => Hotspot::OwnHotspotOn,
        3 => Hotspot::Failed,
        4 => Hotspot::Stopped,
        _ => Hotspot::Idle,
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::{from_java, Hotspot};
    use crate::phone::{class, Phone};

    const CLASS: &str = "org.plentysoftware.shell.PlentyHotspot";

    /// Starts the link. False when this phone can't (before Android 8, or no Wi-Fi).
    pub fn start(phone: &Phone) -> bool {
        phone
            .with("the private Wi-Fi link couldn't start", |env, c| {
                let cls = class(env, c, CLASS)?;
                env.call_static_method(
                    &cls,
                    "start",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Where the link is now.
    pub fn state(phone: &Phone) -> Hotspot {
        phone
            .with("the private Wi-Fi link couldn't be checked", |env, c| {
                let cls = class(env, c, CLASS)?;
                let state = env.call_static_method(&cls, "state", "()I", &[])?.i()?;
                let reason = env.call_static_method(&cls, "reason", "()I", &[])?.i()?;
                let mut text = |m: &str| -> jni::errors::Result<Option<String>> {
                    let o = env
                        .call_static_method(&cls, m, "()Ljava/lang/String;", &[])?
                        .l()?;
                    if o.is_null() {
                        return Ok(None);
                    }
                    Ok(Some(env.get_string(&JString::from(o))?.into()))
                };
                let name = text("name")?;
                let password = text("password")?;
                Ok(from_java(state, reason, name, password))
            })
            .unwrap_or(Hotspot::Failed)
    }

    /// Stops the link.
    pub fn stop(phone: &Phone) {
        let _ = phone.with("the private Wi-Fi link couldn't stop", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(&cls, "stop", "()V", &[])?;
            Ok(())
        });
    }
}

#[cfg(target_os = "android")]
pub use android::{start, state, stop};
