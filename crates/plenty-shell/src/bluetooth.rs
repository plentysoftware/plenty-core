//! Sending to a phone nearby over Bluetooth (Declan's answer P3; docs/SHELL.md "Nearby without shared Wi-Fi";
//! Android 10 and newer on both phones). Slow, so the app warns every time and sends at most
//! `plenty_sync::ways::BLUETOOTH_LIMIT`. The waiting phone [`listen`]s with a token from its QR code
//! (`plenty_sync::ways::Extras::bluetooth`); the sending phone [`connect`]s to the phone announcing it. Once
//! [`Link::Connected`], [`Stream`] carries the bytes: the app's own encryption and 6-digit check go over it as on
//! Wi-Fi. Asked for only the first time someone picks it: [`needed`].
//!
//! ```
//! use plenty_shell::bluetooth::needed;
//! assert_eq!(needed(33).len(), 3);
//! assert_eq!(needed(30), vec!["android.permission.ACCESS_FINE_LOCATION"]);
//! ```

/// The Bluetooth permissions on Android 12 and newer (Nearby devices).
pub const NEARBY: [&str; 3] = [
    "android.permission.BLUETOOTH_SCAN",
    "android.permission.BLUETOOTH_ADVERTISE",
    "android.permission.BLUETOOTH_CONNECT",
];

/// The permissions Bluetooth sending needs on Android `sdk` (location on Android 10 and 11, for finding the other
/// phone; none before Android 10, which can't do it).
pub fn needed(sdk: i32) -> Vec<&'static str> {
    match sdk {
        31.. => NEARBY.to_vec(),
        29..=30 => vec!["android.permission.ACCESS_FINE_LOCATION"],
        _ => vec![],
    }
}

/// Where the link is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// Nothing going on.
    Idle,
    /// Waiting for the other phone.
    Waiting,
    /// Looking for the other phone.
    Looking,
    /// Connected: the bytes can go.
    Connected,
    /// It didn't work (Bluetooth off, the other phone not found or gone).
    Failed,
}

/// The state from the shell's number (`PlentyBluetooth`).
///
/// ```
/// assert_eq!(plenty_shell::bluetooth::from_java(3), plenty_shell::bluetooth::Link::Connected);
/// ```
pub fn from_java(n: i32) -> Link {
    match n {
        1 => Link::Waiting,
        2 => Link::Looking,
        3 => Link::Connected,
        4 => Link::Failed,
        _ => Link::Idle,
    }
}

#[cfg(target_os = "android")]
mod android {
    use std::io::{Error, ErrorKind, Read, Write};

    use jni::objects::{JByteArray, JValue};

    use super::{from_java, Link};
    use crate::phone::{class, Phone};

    const CLASS: &str = "org.plentysoftware.shell.PlentyBluetooth";

    fn with_token(phone: &Phone, method: &str, token: [u8; 6]) -> bool {
        phone
            .with("Bluetooth couldn't start", |env, c| {
                let cls = class(env, c, CLASS)?;
                let t = env.byte_array_from_slice(&token)?;
                env.call_static_method(
                    &cls,
                    method,
                    "(Landroid/content/Context;[B)Z",
                    &[JValue::Object(c), JValue::Object(&t)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Whether Bluetooth is there and on (Android 10 and newer).
    pub fn ready(phone: &Phone) -> bool {
        phone
            .with("Bluetooth couldn't be checked", |env, c| {
                let cls = class(env, c, CLASS)?;
                env.call_static_method(
                    &cls,
                    "ready",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Waits for the other phone, announcing `token`.
    pub fn listen(phone: &Phone, token: [u8; 6]) -> bool {
        with_token(phone, "listen", token)
    }

    /// Looks for the phone announcing `token` and connects.
    pub fn connect(phone: &Phone, token: [u8; 6]) -> bool {
        with_token(phone, "connect", token)
    }

    /// Where the link is now.
    pub fn state(phone: &Phone) -> Link {
        phone
            .with("Bluetooth couldn't be checked", |env, c| {
                let cls = class(env, c, CLASS)?;
                env.call_static_method(&cls, "state", "()I", &[])?.i()
            })
            .map(from_java)
            .unwrap_or(Link::Failed)
    }

    /// Stops listening, looking and the connection.
    pub fn stop(phone: &Phone) {
        let _ = phone.with("Bluetooth couldn't stop", |env, c| {
            let cls = class(env, c, CLASS)?;
            env.call_static_method(
                &cls,
                "stop",
                "(Landroid/content/Context;)V",
                &[JValue::Object(c)],
            )?;
            Ok(())
        });
    }

    /// The connected link's bytes, both ways (blocking: use it off the screen's thread).
    pub struct Stream {
        phone: Phone,
    }

    impl Stream {
        /// The link, once [`state`] says [`Link::Connected`].
        pub fn new(phone: &Phone) -> Result<Stream, String> {
            Ok(Stream {
                phone: phone.without_screen()?,
            })
        }
    }

    impl Read for Stream {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let max = i32::try_from(buf.len()).unwrap_or(i32::MAX);
            let got = self
                .phone
                .with("Bluetooth couldn't read", |env, c| {
                    let cls = class(env, c, CLASS)?;
                    let o = env
                        .call_static_method(&cls, "read", "(I)[B", &[JValue::Int(max)])?
                        .l()?;
                    if o.is_null() {
                        return Ok(None);
                    }
                    Ok(Some(env.convert_byte_array(JByteArray::from(o))?))
                })
                .map_err(|e| Error::new(ErrorKind::BrokenPipe, e))?
                .ok_or_else(|| Error::new(ErrorKind::BrokenPipe, "the Bluetooth link broke"))?;
            let n = got.len().min(buf.len());
            if let (Some(dst), Some(src)) = (buf.get_mut(..n), got.get(..n)) {
                dst.copy_from_slice(src);
            }
            Ok(n)
        }
    }

    impl Write for Stream {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            // in pieces Java's buffers handle well
            let piece = buf.get(..buf.len().min(64 * 1024)).unwrap_or(&[]);
            let ok = self
                .phone
                .with("Bluetooth couldn't send", |env, c| {
                    let cls = class(env, c, CLASS)?;
                    let a = env.byte_array_from_slice(piece)?;
                    env.call_static_method(&cls, "write", "([B)Z", &[JValue::Object(&a)])?
                        .z()
                })
                .unwrap_or(false);
            if ok {
                Ok(piece.len())
            } else {
                Err(Error::new(
                    ErrorKind::BrokenPipe,
                    "the Bluetooth link broke",
                ))
            }
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{connect, listen, ready, state, stop, Stream};
