//! The privacy round's screen protections (docs/SHELL.md "Shield"; always on, docs/PRIVACY-ROUND.md):
//!
//! - **Hide while the screen is shared or recorded** (Android 15 and newer): [`sensitive`] while a sensitive screen
//!   is open (an ID card, a locked note, a password, a pairing code). While Android says the app's screen is being
//!   recorded or cast, the window is kept out of it; Hide from screenshots and `screen::secure_while` still count.
//! - **Tap protection** (Android 12 and newer): [`guard_taps`] while an important step is on screen (Delete for good,
//!   Allow, Pay, Join): other apps' overlays are hidden, so nothing can lie over a button and pass a tap through.
//! - **The private keyboard**: [`private_keyboard`] while a sensitive text box has the keyboard. It needs Slint's
//!   text box patched (`vendor/slint-private-keyboard.patch`, applied by `tools/slint-private-keyboard.sh`).
//!
//! ```
//! assert!(plenty_shell::shield::hidden(true, true));
//! assert!(!plenty_shell::shield::hidden(true, false));
//! assert!(!plenty_shell::shield::hidden(false, true));
//! ```

/// Whether the window is kept out of a recording: a sensitive screen is open while it's recorded or shared.
pub fn hidden(sensitive: bool, recording: bool) -> bool {
    sensitive && recording
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use crate::phone::{class, Phone};

    const SHIELD: &str = "org.plentysoftware.shell.PlentyShield";

    fn call(phone: &Phone, what: &str, method: &str, on: bool) -> Result<(), String> {
        phone.with_screen(what, |env, a| {
            let cls = class(env, a, SHIELD)?;
            env.call_static_method(
                &cls,
                method,
                "(Landroid/app/Activity;Z)V",
                &[JValue::Object(a), JValue::Bool(u8::from(on))],
            )?;
            Ok(())
        })
    }

    /// A sensitive screen opened (`true`) or closed (`false`).
    pub fn sensitive(phone: &Phone, on: bool) -> Result<(), String> {
        call(phone, "the screen couldn't be protected", "sensitive", on)
    }

    /// An important step is on screen (`true`): other apps' overlays are hidden until `false`.
    pub fn guard_taps(phone: &Phone, on: bool) -> Result<(), String> {
        call(phone, "taps couldn't be protected", "guardTaps", on)
    }

    /// A sensitive text box has the keyboard (`true`): the keyboard is asked not to learn what's typed.
    pub fn private_keyboard(phone: &Phone, on: bool) -> Result<(), String> {
        call(
            phone,
            "the keyboard couldn't be asked",
            "privateKeyboard",
            on,
        )
    }

    /// Whether Android says the app's screen is being recorded or shared now (always false before Android 15).
    pub fn recording(phone: &Phone) -> bool {
        phone
            .with("recording couldn't be checked", |env, c| {
                let cls = class(env, c, SHIELD)?;
                env.call_static_method(&cls, "recording", "()Z", &[])?.z()
            })
            .unwrap_or(false)
    }
}

#[cfg(target_os = "android")]
pub use android::{guard_taps, private_keyboard, recording, sensitive};
