//! The one shared layer that reaches the phone's system (`docs/PLENTY-CORE.md` §12, `docs/SHELL.md`). It holds no
//! logic and no words: it passes things through.
//!
//! So far: the phone's own key in the Android Keystore ([`android::KeystoreKey`]), the same key the Kotlin apps
//! make (`plenty-connect-<app>`), so a rewritten app keeps its key and its place on the server. The private half
//! never leaves the Keystore: Rust only ever sees the public half and signatures.

/// Links handed in by other apps: refused when they point into the app's own storage or providers.
pub mod inbound;

/// This phone's address on the Wi-Fi, and a link's preview card (fetched only when the person taps to load it).
pub mod net;

/// The crash note: what went wrong, kept on the phone and offered once.
pub mod crash;

/// Widgets, the tile and shortcuts (the view and opening place are plain Rust; the bridge is Android's).
pub mod widget;

/// Alarms: the plan of rings, set with Android's alarm clock and set again after a restart.
pub mod alarm;

/// Reminders: notifications at a time, with buttons, set again after a restart.
pub mod remind;

/// "Remind me every N, restarting on activity": how often, and when the next nudge is due (Plenty Core 0.34.7).
pub mod nudge;

/// A read-only table other Plenty apps read (To Do's "today" door).
pub mod table;

/// Beeps at planned times with a counting notification (the interval timer).
pub mod beeps;

/// Device-protected storage, readable before the first unlock, and whether the phone has been unlocked.
pub mod device;

/// Ringing: the sound on the alarm stream, the vibration and the screen over the lock screen.
pub mod ring;

/// Reading aloud with Android's text-to-speech.
pub mod speech;

/// The phone's sounds: Android's sound picker and a picked sound file.
pub mod sound;

/// Reading the phone's calendars.
pub mod calendar;

/// Android's calendar store both ways: phone accounts' calendars and an app's own read-only account (Calendar).
pub mod calstore;

/// The Plenty account: one local Android account the Plenty apps keep their contacts under (Plenty Core 0.34.9).
pub mod accounts;

/// Contacts' birthdays and anniversaries, read only (Calendar); and the permissions to read and write contacts
/// (Talk, whose contacts go through [`rows`]).
pub mod contacts;

/// Calls, the default phone and texting roles, and the Talk family's system events (Plenty Talk).
pub mod telecom;

/// Sending texts and picture messages (Plenty Talk).
pub mod texting;

/// Android's content stores row by row: contacts, the call log, texts (Plenty Talk).
pub mod rows;

/// Removing thousands of contacts, calls or texts at once, in chunks (Plenty Core 0.34.7).
pub mod bulk;

/// Calling the shell's static Java methods with plain arguments.
#[cfg(target_os = "android")]
pub(crate) mod jcall;

/// Calendar's reminder sounds: each calendar's channel on the chosen stream, Keep ringing, old channels tidied.
pub mod calnotify;

/// The screen: kept on, its brightness, over the lock screen; the screen saver.
pub mod screen;

/// Private notifications: plain words instead of names and details (the privacy round).
pub mod lockscreen;

/// Hiding sensitive screens while the screen is shared or recorded, tap protection, the private keyboard.
pub mod shield;

/// The privacy round in one call (Plenty Core 0.33.0): offline mode, a proxy or Tor, What this app sent, Is this app
/// genuine?, Share privately and plain file names, the same in every app.
pub mod privacy_round;

/// Is this app genuine?: the app's signing certificates' digests.
pub mod signer;

/// A private Wi-Fi link: Android's local-only hotspot (sending nearby without shared Wi-Fi).
pub mod hotspot;

/// Joining another phone's private Wi-Fi link from its QR code.
pub mod wifi_join;

/// Sending to a phone nearby over Bluetooth.
pub mod bluetooth;

/// The light sensor while a screen asks for it (Plants' light meter).
pub mod sensor;

/// The phone's own step counter (Health on Android 8 to 13): the count since the phone started, read from any thread.
pub mod steps;

/// Rough location, once, while the app is open (the choosing is plain Rust; the asking is Android's).
pub mod location;

