//! The one shared layer that reaches the phone's system (`docs/PLENTY-CORE.md` §12, `docs/SHELL.md`). It holds no
//! logic and no words: it passes things through.
//!
//! So far: the phone's own key in the Android Keystore ([`android::KeystoreKey`]), the same key the Kotlin apps
//! make (`plenty-connect-<app>`), so a rewritten app keeps its key and its place on the server. The private half
//! never leaves the Keystore: Rust only ever sees the public half and signatures.

/// Links handed in by other apps: refused when they point into the app's own storage or providers.
pub mod inbound;

/// This phone's address on the Wi-Fi.
pub mod net;

/// The crash note: what went wrong, kept on the phone and offered once.
pub mod crash;

/// Widgets, the tile and shortcuts (the view and opening place are plain Rust; the bridge is Android's).
pub mod widget;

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

/// The phone's time zone.
#[cfg(target_os = "android")]
pub mod zone;

/// Android's own date and time pickers.
#[cfg(target_os = "android")]
pub mod pickers;

/// Background work through WorkManager.
#[cfg(target_os = "android")]
pub mod background;

/// Secrets sealed by the Keystore (the backup password).
#[cfg(target_os = "android")]
pub mod secret;

/// App lock's fingerprint: Android's own prompt.
#[cfg(target_os = "android")]
pub mod biometric;

/// The Keystore alias an app's Plenty Connect key has (the Kotlin `ConnectKeys("plenty-connect-$app")`).
///
/// ```
/// assert_eq!(plenty_shell::key_alias("notes"), "plenty-connect-notes");
/// ```
pub fn key_alias(app: &str) -> String {
    format!("plenty-connect-{app}")
}

/// What an app that doesn't need a hook gives [`app_hooks!`].
#[cfg(target_os = "android")]
pub mod defaults {
    use crate::phone::Phone;
    use plenty_sync::family::Door;

    /// No background jobs: every job is done.
    pub fn background(_job: &str, _phone: &Phone) -> bool {
        true
    }

    /// No family door: other Plenty apps get no answer, as from an app without Plenty Connect.
    pub fn door(_phone: &Phone) -> Option<Box<dyn Door + '_>> {
        None
    }

    /// No notification buttons.
    pub fn notification(_action: &str, _note: i32, _phone: &Phone) {}
}

/// The three functions the shell calls in the app, under the names and with exactly the signatures it expects (the
/// "generated stub", docs/SHELL.md): the app's background jobs, its family door, and its notification buttons. Use
/// [`defaults`] for what an app doesn't need. These are the app's only exported functions, a reviewed exception to
/// "no unsafe": an app sets `unsafe_code = "deny"` (not "forbid"), as plenty-shell does.
///
/// ```ignore
/// plenty_shell::app_hooks! {
///     background: jobs::run,
///     door: connect::door,
///     notification: plenty_shell::defaults::notification,
///     widget: widget::view, // optional: apps with a home-screen widget
/// }
/// ```
#[macro_export]
macro_rules! app_hooks {
    (background: $background:path, door: $door:path, notification: $notification:path $(,)?) => {
        $crate::app_hooks! {
            background: $background,
            door: $door,
            notification: $notification,
            widget: $crate::widget::none,
        }
    };
    (background: $background:path, door: $door:path, notification: $notification:path, widget: $widget:path $(,)?) => {
        /// The app's home-screen widget (plenty-shell's `PlentyWidget` calls this): its view for widget `widget`,
        /// after a tap on key `tap`.
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_widget(
            widget: i32,
            tap: Option<&str>,
            phone: &$crate::phone::Phone,
        ) -> Option<$crate::widget::WidgetView> {
            $widget(widget, tap, phone)
        }

        /// The app's background jobs (plenty-shell's `PlentyWorker` calls this).
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_background_job(job: &str, phone: &$crate::phone::Phone) -> bool {
            $background(job, phone)
        }

        /// The app's family door (plenty-shell's `PlentyFamily` and `PlentyJoinOnce` call this).
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_family_door<'a>(
            phone: &'a $crate::phone::Phone,
        ) -> Option<Box<dyn $crate::family::Door + 'a>> {
            $door(phone)
        }

        /// The app's answer to a button on its notifications (plenty-shell's `PlentyNotice` calls this).
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_notification_action(action: &str, note: i32, phone: &$crate::phone::Phone) {
            $notification(action, note, phone)
        }
    };
}
