//! Joining another phone's private Wi-Fi link from its QR code (Declan's answer P3; Android 10 and newer, where
//! Android asks the person once with its own dialog). While joined, the app's own connections go over the link (so
//! the send reaches the other phone at [`Joined::At`]'s address); [`leave`] puts them back. No permission needs
//! asking.
//!
//! ```
//! use plenty_shell::wifi_join::{from_java, Joined};
//! assert_eq!(from_java(2, Some("192.168.49.1".into())), Joined::At("192.168.49.1".into()));
//! assert_eq!(from_java(2, None), Joined::Joining);
//! assert_eq!(from_java(3, None), Joined::Failed);
//! ```

/// Where joining is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Joined {
    /// Not joining.
    Idle,
    /// Android is asking the person, or joining.
    Joining,
    /// Joined: the other phone's address on the link.
    At(String),
    /// The person said no, or the link couldn't be found.
    Failed,
    /// The link went away.
    Lost,
}

/// The state from the shell's numbers (`PlentyWifiJoin`).
pub fn from_java(state: i32, gateway: Option<String>) -> Joined {
    match state {
        1 => Joined::Joining,
        2 => match gateway.filter(|g| g.parse::<std::net::Ipv4Addr>().is_ok()) {
            Some(g) => Joined::At(g),
            None => Joined::Joining,
        },
        3 => Joined::Failed,
        4 => Joined::Lost,
        _ => Joined::Idle,
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JString, JValue};

    use super::{from_java, Joined};
    use crate::phone::{class, Phone};

    const CLASS: &str = "org.plentysoftware.shell.PlentyWifiJoin";

    /// Starts joining the link `name` with `password`. False when this phone can't (before Android 10).
    pub fn join(phone: &Phone, name: &str, password: &str) -> bool {
        phone
            .with("the private Wi-Fi link couldn't be joined", |env, c| {
                let cls = class(env, c, CLASS)?;
                let (n, p) = (env.new_string(name)?, env.new_string(password)?);
                env.call_static_method(
                    &cls,
                    "join",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Z",
                    &[JValue::Object(c), JValue::Object(&n), JValue::Object(&p)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Where joining is now.
    pub fn state(phone: &Phone) -> Joined {
        phone
            .with("the private Wi-Fi link couldn't be checked", |env, c| {
                let cls = class(env, c, CLASS)?;
                let state = env.call_static_method(&cls, "state", "()I", &[])?.i()?;
                let g = env
                    .call_static_method(&cls, "gateway", "()Ljava/lang/String;", &[])?
                    .l()?;
                let gateway = if g.is_null() {
                    None
                } else {
                    Some(env.get_string(&JString::from(g))?.into())
                };
                Ok(from_java(state, gateway))
            })
            .unwrap_or(Joined::Failed)
    }

    /// Leaves the link.
    pub fn leave(phone: &Phone) {
        let _ = phone.with("the private Wi-Fi link couldn't be left", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                "leave",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        });
    }
}

#[cfg(target_os = "android")]
pub use android::{join, leave, state};