/// Scanning any barcode with the camera: the scanner's answer, format and text.
pub mod scan;

/// The camera itself for a Rust app (Plenty Camera): the live picture under the screen, photos, video, the torch,
/// zoom, focus, Pro, frames for Rust, and what the phone can do (the shell's `android-camera` library).
pub mod camera;

/// The shared map (Plenty Refuel, Plenty Find): MapLibre Native under the screen, labelled pins, the person's dot
/// and the gestures handed on (the shell's `android-map` library).
pub mod map;

/// One SMB client for the family (Plenty Core 0.33.0: Plenty Files' and Plenty Music's network folders), SMB 2 and 3
/// through the shell's `android-smb` library.
pub mod smb;

/// PDF pages as pictures, through Android's own `PdfRenderer`.
pub mod pdf;

/// Printing a PDF through Android's print service (Plenty Notes).
pub mod print;

/// Launcher shortcuts with their own icons, and pinning one to the home screen.
pub mod shortcut;

/// Other apps (Plenty Core 0.33.0): opening one by its package, with its F-Droid page when it isn't installed (Plenty
/// Weather's Open Plenty Maps), and another Plenty app's answer to a pick-for-result (Plenty Clock and Plenty Music).
pub mod apps;

/// Handing a code's details to another app's screen: Wi-Fi, a contact, an event (Plenty Code Scanner).
pub mod handoff;
/// Health Connect: reading and writing health records on Android 9 and newer (Plenty Core branch `health-core`).
pub mod hconnect;
/// A long job with a progress notification and Stop (a foreground service), the work in the app's Rust.
pub mod job;
/// Listening in the background: a quiet foreground service that keeps the app alive while it holds Plenty Connect's
/// live channel open (Plenty Core branch `joey-core`, Little Joey's Need a hand?).
pub mod listen;
/// NFC stickers: reading the app's own sticker links, and writing one (Plenty Core branch `joey-core`).
pub mod nfc;
/// What's playing: Android's own media session, notification, Android Auto's browsing, audio focus, Bluetooth
/// devices and the media library (Plenty Core branch `music-core`).
pub mod playing;
/// The screen signals: unlocked, on and off, heard only while asked (Plenty Core branch `find-core`, Plenty Find).
pub mod presence;
/// Location all the time: the location foreground service, fixes at a rate, significant motion, the accelerometer
/// and proximity alerts (Plenty Core branch `find-core`, Plenty Find).
pub mod tracking;

/// The phone's storage for a file manager: All files access, the storage places, the media index, opening and
/// sharing any file (Plenty Files).
pub mod storage;

/// Photos and videos through Android's media index: the list, thumbnails, pictures decoded by the phone, saving,
/// the wallpaper and a video player (Plenty Gallery).
pub mod media;

/// Answering another app that asked for files (choose one or more, make one, a ringtone): what it asked, and
/// handing files back (Plenty Files, Plenty Gallery).
pub mod reply;

/// Recording and playing: the microphone (the recording service's `AudioRecord`), the speaker (AAudio), the events
/// that pause them, Android's effects, the microphone list.
pub mod audio;

/// Web pages in Android's own browser: one out of sight for reading (a shop that turns plain requests away), and one
/// on screen with the app's one button (Plenty Core branch `pricetracker-core`, Plenty Price Tracker).
pub mod webpage;

/// The phone's own AAC and AMR-WB encoders and MP4 writer, and its decoders, through the NDK.
pub mod codec;

/// A voice message to send in a text: the microphone into the phone's own AMR-WB or AAC encoder, cut off at the
/// carrier's picture-message limit (Plenty Core 0.35.1, C-T1).
pub mod voice_message;

/// What the shell needs from Android, in Rust, through JNI.
#[cfg(target_os = "android")]
pub mod android;

/// The phone: Android's Java machine and the app's context.
#[cfg(target_os = "android")]
pub mod phone;

/// Notifications.
#[cfg(target_os = "android")]
pub mod notify;

/// Message notices' conversations: the sender as a person, the lines and the shortcut (plain Rust; shown by
/// [`notify::show_message`] on Android).
pub mod conversation;

