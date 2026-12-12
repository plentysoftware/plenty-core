//! The one shared layer that reaches the phone's system (`docs/PLENTY-CORE.md` §12, `docs/SHELL.md`). It holds no
//! logic and no words: it passes things through.
//!
//! So far: the phone's own key in the Android Keystore ([`android::KeystoreKey`]), the same key the Kotlin apps
//! make (`plenty-connect-<app>`), so a rewritten app keeps its key and its place on the server. The private half
//! never leaves the Keystore: Rust only ever sees the public half and signatures.

/// What the shell needs from Android, in Rust, through JNI.
#[cfg(target_os = "android")]
pub mod android;

/// The phone: Android's Java machine and the app's context.
#[cfg(target_os = "android")]
pub mod phone;

/// Notifications.
#[cfg(target_os = "android")]
pub mod notify;

/// Permissions: having and asking.
#[cfg(target_os = "android")]
pub mod permission;

/// Files: pickers, reading and writing, a picked folder, the share sheet.
#[cfg(target_os = "android")]
pub mod files;

/// The family door: answering and asking the other Plenty apps.
#[cfg(target_os = "android")]
pub mod family;

/// Background work through WorkManager.
#[cfg(target_os = "android")]
pub mod background;

/// The Keystore alias an app's Plenty Connect key has (the Kotlin `ConnectKeys("plenty-connect-$app")`).
///
/// ```
/// assert_eq!(plenty_shell::key_alias("notes"), "plenty-connect-notes");
/// ```
pub fn key_alias(app: &str) -> String {
    format!("plenty-connect-{app}")
}