/// Permissions: one at a time, each to its own switch, and back to the app (the choosing is plain Rust; the asking is
/// Android's).
pub mod permission;

/// Files: pickers, reading and writing, a picked folder, the share sheet.
#[cfg(target_os = "android")]
pub mod files;

/// The family door: answering and asking the other Plenty apps.
#[cfg(target_os = "android")]
pub mod family;

/// Join Plenty Connect on Android (Plenty Core 0.33.0): the one join flow's phone side, what's joined here, the
/// camera, the scanner, the clipboard.
#[cfg(target_os = "android")]
pub mod join;

/// The phone's time zone.
#[cfg(target_os = "android")]
pub mod zone;

/// Android's own date and time pickers.
#[cfg(target_os = "android")]
pub mod pickers;

/// Background work through WorkManager.
#[cfg(target_os = "android")]
pub mod background;

/// The round on Android: the app's data registered once, the 15-minute repeat, Sync now on a thread.
#[cfg(target_os = "android")]
pub mod sync_job;

/// Instant sync on Android: UnifiedPush's endpoint and pings (Plenty Core 0.35.0, C1).
#[cfg(target_os = "android")]
pub mod push;

/// Secrets sealed by the Keystore (the backup password).
#[cfg(target_os = "android")]
pub mod secret;

/// Finding your other phone on the Wi-Fi for Other ways to sync.
#[cfg(target_os = "android")]
pub mod nearby;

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

    /// No alarms: alarm, ringing and speech events go nowhere.
    pub fn alarm(_event: &crate::alarm::Event, _phone: &Phone) {}
}

/// The functions the shell calls in the app, under the names and with exactly the signatures it expects (the
/// "generated stub", docs/SHELL.md): the app's background jobs, its family door, its notification buttons, and,
/// optionally, its home-screen widget, its alarm events (firings, ringing buttons, volume keys, flips, shakes,
/// restarts and speech: [`alarm::Event`]), its reminder events ([`remind::Event`], Plenty Core 0.12.0) and the table
/// it shares with other Plenty apps ([`table::Table`], 0.12.0) and its media events ([`playing::Event`], `music-core`). Use [`defaults`] for what an app doesn't need;
/// `widget`, `alarm`, `reminder` and `table` may be left out, in that order when given. These are the app's only
/// exported functions, a reviewed exception to "no unsafe": an app sets `unsafe_code = "deny"` (not "forbid"), as
/// plenty-shell does.
///
/// ```ignore
/// plenty_shell::app_hooks! {
///     background: jobs::run,
///     door: plenty_shell::family::core_door, // Core's door (0.34.0); every syncing app passes this
///     notification: notes::button,
///     widget: widget::view,       // optional: apps with a home-screen widget
///     alarm: alarms::event,       // optional: apps that ring (Clock)
///     reminder: remind::event,    // optional: apps with reminders (To Do)
///     table: today::table,        // optional: a table other Plenty apps read (To Do's today door)
///     sync: data::sync_app,       // apps that sync (0.34.0): fn(&Phone) -> Option<Arc<dyn SyncApp>>
/// }
/// ```
#[macro_export]
macro_rules! app_hooks {
    (background: $background:path, door: $door:path, notification: $notification:path
        $(, widget: $widget:path)? $(, alarm: $alarm:path)? $(, reminder: $reminder:path)?
        $(, table: $table:path)? $(, media: $media:path)? $(, telecom: $telecom:path)?
        $(, sync: $sync:path)? $(,)?) => {
        $crate::app_hooks!(@all $background, $door, $notification,
            [$($widget)?], [$($alarm)?], [$($reminder)?], [$($table)?], [$($media)?], [$($telecom)?], [$($sync)?]);
    };
    (@or [] $default:path) => { $default };
    (@or [$given:path] $default:path) => { $given };
    (@all $background:path, $door:path, $notification:path, $widget:tt, $alarm:tt, $reminder:tt, $table:tt, $media:tt,
        $telecom:tt, $sync:tt) => {
        /// The app's data for Core's round (plenty-shell's `sync_job` calls this when the screen didn't register
        /// it: a background job, another app asking through the door). Apps that don't sync answer nothing.
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_sync_app(
            phone: &$crate::phone::Phone,
        ) -> Option<std::sync::Arc<dyn $crate::sync_job::SyncApp>> {
            let hook = $crate::app_hooks!(@or $sync $crate::sync_job::none);
            hook(phone)
        }

        /// The Talk family's system events (plenty-shell's `PlentyTelecom` calls this): calls, screening, texts
        /// arriving, roles, the family's private contacts. Apps without calls or texts answer nothing.
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_telecom_event(
            event: &$crate::telecom::Event,
            phone: &$crate::phone::Phone,
        ) -> Option<String> {
            let hook = $crate::app_hooks!(@or $telecom $crate::telecom::none);
            hook(event, phone)
        }

        /// The app's media events (plenty-shell's `PlentyPlaying` calls this): buttons, Android Auto's browsing and
        /// searches (answered with a list), audio focus, headphones unplugged, Bluetooth devices.
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_media_event(event: &$crate::playing::Event, phone: &$crate::phone::Phone) -> Option<String> {
            let hook = $crate::app_hooks!(@or $media $crate::playing::none);
            hook(event, phone)
        }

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
            let hook = $crate::app_hooks!(@or $widget $crate::widget::none);
            hook(widget, tap, phone)
        }

        /// The app's alarm, ringing and speech events (plenty-shell's `PlentyAlarm`, `PlentyRing`,
        /// `PlentyRingScreen` and `PlentySpeak` call this).
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_alarm_event(event: &$crate::alarm::Event, phone: &$crate::phone::Phone) {
            let hook = $crate::app_hooks!(@or $alarm $crate::alarm::none);
            hook(event, phone)
        }

        /// The app's reminder events (plenty-shell's `PlentyReminder` calls this).
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_reminder_event(event: &$crate::remind::Event, phone: &$crate::phone::Phone) {
            let hook = $crate::app_hooks!(@or $reminder $crate::remind::none);
            hook(event, phone)
        }

        /// The table the app shares with other Plenty apps (plenty-shell's `PlentyTable` calls this).
        #[cfg(target_os = "android")]
        #[allow(unsafe_code)]
        #[no_mangle]
        pub fn plenty_table(path: &str, phone: &$crate::phone::Phone) -> Option<$crate::table::Table> {
            let hook = $crate::app_hooks!(@or $table $crate::table::none);
            hook(path, phone)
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

// Every form apps use still matches (the hooks themselves are Android's, so on the computer this checks the macro).
#[cfg(test)]
mod hook_forms {
    mod three {
        crate::app_hooks! { background: a::b, door: a::c, notification: a::d }
    }
    mod widget {
        crate::app_hooks! { background: a::b, door: a::c, notification: a::d, widget: a::e, }
    }
    mod alarm {
        crate::app_hooks! { background: a::b, door: a::c, notification: a::d, alarm: a::f }
    }
    mod both {
        crate::app_hooks! { background: a::b, door: a::c, notification: a::d, widget: a::e, alarm: a::f, }
    }
    mod reminders {
        crate::app_hooks! { background: a::b, door: a::c, notification: a::d, reminder: a::g, table: a::h }
    }
    mod everything {
        crate::app_hooks! {
            background: a::b, door: a::c, notification: a::d, widget: a::e, alarm: a::f, reminder: a::g, table: a::h,
        }
    }
    mod table_only {
        crate::app_hooks! { background: a::b, door: a::c, notification: a::d, table: a::h }
    }
    mod media {
        crate::app_hooks! { background: a::b, door: a::c, notification: a::d, widget: a::e, media: a::m }
    }
    mod telecom {
        crate::app_hooks! {
            background: a::b, door: a::c, notification: a::d, reminder: a::g, telecom: a::t,
        }
    }
    mod sync {
        crate::app_hooks! {
            background: a::b, door: crate::family::core_door, notification: a::d, widget: a::e, sync: a::s,
        }
    }
}
