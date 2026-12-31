# plenty-shell: every call to the phone's system, and why it can't be plain Rust

_Guide §12. The shell holds no logic and no words; it passes things through. Each entry here says what it reaches and why, and every `unsafe` block in `crates/plenty-shell` is listed with its review._

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `phone::Phone` | The Java machine and the app's context (and its screen while open), which every call below goes through. Made from the open app, or by the shell for background work. Classes of the app's own (androidx, the shell's) load through its class loader, since a native thread only sees Android's | Every call needs a context |
| `background::schedule`, `PlentyWorker` | WorkManager: a job by name, once or every so often, on a network if asked. The shell's one Java class `PlentyWorker` (in `crates/plenty-shell/android`) is what WorkManager starts; it loads the app's library and calls `background` in Rust, which runs the app's `plenty_background_job(job, &Phone)`. R8 keep rules for the WorkManager classes Rust calls (and Room's database) are in `android/consumer-rules.pro` | Android only runs background work through a class it starts itself |
| `notify` | Channels, show (a tap opens the app; the icon is the app's `plenty_notification` drawable, else its icon), cancel, allowed; up to three buttons, each coming back through the shell's receiver `PlentyNotice` to the app's `plenty_notification_action`. Android's own `Notification.Builder`, which R8 never renames | Shown from a background job with the app closed |
| `permission` | `has`, and `ask` (Android's own question over the app; the app checks again after). The app's manifest must declare each one, or Android ignores the ask | |
| `files` | `pick` (a file to open, a file to make, a folder kept across restarts, a QR code through the camera with the Kotlin's scanner and options: zxing-android-embedded 4.3.0) through the shell's small activity `PlentyPick`, as NativeActivity can't receive an answer; `read`/`write` a picked file; `TreeFolder`, a picked folder as the folder sync's `Folder` (Android's own `DocumentsContract`); `share_text`, and `shared_file` + `share_file` (a file through the shell's `PlentyFiles`, androidx's FileProvider at the Kotlin's `<package>.plentyfiles` address and `cache/plenty` folder; files there go after a day, as the Kotlin's) | Android's pickers answer only an activity |
| `files::open_link`, `can_open` | Opens a link in the app that takes it (an email address goes to an email app, as Send feedback needs; a web page to the browser), or asks whether one would without opening it; the manifest lists both kinds under `<queries>` | Opening another app is Android's |
| `Phone::log` | A line in the phone's log, tagged `plenty`: ids and counts only (rule 7) | |
| `inbound` | Links handed in by other apps (the Kotlin `PlentyInbound`): `allowed` refuses `file://` into the app's own storage (as written, with `..` worked out, and with links followed) and `content://` to its own providers (one Android can't place is refused); `allowed_path` for a path in an extra. The path rules are plain Rust, tested on the computer | Placing a provider asks Android |
| `net::local_address` | This phone's Wi-Fi address (the Kotlin `PlentyLan.localAddress`: Wi-Fi first, then the hotspot; private IPv4 only), through Java's `NetworkInterface`; the choice is plain Rust (`net::pick`), tested on the computer | Listing network interfaces needs a system call; Java's is reviewed already |
| `zone::PhoneZone` | The phone's time zone (name, and offset at any moment, summer time included) from Java's `TimeZone`, for the calendar bridge's all-day days | Rust has no time-zone database; Android's is the person's |
| `crash` | The crash note (the Kotlin `PlentyCrashNote`): a panic hook writes what went wrong to `plenty_crash.txt` in the app's folder (the Kotlin's layout: the app, Android and the phone, when, the thread, the message and where); `take` hands it over once next time; `copy_details` puts it on the clipboard kept out of its preview. The rules are plain Rust, tested on the computer | Android's version, the phone's model and the clipboard are Android's |
| `pickers` | Android's own date and time pickers, as the Kotlin apps use them, through the shell's helper `PlentyPickers` (which shows them on the screen's thread and hands the answer, or nothing, to Rust) | Android's dialogs need its Java listeners |
| `webpage` | `open`, `state`, `run`, `blank`: one web page out of sight in Android's WebView (scripts on, pictures, files, location and Safe Browsing reports off), kept on its own site, a script run on it and its answer handed back, for a shop that turns plain requests away (Price Tracker); `show`: a page on screen (`PlentyWebScreen`) with a bar in the app's colour and one pinned button that runs the app's script on the page and hands its answer back (Read the price with me). The waiting (bot checks, the page settling) is the app's, in Rust | A WebView is Android's own view, made and driven on its main thread |
| `join` | Join Plenty Connect's phone side (Plenty Core 0.33.0): `join::ShellJoin`, the `plenty_ui::join_start::Host` every app gives the one join flow. `joined_here` (another Plenty app, or the Plenty Connect app, joined on this phone, named by `family::app_label`), the camera permission, the scanner through `files::Pick::Qr`, the clipboard (`files::paste_text`), "Yes, use Plenty Connect" through the joined app's door (`code`) and the app's own join for a scanned or pasted link (`plenty_sync::link::JoinLink::read`). `PlentyPick` checks the camera before any scanner opens (`Code`, `Barcode`, `Qr`): no camera, or the camera refused, is answered straight back (`Qr`'s `nocamera` and `refused`; nothing for the other two), so zxing's "Barcode Scanner: Sorry, the Android camera encountered a problem" never shows; its own words are replaced too (`res/values/zxing_words.xml`) for a camera that fails while open | Android's permission question and the scanner answer only an activity |
| `family` | The family door at the Kotlin's address (`content://<package>.plentyconnect`), through the shell's provider `PlentyFamily`: Rust checks the caller (its package against its uid; the same key, or Restock's pinned certificate), then the app's `plenty_family_door` answers by `plenty_sync::family`'s rules, the Kotlin's word for word. `ask` and `others` for asking the other apps. Join once the older way (Plenty Connect 0.2's `JOIN_ONCE`) through the small activity `PlentyJoinOnce`, behind the signature-only `FAMILY` permission, which the shell declares with `SHARE_PAIR` as every Plenty app does (a sample signed with another key must remove both, or Android won't install it beside the real apps). The manifest lists the Plenty packages under `<queries>` (Android 11 hides other apps) | Android only lets apps ask each other through a class it starts itself. Welcome back: `joined_here` finds another Plenty app (or the Plenty Connect app) on this phone that's already joined, and the first open then asks "Use Plenty Connect?" first (one tap joins as the same person and syncs everything down; "No, set it up another way" goes on to a backup or the QR code), as the Kotlin `PlentyWelcome`. The sample, signed with another key, can't ask the real apps, so it always shows the QR code. Pair once for the whole phone (the Kotlin `PairFamily`): the shell's provider `PlentyPair` at `<package>.plentypair` behind `SHARE_PAIR`, answering from the app's door (`Door::pairings`, `Door::unpair`); `pair_offers`, `pair_used_by`, `unpair_everywhere` | Android only lets apps ask each other through a class it starts itself |
| `widget` | Home-screen widgets: the shell's `PlentyWidget` (an `AppWidgetProvider`) draws the app's own layout from what Rust's `plenty_widget` hook answers (`WidgetView`: texts, spoken words, colours, keys that come back to Rust, buttons that open the app at a place), on every draw and every tap. The Quick Settings tile: `PlentyTile` opens the app (at the manifest's `org.plentysoftware.tile_open` place). Shortcuts: `set_shortcuts` from code (as the Kotlin apps), each opening the app at a place, re-set with the old ids so pinned ones are updated. `opened_at` tells the app where it was asked to open, also under the old app's extra name. `opened_link` gives the link the app was opened with (an intent filter's `<data>`, such as Plenty Connect's `plentyconnect://join?…`), only when its scheme is the one the app asks for. A rewritten app keeps the Kotlin's class names for its widget, tile and main activity (one-line stubs and an `activity-alias`), or Android drops what people placed. Each app declares the receiver, service and shortcuts in its manifest, with its layout and widget info | Android draws widgets only from layouts through a receiver, runs tiles only as a `TileService`, and reads shortcuts only from a manifest resource |
| `files::copy_text`, `files::paste_text`, `files::tick`, `files::beep` | Copy and Paste with Android's clipboard (a tool's answer, a pasted sum), the small tap a key gives (`VibrationEffect.EFFECT_TICK`; the app declares `VIBRATE`), and a short beep for a code read (`ToneGenerator`'s `TONE_PROP_BEEP` on the notification volume, so silent stays silent) | The clipboard and the vibrator are Android services reached only through Java |
| `files::watch_screenshots`, `files::screenshot_tried`, `files::can_notice_screenshots` | Whether someone tried a screenshot (Android 14 and newer: `Activity.registerScreenCaptureCallback`, through `PlentyScreen`; the manifest declares `DETECT_SCREEN_CAPTURE`), so the app can ask once whether to allow them (0.11.0) | The callback is a Java interface Android calls on the screen's thread |
| `files::open_system`, `files::secure_screen` | One of Android's own settings pages (Accessibility, this app's notifications, its details); Hide from screenshots (`FLAG_SECURE`, set on the screen's own thread by the tiny `PlentyScreen` class) | Android's settings pages open only by an intent; window flags only from the screen's thread |
| `phone::package` | The app's package name, which Move's offers carry as the Kotlin's do (0.10.3) | The app's context is Java's |
| `phone::country` | The phone's region from its language setting (`Locale.getDefault().getCountry()`), two capital letters, for Format's defaults (0.10.3) | Android's locale is Java's |
| `biometric::ask` | Android's own fingerprint prompt (`BiometricPrompt`, Android 9 and newer) for App lock, through the shell's helper `PlentyBiometric`; one answer: recognised, cancelled, or none set up (0.10.3) | Android's prompt, reached only through Java |
| `secret` | The backup password (and, with `Sealed`, any secret in the same format: Clock's Home Assistant token), sealed by a Keystore AES key that never leaves the Keystore and kept in the app's own preferences, exactly as the Kotlin `PlentyBackupLock` keeps it (alias and file `plenty_backup_password` in `plenty_backup_lock`; 12-byte IV then AES-GCM), so a password set by an old app carries over; through the shell's helper `PlentySecret` (0.10.3) | The Keystore is Android's, reached only through Java |
| `alarm` | Alarms (the `clock-shell` branch, for Plenty Clock): `plan` (every ring at once), `set`, `cancel`, `planned`, `exact_allowed`, `open_exact_page`, `next_shown`. Each `alarm::Ring` carries everything needed to ring it (its id and time, words, sound, fade, vibration waveform, "Stop ringing after", flip and shake, colours, channel, the place the status bar's alarm opens). The shell's receiver `PlentyAlarm` keeps the plan as `plenty_rings.json` in device-protected storage (the only writer, under one lock), sets each ring with `AlarmManager.setAlarmClock` (as close as Android allows when exact alarms aren't allowed), and when one fires starts the ringing first, takes it out of the plan, then hands `Event::Fired` to the app. On `LOCKED_BOOT_COMPLETED`, `BOOT_COMPLETED`, `TIME_SET`, `TIMEZONE_CHANGED`, `MY_PACKAGE_REPLACED` and a change to exact alarms it sets every ring again from the file alone (a ring up to 5 minutes late still rings; older ones are handed over as `Event::Missed` and dropped), then hands `Event::Reset`. Every event (fired, missed, reset, Stop, Snooze, timed out, volume key, flip, shake, speech done) goes to the app's optional `alarm` hook in `app_hooks!`. An intent from an older app with an `id` extra rings the planned ring with that id | Android only fires alarms and boot news to a receiver it starts itself, before the app's Rust has started and before the first unlock |
| `device` | Device-protected storage: `dir`, `read`, `write` (whole, through a new file), `remove`, `values`/`save_values` (a small `KeyValues` JSON file), `move_in` (from the usual folder, once unlocked), `unlocked` (`UserManager.isUserUnlocked`). Plain file names only (`plain_name`). Clock keeps its small settings and `alarms-locked.json` here | The device-protected context is Android's |
| `ring` | Ringing: `start` (ring now: a timer, a test), `stop`, `ringing` (the id ringing now), `full_screen_allowed`, `open_full_screen_page`. The shell's foreground service `PlentyRing` (system exempted, and media playback) plays on the alarm stream at the alarm volume (`USAGE_ALARM`: through Do Not Disturb, whatever the media volume), fading in from `fade_from` (never under 0.05, `Ring::volume_at`), looping; if the sound can't play: the phone's alarm sound, the default alarm and ringtone addresses, the phone's own alarm sound files (readable before the first unlock), then a beep from `ToneGenerator`. It vibrates the ring's waveform (`USAGE_ALARM`), holds a wake lock, watches flips and shakes (the Kotlin's thresholds), stops the sound and vibration only when "Stop ringing after" runs out, and shows a full-screen notification (with Snooze and Stop) that opens the shell's plain ringing screen `PlentyRingScreen` over the lock screen: the ring's title, the time, its line, Snooze and Stop, in its colours; volume keys go to the app, Back doesn't stop it. With `app_screen` (and unlocked since the start) the notification opens the app at `ringing` instead. Stop and Snooze stop the ringing before the app hears of them, so Stop always stops | Android only plays through a service it runs, and only shows a screen over the lock screen from a full-screen notification |
| `speech` | Reading aloud: `voices` (the phone's, waiting up to 5 s for the engine; on a thread of its own, never Android's main thread or the screen's thread, which Android's main thread waits for), `best_voice` (the Kotlin Clock's choice), `speak` (`Reading`: lines, voice, speed 0.5 to 2, pause, channel, title, Stop words), `stop`, `speaking`. The shell's foreground service `PlentySpeak` (media playback) with a "Stop reading" notification; `Event::SpeechDone` when it ends | Text-to-speech is an Android service reached through Java listeners |
| `sound` | `pick_sound` (Android's sound picker: alarm, notification or ringtone sounds, the phone's default offered, silence not) and `pick_sound_file` (an audio file, kept readable after a restart), each giving the address and title, through `PlentyPick`; `title`; `default_alarm` | Android's pickers answer only an activity |
| `calendar` | Reading the phone's calendars, read-only, with `READ_CALENDAR` (`allowed`, `ask`): `calendars`, `events` (between two times, one calendar or every shown one, declined ones left out), `next` (two weeks ahead: the next timed event, else the next all-day one, as the Kotlin Clock), `days_with_events` (a holidays calendar's days), `today`. The shell's `PlentyCalendar` hands JSON; the choosing and the day maths are plain Rust, tested on the computer. Titles never go to the log | The calendar store is a content provider |
| `screen` | `keep_on`, `brightness` (the window's, 0.01 to 1, or the phone's), `over_lock` (show over the lock screen and turn it on), through `PlentyScreen`. The screen saver: the shell's `PlentyDream` opens the app at the manifest's `org.plentysoftware.dream_open` place (else `nightstand`) | Window settings change only on the screen's thread; Android runs a screen saver only as a `DreamService` |
| `notify::make_channel`, `channel_blocked`, `alarm_volume`, `battery_restricted`, `open_battery_page`, `open_channel_page` | A channel with all its settings (`Channel::ringing`: high, silent, still, through Do Not Disturb, public, as the Kotlin Clock's); whether a channel (or its group, or the app's notifications) is blocked; the alarm volume and its most; whether battery saving may hold the app back, and Android's question or list. `files::open_system` gains `channel:<id>`, `exact_alarms`, `full_screen`, `battery` and `dream` | |
| `notify::make_channel_with_sound`, `remind::QUIET` | A channel with its own sound (a sound's address, or "" for silent; Talk's sound for a person or a group, one channel per sound as 0.20.4). A reminder on the `QUIET` channel shows nothing: the app only hears it come due and does the work (Talk's scheduled texts) (branch `talk-core`) | |
| `bulk` | Thousands removed at once (Plenty Core 0.34.7): `remove_contacts`, `remove_calls`, `remove_texts` in chunks of 400 (`CHUNK`), each one `applyBatch` through `rows::batch`, `progress(done, of)` after each, `Removed { done, failed }` back; a failed chunk loses none of the rest (`in_chunks`). Call them off the screen's thread (`plenty_ui::bulk_glue!`'s `run_bulk`). |
| `remind` | Reminders (branch `todo-core`, for Plenty To Do; any app): a notification at a time, with up to three buttons. `plan` (the whole plan at once), `plan_kind` (one kind's reminders, by id prefix, the others kept; Plenty Core 0.34.7), `set`, `cancel`, `planned`, `exact_allowed`. Each reminder is delivered once for each time it's due (`PlentyOnce`: a repeat, as after a clock change, is dropped; Plenty Core 0.34.7). When a nudge every so often is due ("It's been a while") is `plenty_shell::nudge`, plain Rust with no shell call. Each `remind::Reminder` carries its id and time, the notification's number, title, line, channel, the place a tap opens and its buttons. The shell's receiver `PlentyReminder` keeps the plan as `plenty_reminders.json` in the app's own files (it holds the app's words, so not device-protected), sets each with `setExactAndAllowWhileIdle` (`setAndAllowWhileIdle` without "Alarms and reminders"), and when one comes due posts its notification from the plan first, takes it out, then hands `Event::Shown` to the app's optional `reminder` hook. A button goes through `PlentyNotice` to the app's notification hook, as every notification button does (To Do's Mark done: `done:<id>`). On `BOOT_COMPLETED`, `TIME_SET`, `TIMEZONE_CHANGED`, `MY_PACKAGE_REPLACED` and a change to exact alarms it sets them all again from the file alone: one that came due while the phone was off shows late (up to 12 hours, `Event::Late`), older ones go to the app as `Event::Missed`; then `Event::Reset`. An intent from the older app (its alarms point at the receiver's old name, kept by a stub) fires the planned reminder of its `id`, or goes to the app as `Event::Older` (To Do 0.20.4's Done button: `done`) | Android only fires alarms and boot news to a receiver it starts itself |
| `table` | A read-only table other Plenty apps read (To Do's today door for Clock's read-out): the shell's provider `PlentyTable`, declared by the app at the older app's address and behind its signature-only read permission, asks the app's optional `table` hook for a path's rows (`table::Table`: columns, then rows of words and whole numbers) and hands them over as Android's `MatrixCursor`. Queries only; with no read permission in the manifest it answers nothing; the type comes from the manifest's `org.plentysoftware.table_type` | Android only lets apps read each other's data through a provider it starts itself |
| `widget` (lists, 0.12.0 `todo-core`) | A widget with a scrolling list: `WidgetView::rows(list, row_layout, rows)` and `empty(list, view)`; each `WidgetRow` takes the same instructions as the widget (`text`, `spoken`, colours, and new for both: `image`, `tint`, `shown`, `crossed_out`); a row's `tap` comes back to Rust as the widget's tap, its `open` opens the app at a place. The shell's `PlentyWidgetRows` (a `RemoteViewsService`) hands Android the rows; Android lets a list's rows share one kind of tap, so each goes through the shell's tiny `PlentyWidgetTap`, which shows nothing and closes (as Tasks.org does). `widget::refresh_all` draws every widget of every kind again; `widget::provider_of` says which kind a widget is (a second kind is a one-line stub of `PlentyWidget`); `PlentyWidgetSetup`, named as the widget's configure activity, places it and opens the app at `widget_setup:<id>` (`widget::setting_up`) to pick its list | Android draws a list in a widget only through a service it binds itself |
| `alarm::plan_due`, `Due`, `Event::Due` | Quiet wake-ups (0.12.1, for Clock's upcoming notice, bedtime reminder, "Are you awake?" and fetching the weather early): nothing rings, the app's `alarm` hook gets `Event::Due { id }` at about the time, also with the app closed. `PlentyAlarm` keeps them in `plenty_due.json` (device-protected), sets each with `setExactAndAllowWhileIdle` (as close as Android allows without exact alarms) and sets them again after a restart; one up to 5 minutes late still comes, older ones are dropped | Android only wakes an app through a receiver it starts itself |
| `alarm::Ring::stop_opens` | With `app_screen` (and unlocked since the start), the ringing notification's Stop opens the app's ringing screen instead of stopping (Clock's "Prove you're awake"). Before the first unlock the plain screen shows and Stop always stops | |
| `notify::Notice`, `show_notice` | A notification with more to it (0.12.1): ongoing, a clock that counts down or up by itself (`setUsesChronometer`), a tap opening the app at a place, going by itself after a while, full screen (over the lock screen), silent; up to three buttons as `Note`'s. `show` is `show_notice` with a plain `Note` | |
| `widget::opened_stream` | A file another app shared to this one (`ACTION_SEND` with `EXTRA_STREAM`): its address and type, read with `rows::read` while the screen is open (Plenty Talk's picture shared to a new text) (branch `talk-core`) | |
| `notify::show_with_reply`, `Reply` | A `Notice` whose first button is Reply: the words are typed (or a ready answer tapped) in the notification itself (Android's `RemoteInput`, with up to five `choices`), and come back to `plenty_notification_action` as `<id>\n<the words>`; the app then shows the notification again or takes it away (Plenty Talk's texts, as 0.20.4) (branch `talk-core`) | |
| `notify::show_progress` | A `Notice` with a progress bar, done of total (0 for a bar that only moves), for Plenty Music's downloads ("Downloading 12 of 40") | |
| `beeps::start`, `stop` | Beeps at planned times (0.12.1, Clock's interval timer): the shell's foreground service `PlentyBeeps` (system exempted, else media playback; the app declares it) holds a wake lock, beeps each step's beeps on the alarm stream (`ToneGenerator`) when its time comes, shows a notification counting down to the step's end with Stop, and hands `Event::BeepsEnded { stopped }` to the `alarm` hook at the end | Only a foreground service keeps time with the screen off |
| `widget::refresh`, `widget::set_tile`, `widget::provider_of`, `WidgetView::zone`, `WidgetView::shown` | Draws an app's placed widgets again after a change (`PlentyWidget.refresh` for its widget class), and the Quick Settings tile's line under its name (kept in device-protected storage, shown each time the tile is pulled down, Android 10 and newer); which widget class a placed widget is (an app with two kinds); a `TextClock`'s time zone (a world clock) and hiding a view (0.12.1) | |
| `widget::request_tile_named(phone, tile, label, then)` | Asks Android to add one of the app's Quick Settings tiles by its class (Plenty Core 0.35.3, an app with two: Talk's New text tile): `PlentyTile.requestAdd(activity, tile, label, request)` finds it among the app's own services (the full name, `.Name` or `Name`) and takes it only if it's a `PlentyTile`; else "failed". `request_tile` stays the app's first tile | `StatusBarManager.requestAddTileService` needs the tile's component |
| `family::read_shared` | Another Plenty app's read-only shared list (`content://org.plentysoftware.…`, behind `SHARE_TODAY`): Plenty Weather's today and Plenty To Do's due to-dos for Clock's read-out, each row as (column, words). None when the app isn't there or is signed with another key (0.12.1) | A content provider is reached only through Java |
| `nearby::Wifi`, `PlentyNsd` | Other ways to sync's `Nearby` (0.12.x, `core-0120-clock4`): this phone's Wi-Fi address, and Android's network service discovery (`_plentysync._tcp.`, the Kotlin `PhoneSync`'s names and type): listening under the pair's names while a round runs (with the Wi-Fi's multicast lock; the app declares `CHANGE_WIFI_MULTICAST_STATE` and `ACCESS_WIFI_STATE`, as the Kotlin apps did), and looking for the paired phones' names, resolved one at a time. The names, the round and the pairing are plain Rust (`plenty_sync::phone::runner`), tested on the computer | Discovery is an Android service with Java listeners |
| `secret::KeystoreSealer` | Other ways to sync's pairs, folder password and keys, sealed with the Keystore key `plenty_sync_keys` (12-byte IV then AES-GCM), exactly as the Kotlin `SyncStore` sealed its files, so a Kotlin app's pairings carry over; through `PlentySecret.sealBytes`/`openBytes` | The Keystore is Android's |
| `phone::first_day` | The first day of the week from the phone's own calendar (`Calendar.getInstance(locale).getFirstDayOfWeek()`) for the phone's language and region, or a chosen region, as the Kotlin read it (Australia starts on Monday on the phone; the region table, made on a computer, says Sunday) | Android's calendar data is Java's |
| `notify::step_alarm_volume` | The alarm volume one step up or down with Android's volume bar (Clock's Volume buttons: "Change the volume") | |
| `PlentyActivity` | The app's main screen: Android's `NativeActivity` plus two things: while the ring service rings the volume keys go to the app's `alarm` hook as `Event::VolumeKey` (as on the plain ringing screen), so an app's own ringing screen honours its Volume buttons setting; otherwise they're Android's. It also keeps a new intent handed to the open (single-task) screen as its intent and notes it for Rust (`widget::took_new_intent`), so something shared to an open app isn't lost. An app names it in place of `android.app.NativeActivity` (an `activity-alias` keeps the old name) | NativeActivity hands keys Rust doesn't take to Android, which changes the volume |
| `PlentyStart` | Gets the screen's start ready (Plenty Core 0.35.3). A provider that serves nothing (not exported, made first with `initOrder`): it starts a thread that finds the app's Rust library (`org.plentysoftware.rust_lib`) inside the APK, so the class loader has read the APK's list of files before `NativeActivity.onCreate` looks for the same library, and the screen's thread doesn't read the APK (StrictMode's ten disk reads in Plenty Connect's debug build). It comes with the shell's manifest; an app adds nothing | Android makes providers before the screen; Rust isn't loaded yet |
| `PlentyRinging`, `telecom::ringing_moves(phone, face_down, pocket)`, `speech::speak_over_ring(phone, reading)` | Only while a call rings (Plenty Core 0.35.3, Talk's T14 and T15; `PlentyInCall` says which call rings at every change, and once none does the sensors are let go, the ring's volume goes back and the reading stops). Face down: the accelerometer, face up then face down for most of a second, silences the ring (`act` `silence`). Pocket: the proximity sensor covered for a second while the phone isn't lying face down raises `STREAM_RING` to the top, only in normal ringer mode and above 0, and puts it back unless the person changed it. Reading over the ring: text-to-speech with `USAGE_NOTIFICATION_RINGTONE`, no foreground service and no notification (the in-call service keeps the app alive while it rings), ducking focus asked for (a ringing call may keep the sound: then it reads over the ring), "spoken" when done | Sensors, the ring's volume, audio focus and text-to-speech are Android's |
| `PlentyOpen` | Opens the app's screen afresh at a place, for an entry Android starts by name while the app may already be open (the main screen is singleTask and never hears a second intent): Android's app-settings button (To Do's `activities.SettingsEntry`) and a `plentyconnect://join` link (`org.plentysoftware.connect.ConnectJoinActivity`). The app declares a one-line stub under the old name with `Theme.NoDisplay` and the meta-data `org.plentysoftware.open_place`; the link is passed on as the data, so `opened_link` reads it (0.12.x, `todo-core3`) | Android starts activities only by class |
| `widget::opened_action`, `SETTINGS_ACTION` | The action of the intent that opened the app's screen: `android.intent.action.APPLICATION_PREFERENCES` when Android's app-settings button opened it through the app's settings alias (To Do's `activities.SettingsEntry`), so the app opens its Settings (0.12.x, `todo-core3`) | The intent is Android's |
| `android::KeystoreKey` | The Android Keystore, through JNI: make a P-256 signing key (`plenty-connect-<app>`, the same alias the Kotlin `ConnectKeys` uses), give its public half, sign, forget | The private key must never leave the Keystore (rule 5); only the Keystore can make and use it. Same alias, so a rewritten app keeps its key (rule 12) |

## Reviewed `unsafe`

| Where | What | Why it's safe |
|---|---|---|
| `android.rs`, `KeystoreKey::new` | `JavaVM::from_raw(app.vm_as_ptr())` | android-activity gives the process's `JavaVM` pointer, valid for the whole process; `from_raw` only wraps it (it checks for null), and every use attaches the calling thread first |

| `phone.rs`, `Phone::from_app`, `with_screen` | `JavaVM::from_raw` and `JObject::from_raw(app.activity_as_ptr())` | The process's JavaVM, as above; the activity is android-activity's global reference, asked for afresh each time (a screen can close and be replaced while the app runs; a kept one made Android refuse a picker), only read (a `JObject` has no drop) |
| `files.rs`, `open` | `File::from_raw_fd(ParcelFileDescriptor.detachFd())` | `detachFd` hands the open descriptor over and nothing else keeps or closes it; the `File` owns it and closes it once |
| `files.rs`, `Java_org_plentysoftware_shell_PlentyPick_picked` | `#[no_mangle]` entry | The name JNI looks for; it only reads what JNI hands it |
| `family.rs`, `Java_org_plentysoftware_shell_PlentyFamily_answer` | `#[no_mangle]` entry, and calling the app's `plenty_family_door` | The name JNI looks for; it only reads what JNI hands it; the app's stub defines the door with exactly this signature |
| `family.rs`, `Java_org_plentysoftware_shell_PlentyJoinOnce_join` | `#[no_mangle]` entry, and calling the app's `plenty_family_door` | As above |
| `family.rs`, `Java_org_plentysoftware_shell_PlentyPair_answer` | `#[no_mangle]` entry, and calling the app's `plenty_family_door` | As above |
| `notify.rs`, `Java_org_plentysoftware_shell_PlentyNotice_action` | `#[no_mangle]` entry, and calling the app's `plenty_notification_action` | The name JNI looks for; it only reads what JNI hands it; the app's stub defines the handler with exactly this signature |
| `screen.rs`, `Java_org_plentysoftware_shell_PlentyAway_cameBack` | `#[no_mangle]` entry | The name JNI looks for; it only reads the number JNI hands it (Plenty Core 0.34.9) |
| `biometric.rs`, `Java_org_plentysoftware_shell_PlentyBiometric_answered` | `#[no_mangle]` entry | The name JNI looks for; it only reads the numbers JNI hands it |
| `pickers.rs`, `Java_org_plentysoftware_shell_PlentyPickers_datePicked`, `timePicked` | `#[no_mangle]` entries | The names JNI looks for; they only read the numbers JNI hands them |
| `webpage.rs`, `Java_org_plentysoftware_shell_PlentyWebScreen_used` | `#[no_mangle]` entry | The name JNI looks for; it only reads the request number and the answer JNI hands it |
| `alarm.rs`, `Java_org_plentysoftware_shell_PlentyAlarm_event` | `#[no_mangle]` entry, and calling the app's `plenty_alarm_event` | The name JNI looks for; it only reads the strings and number JNI hands it (an unknown kind is dropped); the app's stub defines the hook with exactly this signature (`app_hooks!` gives `alarm::none` when the app has no alarms) |
| `remind.rs`, `Java_org_plentysoftware_shell_PlentyReminder_event` | `#[no_mangle]` entry, and calling the app's `plenty_reminder_event` | The name JNI looks for; it only reads the strings and number JNI hands it (an unknown kind is dropped); the app's stub defines the hook with exactly this signature (`app_hooks!` gives `remind::none` when the app has no reminders) |
| `table.rs`, `Java_org_plentysoftware_shell_PlentyTable_rows` | `#[no_mangle]` entry, and calling the app's `plenty_table` | The name JNI looks for; it only reads the path JNI hands it; the app's stub defines the hook with exactly this signature (`table::none` when the app shares none) |
| `background.rs`, `Java_org_plentysoftware_shell_PlentyWorker_run` | `#[no_mangle]` entry, and calling the app's `plenty_background_job` | The name JNI looks for; it only reads what JNI hands it; the app's generated stub defines the job runner with exactly this signature |
| `sync_job.rs`, `app` | calling the app's `plenty_sync_app` | The app's stub (`app_hooks!`) defines the hook with exactly this signature (`sync_job::none` when the app doesn't sync); it only builds the app's data from the phone (Plenty Core 0.34.0) |
| `audio.rs`, `Java_org_plentysoftware_shell_PlentyRecorder_event`, `…_pcm` | `#[no_mangle]` entries | The names JNI looks for; `event` only reads the word JNI hands it (an unknown word is dropped); `pcm` copies at most the array's own length out of the array JNI hands it |
| `audio.rs`, `Output::write` (AAudio) | `AudioStream::write` with a pointer to the samples | The slice holds the number of whole frames passed, in the stream's own 16-bit format, only read, and outlives the call |
| `codec.rs`, `PlatformWriter` (AAC, AMR-WB) | `AMediaMuxer_new`, `_addTrack`, `_start`, `_writeSampleData`, `_stop`, `_delete`; `Send` for the writer | The file descriptor is open and kept in the writer for the muxer's life; the muxer pointer is checked for null, owned by the writer alone, stopped once and deleted once on drop; each written sample is the codec's own output buffer of exactly its size, before it's released |
| `codec.rs`, `decode` | `AMediaExtractor_new`, `_setDataSourceFd`, `_getTrackCount`, `_getTrackFormat`, `_selectTrack`, `_readSampleData`, `_getSampleTime`, `_advance`, `_delete`; `MediaFormat::from_ptr` | Made, used and deleted (by a guard) in one call, with a file that outlives it; a track format the extractor hands over is owned by the `MediaFormat` that deletes it; samples are read into the codec's input buffer up to its own length |

## Still to build (outline, 13 December 2026)

What the rest of the shell needs, and how it reaches the system. Rust over JNI wherever Android allows it; a Java class only where Android insists on one (a class it starts itself, named in the manifest).

| Piece | How | Java class? |
|---|---|---|
| Widgets, Quick Settings tiles | Layouts plus a data bridge; Rust says what they show | Yes, per widget kind |

Packaging: the Java classes go in one Android library (`crates/plenty-shell/android`), built once and shared; an app's repo holds only its manifest and its stub, `plenty_shell::app_hooks!` (its background jobs, family door and notification buttons, under the names the shell calls; `plenty_shell::defaults` for what it doesn't need). An app crate sets `unsafe_code = "deny"`, not "forbid", so the stub's three exports can be allowed. Testing: each piece in the sample app on the Pixel 9a, then the Standard's accessibility checks. Anything that needs a permission granted on the phone waits for Declan's click-test.


### Reviewed: `PlentyWidget.draw`

Only reads the widget id and the tapped key JNI hands it, makes the `Phone` from the context, and calls the app's `plenty_widget`, which `app_hooks!` defines with exactly this signature (an app with no widget gets `widget::none`). Returns an array of strings or null.

**Oldest Android:** 8.0 (API 26), the same as the Kotlin apps (0.10.2). `phone::sdk` gives the phone's version; calls newer than 26 are guarded: the key tap uses `EFFECT_TICK` from Android 10 and a 20 ms buzz before it; notifications count as allowed before Android 13 (no asking then).

**Which phone and which install (for Plenty Connect):** `phone::group` reads Android's ID for the signing key (`Settings.Secure.ANDROID_ID`) and hashes it as the Kotlin `Connect.group` does (`plenty_sync::identity::group_for`), so every Plenty app on a phone, Kotlin or Rust, shows as one device. `phone::install` keeps the install id in the no-backup folder under the Kotlin file name `plenty_connect_install`, so an app that replaces a Kotlin one keeps its install.

**Other apps' names and icons (for Plenty Connect's list of the Plenty apps on the phone):** `family::app_label`, `family::app_icon` and `family::app_version` (Plenty Core 0.34.1: the version code, so an icon drawn once is kept until the app updates) through the shell's `PlentyAppInfo` (Java: `PackageManager.getApplicationLabel`, the icon drawn to premultiplied RGBA pixels, and `getPackageInfo`'s version code), only for packages the manifest's `<queries>` lists. `Pick::JoinOnce` starts another app's join-once screen for a result, through `PlentyPick`.


## Alarms and ringing: what an app adds (the `clock-shell` branch)

Nothing here is in the shell's own manifest, so Calculator and the other apps gain no permission and no part they don't use. An app that rings (Clock) adds these to its manifest, and `alarm: <its handler>` to `app_hooks!`. The receiver, the ringing service and the plain ringing screen are direct-boot aware: they work before the first unlock, so the app's `alarm` hook must then keep to `device` storage (`device::unlocked` says when).

```xml
<uses-permission android:name="android.permission.USE_EXACT_ALARM" />
<uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" android:maxSdkVersion="32" />
<uses-permission android:name="android.permission.USE_FULL_SCREEN_INTENT" />
<uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
<uses-permission android:name="android.permission.FOREGROUND_SERVICE_SYSTEM_EXEMPTED" />
<uses-permission android:name="android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" />
<uses-permission android:name="android.permission.RECEIVE_BOOT_COMPLETED" />
<uses-permission android:name="android.permission.WAKE_LOCK" />
<uses-permission android:name="android.permission.VIBRATE" />
<!-- only for calendar reading -->
<uses-permission android:name="android.permission.READ_CALENDAR" />
<!-- only to ask to run unrestricted by battery saving -->
<uses-permission android:name="android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS" />
<queries>
    <!-- the phone's voices, for reading aloud -->
    <intent><action android:name="android.intent.action.TTS_SERVICE" /></intent>
</queries>
<application>
    <receiver android:name="org.plentysoftware.shell.PlentyAlarm" android:directBootAware="true" android:exported="false">
        <intent-filter>
            <action android:name="android.intent.action.LOCKED_BOOT_COMPLETED" />
            <action android:name="android.intent.action.BOOT_COMPLETED" />
            <action android:name="android.intent.action.MY_PACKAGE_REPLACED" />
            <action android:name="android.intent.action.TIME_SET" />
            <action android:name="android.intent.action.TIMEZONE_CHANGED" />
            <action android:name="android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED" />
        </intent-filter>
    </receiver>
    <service android:name="org.plentysoftware.shell.PlentyRing" android:directBootAware="true" android:exported="false"
        android:foregroundServiceType="systemExempted|mediaPlayback" />
    <activity android:name="org.plentysoftware.shell.PlentyRingScreen" android:directBootAware="true"
        android:exported="false" android:excludeFromRecents="true" android:launchMode="singleInstance"
        android:showWhenLocked="true" android:turnScreenOn="true" android:taskAffinity="${applicationId}.ringing"
        android:theme="@android:style/Theme.DeviceDefault.NoActionBar" />
    <service android:name="org.plentysoftware.shell.PlentySpeak" android:exported="false"
        android:foregroundServiceType="mediaPlayback" />
    <!-- only for beeps at planned times (an interval timer) -->
    <service android:name="org.plentysoftware.shell.PlentyBeeps" android:exported="false"
        android:foregroundServiceType="systemExempted|mediaPlayback" />
    <service android:name="org.plentysoftware.shell.PlentyDream" android:exported="true" android:label="@string/app_name"
        android:permission="android.permission.BIND_DREAM_SERVICE">
        <intent-filter>
            <action android:name="android.service.dreams.DreamService" />
            <category android:name="android.intent.category.DEFAULT" />
        </intent-filter>
        <meta-data android:name="org.plentysoftware.dream_open" android:value="nightstand" />
    </service>
</application>
```

**Kept names.** `PlentyAlarm`, `PlentyRing`, `PlentyRingScreen` and `PlentyDream` aren't final, and the shell finds whichever of the app's declared parts is one of them (`PlentyParts`), so a rewritten app that must keep an older name declares a one-line subclass instead: Clock's `org.plentysoftware.clock.AlarmReceiver` (alarms the Kotlin app set still point at it; their `id` extra rings the planned ring of that id, and a ring already ringing isn't started twice) and `org.plentysoftware.clock.NightstandDream` (the person's screen-saver choice points at it). Its channel ids stay the Kotlin's (`ringing`, `readout`, `missed` and the rest), made with `notify::make_channel`.

**Proved on the Pixel 9a (14 December 2026, the sample's `src/alarms.rs`, opened from adb with `--es plenty_open alarm:120` and the rest):** an alarm two minutes ahead rang with the app's process killed and the screen off, on time to the second: the screen turned on with `PlentyRingScreen` over the lock screen, the sound played on `USAGE_ALARM` and the vibration as an alarm; a volume key reached the app's hook, which stopped it. With Do Not Disturb on and the media volume at 0 it rang the same. After `adb reboot`, with the phone still locked (`RUNNING_LOCKED`), `PlentyAlarm` set the ring again on `LOCKED_BOOT_COMPLETED`, the app's hook ran and read device storage, and the ring rang on time over the lock screen; the phone's chosen alarm sound couldn't be read before the unlock, so the next sound in the list played (never silent). Stop on the screen stopped it.

## The phone kept for the process (0.12.0)

Android can start an app's screen again in the same process (closed from Recents while the process stays, or
`--activity-clear-task`), and `android_main` runs again with a new app handle. A phone made once and kept in a
`OnceLock` then talks to the closed screen: pickers, permissions, keep-on and brightness quietly do nothing. Use
`Phone::kept(&app)` at the top of `android_main`, every time it runs: it makes the phone the first time and gives it the
newest app handle after that. Found on the Pixel 9a with the sample, 14 December 2026.


## Reminders, list widgets and the table: what an app adds (0.12.0, branch `todo-core`)

Plenty To Do's pieces, general for any app. Nothing here is in the shell's own manifest, so Calculator, Plenty Connect
and Clock gain no permission or part. `app_hooks!` gains two optional hooks after `alarm`, in this order:
`reminder: <its handler>` (`remind::Event`) and `table: <its handler>` (`fn(&str, &Phone) -> Option<table::Table>`);
an app that leaves them out gets `remind::none` and `table::none`, and every form apps use today still matches.

```xml
<!-- reminders -->
<uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
<uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" />
<uses-permission android:name="android.permission.RECEIVE_BOOT_COMPLETED" />
<!-- the table, as the older app declared it (To Do: SHARE_TODAY, signature) -->
<permission android:name="org.plentysoftware.permission.SHARE_TODAY" android:protectionLevel="signature" />
<application>
    <!-- reminders; To Do declares a one-line stub org.plentysoftware.todo.TodoReminderReceiver extends PlentyReminder
         instead, so alarms 0.20.4 set (action org.plentysoftware.todo.DUE, extra id) still arrive -->
    <receiver android:name="org.plentysoftware.shell.PlentyReminder" android:exported="false">
        <intent-filter>
            <action android:name="android.intent.action.BOOT_COMPLETED" />
            <action android:name="android.intent.action.MY_PACKAGE_REPLACED" />
            <action android:name="android.intent.action.TIME_SET" />
            <action android:name="android.intent.action.TIMEZONE_CHANGED" />
            <action android:name="android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED" />
        </intent-filter>
    </receiver>
    <!-- the today door, at 0.20.4's address, type and permission (Clock 0.20.4 reads content://<id>.today/due) -->
    <provider android:name="org.plentysoftware.shell.PlentyTable" android:authorities="${applicationId}.today"
        android:exported="true"
        android:readPermission="org.plentysoftware.permission.SHARE_TODAY"
        android:writePermission="org.plentysoftware.permission.SHARE_TODAY">
        <meta-data android:name="org.plentysoftware.table_type"
            android:value="vnd.android.cursor.dir/vnd.org.plentysoftware.todo.due" />
    </provider>
    <!-- widgets with a list: each kind a receiver (PlentyWidget, or a one-line stub for a second kind) with its own
         widget info and layout (a ListView, an empty view, a row layout); then these three -->
    <service android:name="org.plentysoftware.shell.PlentyWidgetRows" android:exported="false"
        android:permission="android.permission.BIND_REMOTEVIEWS" />
    <activity android:name="org.plentysoftware.shell.PlentyWidgetTap" android:exported="false"
        android:excludeFromRecents="true" android:noHistory="true" android:taskAffinity=""
        android:theme="@android:style/Theme.Translucent.NoTitleBar" />
    <!-- only for a widget that asks something when it's placed (To Do's list widget: which list); its widget info
         says android:configure="org.plentysoftware.shell.PlentyWidgetSetup" and
         android:widgetFeatures="reconfigurable|configuration_optional" -->
    <activity android:name="org.plentysoftware.shell.PlentyWidgetSetup" android:exported="true"
        android:excludeFromRecents="true" android:noHistory="true" android:taskAffinity=""
        android:theme="@android:style/Theme.Translucent.NoTitleBar">
        <intent-filter><action android:name="android.appwidget.action.APPWIDGET_CONFIGURE" /></intent-filter>
    </activity>
</application>
```

The app makes the reminder channel itself (`notify::channel(phone, "due", …, true)`, the Kotlin's id) before planning:
a notification on a channel that doesn't exist is dropped by Android. To Do's reminder ids are its to-do ids, the
notification numbers 0.20.4's (the id's Java hash), and Mark done's button id `done:<to-do id>`.

**The today door:** plenty-shell's `family` module had only the family door (`call`, at `<package>.plentyconnect`),
no table; `PlentyTable` is the provider side. Clock 0.20.4 keeps reading To Do with no change: the same authority
(`org.plentysoftware.todo.today`), path (`due`), columns (`title`, `list`, `due`, `has_time`: words, words, a time in
ms, 0 or 1), type and permission as `TodoTodayProvider.kt`.

**Checked on the computer only (14 December 2026):** the Rust (tests), clippy for Android, the shell's Java compiled
against Android 36, and the sample APK packaged with Gradle (the manifest merges, the layouts and stubs build). Not
yet on the Pixel 9a: a reminder firing with the app closed, Mark done reaching Rust, the reminders after a restart and
a zone change, the list widget's rows, ticks and opening, the setup step, and another app reading the table. The
sample has each (src/todo_shell.rs: `--es plenty_open remind:60`, the "Plenty sample list" widget).

## Weather's pieces: what an app adds (branch `weather-core`)

Plenty Weather's shell pieces (Weather handover §12 item 10), general for any app. Nothing here is in the shell's own
manifest, so Calculator, Plenty Connect, Clock and To Do gain no permission or part. `app_hooks!` is unchanged.

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `location` | Rough location, once, while the app is open: `find` (a position from the last half hour straight away; else every source at once, the first answer winning, up to 20 s; else one from the last day), `recent`, `current`, `on`, `allowed`, `open_settings`, `PERMISSION`; `Problem`'s plain words are the Kotlin Weather's. Android's own `LocationManager` through the shell's `PlentyLocation` (never Google's services), which hands lines to Rust; the choosing (`parse`, `best`) is plain Rust, tested on the computer. `find` and `current` block: call them off the screen's thread. A position never goes in the log | Location is an Android service reached through Java listeners |
| `notify::show_at` | A notification whose tap opens the app at a place, and buttons that open it at a place straight away (Weather's Read the warning, Open radar), after any buttons that come back to Rust; three at most. Android 12 and newer won't let a button's broadcast open a screen, so these are `PendingIntent.getActivity` with the `plenty_open` extra, read with `widget::opened_at` | |
| `notify::through_dnd`, `policy_access`, `open_policy_page` | A channel that may sound through Do Not Disturb (high, sound, `bypass_dnd`), whether the person gave the app Do Not Disturb access (`isNotificationPolicyAccessGranted`), and Android's page to give it (`files::open_system("notification_policy")`). Without access Android quietly keeps the channel quiet in Do Not Disturb | |
| `widget::can_pin`, `request_pin` | Asks the home screen to place one of the app's widgets (`AppWidgetManager.requestPinAppWidget`, Android 8 and newer, when the home screen allows it); false means the app shows its how-to | Android's home screen is asked only through Java |
| `widget::Backdrop`, `WidgetView::backdrop` | A widget background that keeps its rounded shape: the app colour, dark, light or see-through, the Kotlin Weather's colours exactly (see-through 0x55000000 with white words); `Backdrop::text` gives the words' colour. Android 12 and newer tint the view's own drawable (`setBackgroundTintList`), older ones take a plain colour | |
| `widget::opened_text`, `opened_subject`, `opened_link(phone, "geo")` | Text another app shared (`ACTION_SEND`, `EXTRA_TEXT`, up to 4,000 characters), its subject (`EXTRA_SUBJECT`, one line, up to 200: Plenty Notes titles a shared note with it), and a `geo:` link the app was opened with | The opening intent is Java's |
| `widget::done_setting_up` | A widget set up in the app (its note or list picked): the app steps back to the home screen | `Activity.moveTaskToBack` |
| `table::Cell::Null` | A null in a table (Weather's today door: no warning, no rain chance), handed to Android's cursor as null | |
| `secret::keep`, `get`, `plain_name` | An app's own secret by name (Weather's Open-Meteo key `om_key`), sealed as the backup password is, under its own Keystore key `plenty_secret_<name>` in the preferences file `plenty_secrets` | The Keystore is Android's |
| `background::cancel`, `When::every` | Stops a scheduled job; `When::every(minutes)` keeps a period to 15 minutes to a day (Weather's 15 minutes to 3 hours) | |
| `files::open_system` | Gains `notification_policy` and `location` | |

Already there and used as they are: the widget setup step (`PlentyWidgetSetup`, `widget::setting_up`), the Quick
Settings tile opening a place (`PlentyTile`, `org.plentysoftware.tile_open`: Weather's `radar`), notifications with
buttons, the today door (`table`, `PlentyTable`), background work (`PlentyWorker`), the takeover's prefs reader
(`plenty_store::takeover::read_prefs`).

**Plain Rust, in `plenty-sync`, for the app's own network** (no shell call): `http::fetch_limited(url, FetchLimits,
headers)` (https only, redirects too; the host's addresses raced, IPv6 and IPv4 in turn 250 ms apart, RFC 8305; a
connect limit; a hard limit on the whole fetch, answer included; a size limit; `FetchLimits::WEATHER` is 6 s, 15 s,
4 MB; `FetchError` in plain words), `http::fetch_step` (the same limits, but a redirect is handed back as `Step::Redirect` with its address made whole by `http::resolve`, https only, so Weather's short map links can be read one address at a time, as the Kotlin did), `socket::Socket` (plain TCP for Weather's FTP client: `connect`, `connect_until`
for FTP's data connection on the same deadline, `read_line`, `read_to_end` with a size limit, `write_all`; limits on
connecting, each read and the whole conversation), and `tiles::TileCache` (map tiles from OpenStreetMap's own server
`tile.openstreetmap.org`, sent with the app's User-Agent, kept 7 days in the app's cache folder, the old one shown if
a fetch fails; the map shows `OSM.attribution`, "© OpenStreetMap contributors", always).

```xml
<!-- rough location, only while the app is open (never ACCESS_FINE_LOCATION or BACKGROUND_LOCATION) -->
<uses-permission android:name="android.permission.ACCESS_COARSE_LOCATION" />
<!-- emergencies that sound through Do Not Disturb, once the person allows it -->
<uses-permission android:name="android.permission.ACCESS_NOTIFICATION_POLICY" />
<application>
    <activity android:name="android.app.NativeActivity" …>
        <!-- a place handed in as a geo: link, or shared as text from a map app -->
        <intent-filter>
            <action android:name="android.intent.action.VIEW" />
            <category android:name="android.intent.category.DEFAULT" />
            <category android:name="android.intent.category.BROWSABLE" />
            <data android:scheme="geo" />
        </intent-filter>
        <intent-filter>
            <action android:name="android.intent.action.SEND" />
            <category android:name="android.intent.category.DEFAULT" />
            <data android:mimeType="text/plain" />
        </intent-filter>
    </activity>
    <!-- the today door, at 0.20.4's address, type and permission (Clock reads content://<id>.today/today) -->
    <provider android:name="org.plentysoftware.shell.PlentyTable" android:authorities="${applicationId}.today"
        android:exported="true" android:readPermission="org.plentysoftware.permission.SHARE_TODAY"
        android:writePermission="org.plentysoftware.permission.SHARE_TODAY">
        <meta-data android:name="org.plentysoftware.table_type"
            android:value="vnd.android.cursor.item/vnd.org.plentysoftware.today" />
    </provider>
    <!-- the Radar tile -->
    <service android:name="org.plentysoftware.shell.PlentyTile" … android:permission="android.permission.BIND_QUICK_SETTINGS_TILE">
        <intent-filter><action android:name="android.service.quicksettings.action.QS_TILE" /></intent-filter>
        <meta-data android:name="org.plentysoftware.tile_open" android:value="radar" />
    </service>
</application>
```

The widget's setup step, list rows and the rest are as in "Reminders, list widgets and the table" above. A Weather
widget that keeps 0.20.4's class name declares a one-line stub of `PlentyWidget` (`WeatherWidget`) and passes that
name to `request_pin`.

**Checked on the computer only (14 December 2026):** the Rust (tests, a real fetch from Open-Meteo through
`fetch_limited`), clippy for Android, the shell's Java compiled against Android 36, and the sample APK packaged with
Gradle. Not yet on the Pixel 9a (the sample's Settings › Sample checks › Weather pieces has each): rough location
(asking, Location is off, the first answer), Do Not Disturb access and a notice sounding through it, Open radar
opening the sample at `radar`, asking the home screen to place the widget, the see-through widget, a `geo:` link and
shared text from a map app (`adb shell am start -a android.intent.action.VIEW -d "geo:-35.28,149.13"
org.plentysoftware.sample`), pinch, drag and double-tap on the radar and the map, OpenStreetMap's tiles loading, and
TalkBack on the charts, the timeline, the dots and the list picker.

## Wallet's pieces: what an app adds (branch `wallet-core`)

Plenty Wallet's shell pieces (Wallet handover §12 items 1 to 8 and 11), general for any app. Nothing here is in the
shell's own manifest except two plain Java classes (`PlentyPdf`, `PlentyShortcut`) that nothing starts, so Calculator,
Plenty Connect, Clock, To Do and Weather gain no permission or part. `app_hooks!` is unchanged.

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `files::Pick::Barcode(prompt)`, `scan::Scanned` | The camera scanner the QR codes use (zxing-android-embedded 4.3.0, the Standard's allowed scanner), with every format it reads, as Wallet 0.20.4 scanned (no beep, any way up). The answer is ZXing's format name, a new line and the text; `Scanned::from_answer` reads it (plain Rust, tested). Codes in pictures and PDF pages are read in Rust by the app (rxing), never here | Android's camera is Java only |
| `pdf::sizes`, `pdf::page` | Android's own `PdfRenderer` through `PlentyPdf`: every page's size in points, or one page drawn on white at a width the app asks, as ARGB pixels (the same shape as `plenty_ui::picture`). The sizes are checked in Rust first (`pixel_size`: at most 4,096 wide and 16 million pixels, narrower if needed; at most 500 pages); a locked PDF says so in plain words (`pdf::Problem`). A picked or handed-in address, or a path in the app's own files | No Rust PDF renderer is good enough (Declan's yes, 14 December 2026) |
| `biometric::unlock`, `has_lock` | Unlocking one thing (an ID card), apart from App lock: `BiometricPrompt` allowing a fingerprint, a face or the phone's PIN, pattern or password (`BIOMETRIC_WEAK` and `DEVICE_CREDENTIAL` on Android 11 and newer, `setDeviceCredentialAllowed` on 10), as Wallet 0.20.4. Android 8 and 9 show the phone's confirm-your-PIN screen through `PlentyPick`. One answer: `Unlock::Yes`, `No`, or `NoLock` (no screen lock on the phone) | Android's prompt, reached only through Java |
| `screen::secure_while` | Keeps the window out of screenshots while one screen is open (an ID card), whatever Hide from screenshots says, and back to the person's setting when it closes; `files::secure_screen` and this are kept together in Rust (`screen::secure_wanted`) | Window flags only from the screen's thread |
| `remind::Button::opens` | A reminder's button that opens the app at a place straight away (Wallet's Show pass), as `notify::show_at`'s; and an alarm the older app set with nothing in it (Wallet 0.20.4's `PassAlarmReceiver`) now sets the plan again and tells Rust `Reset::Updated` | |
| `shortcut::set`, `pin`, `can_pin` | Launcher shortcuts through `PlentyShortcut`: labels, the place each opens, and an icon (the app's, one of its drawables, or `ShortcutIcon::Badge`: a round badge in a colour with up to three letters, drawn as Wallet 0.20.4's); `pin` asks the home screen to pin one (`requestPinShortcut`), false when it doesn't take shortcuts ("Your home screen doesn't take shortcuts."). Kept ids update pinned ones (`card-<id>`). `widget::set_shortcuts` stays as it was | `ShortcutManager` and drawing a bitmap are Java |
| `calendar::add_with_chooser`, `NewEvent` | Android's usual "add an event" (`ACTION_INSERT` on the calendar store) in a chooser, every calendar app on the phone offered: title, start, end, all day (midnight UTC, `NewEvent::on_day`), where, notes, busy or free. Where an app goes when `plenty_sync::calendar_bridge::add` answers false. No permission | Another app's screen opens only by an intent |
| `inbound::handed`, `read_handed`, `read_capped` | The files the app was opened with: Open with (`ACTION_VIEW`), Share (`ACTION_SEND`) and Share several (`ACTION_SEND_MULTIPLE`, at most 20), each through `inbound::allowed`, with its type and name (`Handed::ending`); read with a size limit (`ReadProblem` in plain words) | The opening intent and the content resolver are Java's |

Already there and used as they are: `screen::keep_on` and `brightness` (full brightness while a barcode shows,
`brightness(None)` and `keep_on(false)` when it closes), `notify` channels (Wallet's `wallet_reminders` and
`wallet_today`, the Kotlin's ids), `files::pick` (pictures and files), `files::share_file`, the widget and the tile.
In plain Rust: `plenty_sync::files::sha256_file` (a file's hash as Plenty Connect names it), `plenty_ui::picture`
(PNG, JPEG and WebP read and saved), and `plenty_sync::calendar_bridge::add` (the time zone through
`zone::PhoneZone`, all-day days as midnight UTC, false when it can't).

```xml
<!-- unlocking an ID card (App lock needs it too) -->
<uses-permission android:name="android.permission.USE_BIOMETRIC" />
<!-- reminders on the day of a pass; no SCHEDULE_EXACT_ALARM, so they come as close as Android allows
     (setAndAllowWhileIdle), as Wallet 0.20.4's. RECEIVE_BOOT_COMPLETED comes with WorkManager's own manifest. -->
<uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
<uses-feature android:name="android.hardware.camera" android:required="false" />
<application>
    <activity android:name="android.app.NativeActivity" …>
        <!-- files handed in: passes and tickets opened from other apps -->
        <intent-filter>
            <action android:name="android.intent.action.VIEW" />
            <category android:name="android.intent.category.DEFAULT" />
            <category android:name="android.intent.category.BROWSABLE" />
            <data android:scheme="content" />
            <data android:scheme="file" />
            <data android:mimeType="application/vnd.apple.pkpass" />
            <data android:mimeType="application/vnd.apple.pkpasses" />
            <data android:mimeType="application/vnd-com.apple.pkpass" />
            <data android:mimeType="application/x-pkpass" />
        </intent-filter>
        <!-- … and 0.20.4's filter for files whose type the sending app doesn't know (octet-stream, .pkpass) -->
        <intent-filter>
            <action android:name="android.intent.action.SEND" />
            <category android:name="android.intent.category.DEFAULT" />
            <data android:mimeType="application/vnd.apple.pkpass" />
            <data android:mimeType="application/vnd.apple.pkpasses" />
            <data android:mimeType="application/pdf" />
            <data android:mimeType="image/*" />
            <data android:mimeType="application/zip" />
            <data android:mimeType="text/csv" />
            <data android:mimeType="text/comma-separated-values" />
        </intent-filter>
    </activity>
    <!-- reminders: Wallet keeps 0.20.4's receiver name with a one-line stub
         (org.plentysoftware.wallet.PassAlarmReceiver extends PlentyReminder) -->
    <receiver android:name="org.plentysoftware.shell.PlentyReminder" android:exported="false">
        <intent-filter>
            <action android:name="android.intent.action.BOOT_COMPLETED" />
            <action android:name="android.intent.action.MY_PACKAGE_REPLACED" />
            <action android:name="android.intent.action.TIME_SET" />
            <action android:name="android.intent.action.TIMEZONE_CHANGED" />
        </intent-filter>
    </receiver>
</application>
```

**Checked on the computer only (14 December 2026):** the Rust (tests), clippy for Android, the shell's Java compiled
against Android 36, and the sample APK packaged with Gradle. Not yet on the Pixel 9a (the sample's Settings › Sample
checks › Wallet pieces has each): the scanner with an EAN-13, a Code 128 and a PDF417 (the format shown), a PDF's
pages drawn (and a locked PDF's words), Unlock with a fingerprint and with the PIN (and with no screen lock), a
screenshot blocked while Keep out of screenshots is on with Hide from screenshots off, a reminder's Show pass button
opening the sample at `card:sample`, pinning a badge shortcut and opening it, Add to calendar's chooser (an all-day
event on the right day), a .pkpass, a PDF and two pictures shared to the sample, and a picture read and made smaller.

## Plenty Warranty's pieces (branch `warranty-core`, 15 December 2026)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `files::pick` with `Pick::Photo` | The phone's own camera app (`MediaStore.ACTION_IMAGE_CAPTURE`) through `PlentyPick`, writing the photo into the shell's `cache/plenty` folder through `PlentyFiles` (the same FileProvider as sharing); the answer is that file's path, or nothing when the person backs out. No camera screen of our own, so no CameraX. The app asks for the camera permission first (Android refuses the camera app to an app that declares the permission without it) | Only an activity gets the camera app's answer |

Everything else Warranty needs is already here: PDF pages (`pdf`), notification buttons that run Rust or open a
place (`notify`, `remind`), list widgets, shortcuts with fixed ids, the calendar's chooser, files handed in, the
share sheet. The scanner's edges, straightening and cleaning, PDF writing (`plenty-pdf`), thumbnails and files kept
by hash (`plenty-store`) are plain Rust.

**Checked on the computer only (15 December 2026):** the Rust (tests), the Slint screens with the Slint compiler,
the sample's host build. Not yet the Java (`PlentyPick`'s photo branch is compiled by the next Gradle build) and not
yet on the Pixel 9a (Settings › Sample checks › Warranty pieces has each): Scan a receipt from the camera (the
permission asked, the edges found, a corner dragged, Turn, Whole photo, Add a page, Keep this receipt into a two-page
PDF), Scan a photo on the phone, View a photo (pinch, double-tap, drag), View a PDF, View a file it can't show,
Receipt tiles (two across, more on a tablet), A list on paper (shared), Keep a file by its hash (a thumbnail for a
photo).

## Plenty Budget's pieces (branch `budget-core`, 15 December 2026)

- **`files::asset(phone, name, max)`**: a file the app was built with, read from its assets through Android's
  `AssetManager` (works without the screen). Plenty Budget's text reader reads its two model files this way.
- **The text reader's models** are never kept in a repo. An app's build fetches them into its assets and checks each
  against its SHA-256: `plenty-core/tools/ocr-models.sh android/app/src/main/assets` (2.5 MB and 9.7 MB, from
  `ocrs`'s own model store). `plenty_ocr::TextReader::new` checks them again before reading anything, so a damaged or
  changed file is refused with plain words. Reading is pure Rust (`ocrs`, `rten`): no Java, no C.
- Not yet on the phone: reading speed and memory on the Pixel 9a (about 0.5 to 0.9 s a receipt on the laptop).


## Plenty Recipes' pieces (branch `recipes-core`, 15 December 2026)

| Call | What Android does | Why it can't be plain Rust |
|---|---|---|
| `screen::volume_keys(phone, on)`, `screen::take_volume_key(phone)` | `PlentyActivity.dispatchKeyEvent` queues each volume-key press (up or down, repeats left out, at most 32 waiting) for the screen's Rust while a screen asks for them and nothing rings; the volume isn't changed. While something rings the keys stay the ringing's (they quieten it, as always). Rust reads the presses from a short timer | Only the activity sees key presses |
| `job::show(phone, progress)`, `job::stop_asked(phone)`, `job::finish(phone)` | `PlentyJob`, a foreground service (special use on Android 14 and newer) showing the app's title, words and a progress bar with **Stop**; Stop only sets a flag the app's Rust reads between steps. The work is the app's Rust on its own thread; the service keeps the process going with the app in the background. `finish` reaches the service as a command after the last progress (not `stopService`), so a job that ends straight after a progress can't stop the service before it's in the foreground (that closed the app) | Services are Java classes Android starts |

**What an app adds to its manifest for a long job** (Plenty Recipes' scanning; Voice Recorder's transcription later):

```xml
<uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
<uses-permission android:name="android.permission.FOREGROUND_SERVICE_SPECIAL_USE" />
<service android:name="org.plentysoftware.shell.PlentyJob" android:exported="false"
    android:foregroundServiceType="specialUse">
    <property android:name="android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE"
        android:value="Reading scanned cookbook pages on the phone" />
</service>
```

The channel is the app's own (Recipes keeps 0.20.4's `scan`); the "done" notification ("Scan read: check your recipes") is an ordinary `notify::show` after `job::finish`.

Everything else Recipes needs is already here: exact alarms that ring through Do Not Disturb, the ringing service and full-screen ring, re-arming after a restart, an update or a time change (`alarm`, `ring`), notifications with buttons and a clock that counts down by itself (`notify::Notice`), keeping the screen on (`screen::keep_on`), PDF pages as pictures (`pdf`), the camera app (`Pick::Photo`), picked photos, files handed in, shortcuts with fixed ids, list widgets. Printing comes with `notes-core`.

**Checked on the computer (15 December 2026):** the Rust (tests, clippy for Android arm64), the sample built for Android (`cargo ndk check`). Not yet the Java through Gradle (Check's `shell-java` job compiles it) and not yet on the Pixel 9a (Settings › Sample checks › Recipes pieces has each: hand over the volume keys and press them; start the 5-page job, watch the notification, tap Stop; the + menu).
## Plenty Notes' pieces (branch `notes-core`, 15 December 2026)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `files::DocTree` (a `plenty_store::tree::Tree`) | A folder the person picked (`Pick::Folder`), as a whole tree: folders inside folders listed, files read and written a piece at a time, renamed (`DocumentsContract.renameDocument` in one folder; copied then deleted across folders), deleted, folders made, through Android's document providers (Nextcloud, Syncthing, Dropbox, a memory card). Files are made as `application/octet-stream`, so a provider keeps the name as given. `can_write` says whether the kept permission still writes (a rewrite with the same app ID keeps the Kotlin app's), `name` gives the folder's name | Only Android's `ContentResolver` reaches a picked folder |
| `print::print(phone, pdf, title)`, `print::available` | Android's print service (`PrintManager`) with the PDF Rust made (`plenty-pdf`), through the shell's small `PlentyPrint`, which draws nothing: the person picks a printer or Save as PDF on Android's own screen. "Printing isn't available on this phone" (`print::NONE_HERE`) when there's no print service. Declan's yes, 14 December 2026 | Only Java reaches the print service |
| `screen::listen_off`, `screen::off_count`, `screen::went_off` | The screen turning off (`ACTION_SCREEN_OFF`, a receiver on the app's own context in `PlentyScreen`), counted; Rust compares the count it saw with the one now. Notes closes open locked notes when it changes | Only a broadcast receiver hears it |

Everything else Notes needs is already here: `secure_while` (a locked note always out of screenshots), files handed
in (shared text, photos, PDFs; a `.md` or `.txt` opened, content addresses only), `Pick::Photo`, `Pick::OpenMany`,
the share sheet, `open_file`, widgets with fixed ids, the tile and shortcuts. Locked notes' sealing
(`plenty_crypto::notelock`), the folder tree on disk (`plenty_store::tree::DirTree`), the Markdown tools and
formatted view (`plenty_ui::markdown`) and the note's PDF (`plenty_pdf::document`) are plain Rust.

**Checked on the computer only (15 December 2026):** the Rust (tests, with locked-note vectors made by 0.20.4's own
`NoteLock.kt`), the Slint pieces and the sample's screen with the Slint compiler, the shell's Rust with Clippy for
Android (arm64). The Java (`PlentyPrint`, `PlentyScreen.listenOff`) is compiled by Check's `shell-java` job. Not yet
on the Pixel 9a (Settings › Sample checks › Notes pieces): each formatting tool on a selection and on an empty
cursor, Table, Show formatted (ticks in the accent, the table, the quote, the link opening the browser, the web picture
not loaded), Find (3 of 7, Previous, Next, the match picked in the text), the grouped ⋮, Print (Android's print screen
with a two-page PDF), Lock with a password (600,000 rounds, timed).

## Plenty Voice Recorder's pieces (branch `recorder-core`, 15 December 2026)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `audio::show`, `audio::stop` | The recording's foreground service (`PlentyRecorder`, type microphone, so recording carries on with the screen off) and its notification: the app's title, words, a counting clock (`since_ms`), up to three buttons (Voice Recorder: Pause, Mark, Save) that come back to the app's notification hook with `audio::RECORDING_NOTE`, and `quiet` (the person turned the kind off: the channel is made at the lowest importance, as Android still needs it) | Services and notifications are Java |
| `audio::start_mic`, `pause_mic`, `stop_mic` (`MicSpec`) | The microphone through Android's `AudioRecord` (16-bit, the rate and channels asked for, a chosen device, the call source for a Bluetooth headset, Android's `NoiseSuppressor` and `AutomaticGainControl` on its session), each 20 ms handed to Rust on the microphone's own thread | AAudio's input preset and session (needed for the effects and the headset) only came in Android 9; the family runs on Android 8 (Standard §4.1's AAudio is used for playing) |
| `audio::mics`, `effects`, `bluetooth` | The microphones connected now (`AudioManager.getDevices`: built-in, wired, USB, Bluetooth, with their channels), which effects this phone has, the Bluetooth headset as the call device (`setCommunicationDevice` on Android 12+, SCO before) | `AudioManager` is Java |
| `audio::watch_recording`, `in_call`, `playing`, `on_event` | The events that pause: a call (audio mode, Android 12+), another app taking the microphone (`AudioRecordingCallback.isClientSilenced`, Android 10+), losing audio focus while playing, headphones unplugged (`ACTION_AUDIO_BECOMING_NOISY`), the app swiped away mid-recording; each reaches Rust as an `audio::Event` | Listeners and broadcasts are Java |
| `audio::Output` | Playing through AAudio (16-bit, any rate; Android may resample), with the frames played for the position | Rust (the `ndk` crate), reviewed above |
| `codec::PlatformWriter` (a `plenty_audio::SoundWriter`) | The phone's own AAC-LC encoder into an MP4 (`.m4a`) and AMR-WB into a 3GPP file (`.3gp`), whole 20 ms AMR frames, through `AMediaCodec` and `AMediaMuxer` | No GPL-compatible Rust AAC or AMR-WB encoder exists; Rust through the NDK, reviewed above |
| `codec::decode` | Any sound file the phone can read (AMR-WB, HE-AAC), through `AMediaExtractor` and `AMediaCodec`, for what `plenty-audio` (symphonia) can't | As above |

**What an app adds:** the service `org.plentysoftware.shell.PlentyRecorder` with `android:foregroundServiceType="microphone"`, the permissions `RECORD_AUDIO`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MICROPHONE`, `MODIFY_AUDIO_SETTINGS` (the headset), and `PlentyNotice` (already there for buttons). Long transcription uses `job` (`PlentyJob`) as Recipes' scans do.

The rest is plain Rust: `plenty-audio` (WAV, our own FLAC, MP3 with LAME, symphonia's reading, 16 kHz for transcription, the speech cutter, waveform bars, skip silence, our own time-stretch, trim and cut) and `plenty-transcribe` (the queue, the runner, whisper.cpp through whisper-rs, the pinned model download).

**Checked on the computer (15 December 2026):** the Rust (tests; our FLAC read back by symphonia's decoder; MP3s at the app's rates; the time-stretch keeping the pitch at 0.75× to 2×), the shell with Clippy for Android (arm64, Android 8). Check's `native` job builds whisper.cpp and transcribes whisper.cpp's JFK sample with FUTO's English-39, builds the shell, plenty-audio and plenty-transcribe for Android with whisper.cpp and LAME, and checks the sample for Android. Not yet on the Pixel 9a (Settings › Sample checks › Voice Recorder pieces): five seconds in each format with the notification's three buttons, playing at each speed with and without skip silence, English-39 downloaded and the recording written down.

## Plenty Plants' pieces (branch `plants-core`, 15 December 2026)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `sensor::has_light`, `sensor::start_light`, `sensor::light`, `sensor::stop_light` | The phone's light sensor (`Sensor.TYPE_LIGHT`, about five readings a second) while a screen asks for it, through the shell's small `PlentySensor`: Rust starts it when the light meter opens, asks for the latest reading and how old it is every half second (a Slint timer), and stops it when the screen closes or the app goes to the background. No permission. Keeping the readings, the 20-second average and the last minute's graph are plain Rust (`sensor::Readings`) | Only Java reaches `SensorManager` |
| `steps::has`, `steps::count`, `steps::PERMISSION`, `steps::needs_permission` | The phone's own step counter (`Sensor.TYPE_STEP_COUNTER`, the steps since the phone started; Plenty Health on Android 8 to 13) through the shell's small `PlentySteps`: `count` listens on its own short-lived thread until the sensor's first reading (or the wait runs out) and stops again, so it works from background work as well as with the app open. Android 10 and newer need Physical activity (`ACTIVITY_RECOGNITION`). Keeping the differences and starting again after a restart are the app's plain Rust | Only Java reaches `SensorManager` |

Everything else Plants needs is already here or plain Rust: the phone's camera app and several photos at once
(`Pick::Photo`, `Pick::OpenMany`), reminders with buttons (All done, Snooze till tomorrow), widgets with a done
button on each row (To Do's list widgets), the tile and shortcuts, files by hash, the share sheet and printing. The plant
identifier is the new crate `plenty-ml` (pure Rust on `rten`, the same runtime as `plenty-ocr`): no Java, no C. Its
model is never kept in a repo: Plants' build fetches Iris 9 from Hugging Face at a pinned revision, turns it into ONNX
with its own converter and checks it against its SHA-256 (`plenty-plants/tools/iris-model.sh`); `Classifier::new` checks it again. Pot
labels and the progress report are `plenty_pdf::sheet` (pages laid out by hand: text, JPEG photos, lines, boxes, a QR
code's squares).

**Checked on the computer only (15 December 2026):** the Rust (tests: `plenty-ml`'s framing matches Pillow 12.3 byte
for byte on its vectors, `sensor::Readings`, `chart::over_time`, `plenty_pdf::sheet`), the Slint pieces and the
sample's screen with Clippy for Android (arm64), the shell's Rust with Clippy for Android. `PlentySensor` is compiled
by Check's `shell-java` job. Plants' model check (`plenty-plants/.github/workflows/model.yml`) runs `plenty-ml` beside
TensorFlow Lite on the same inputs. Not yet on the Pixel 9a (Settings › Sample checks › Plants pieces): the light
sensor's readings (a lamp, a window, the dark), Switch to with homes and its row under the tiles, the chart with
TalkBack, the labels and report PDFs through the share sheet.

## The camera: Plenty Camera's pieces (branch `camera-core`, 15 December 2026)

Declan's yes (Camera handover §2, 14 December 2026): the camera itself lives in the shell, on CameraX 1.5.1 (the
version Plenty Camera 0.3.3 uses), in its own Android library so only apps that use the camera carry it.

| Piece | What | Why it can't be Rust |
|---|---|---|
| `camera` (Rust), `android-camera` (`PlentyCamera.java`) | `open` (CameraX bound to the app's own NativeActivity through a small lifecycle owner that follows its start and stop), `place`, `close`; `take` (a photo into the cache, then `save` moves it into DCIM/Camera through MediaStore, written whole, or into a chosen folder); `record`, `pause`, `resume`, `stop` (straight into DCIM/Camera, or a file for a chosen folder); `torch`, `zoom`, `focus`, `exposure`, `manual` (ISO, shutter, focus, white balance through Camera2 interop); `faces` (Camera2's face statistics); `frame` (the newest grey frame, at most 1280 px long, a few a second, only when asked); `facts` (each camera's lens, sensor, RAW, manual control, 10-bit HDR, Ultra HDR, video sizes, high-speed rates, zoom, ISO and shutter ranges); `own_modes` (the phone maker's Night and Portrait); `folder_ok`, `copy_out`, `delete` (the bin). What happened comes back as lines read with `event` ("photo <path>", "video-time <ms>", "video-saved <uri>", "turned 90"…) | Android's camera is only reachable through its Java API |
| See-through screen | `open` makes the window translucent and puts a `SurfaceView` of its own (fed by CameraX's `Preview`) under the Rust screen at `place`; the app's `PlentyWindow { see-through: true; }` paints nothing behind its pieces, so the picture shows wherever the screen draws nothing. The picture never passes through Rust. `close` takes it away and makes the window opaque again | A `SurfaceView` is Android's |

**16 December 2026 (Plenty Camera's final pass):** the picture keeps the camera's shape and covers `place`, centred (centre-crop): the shell sizes the `SurfaceView` itself from the preview's real resolution, because PreviewView's own scaling doesn't reach a NativeActivity window (it came out squashed on the Pixel 9a). `flash` may be `torch` (the light stays on before and while taking, and goes off when the app goes to the background). `use` may be `slow` (slow motion: CameraX's high-speed session at `slow_fps` 120 or 240, recorded as slow motion, no sound; "slow-failed" if the camera can't) or `lapse` (time-lapse: a frame every `lapse_every_ms` made into a 30-a-second H.264 video with MediaCodec, as Plenty Camera 0.3.3 did; `record`, `pause`, `resume` and `stop` drive it). `raw` adds a DNG beside each photo where CameraX offers RAW+JPEG ("raw <path>.dng"). `record` with sound tells "video-no-sound" when the microphone isn't allowed and "video-sound-failed" if it fails while filming. `heic` turns a JPEG into an upright HEIC (HeifWriter, Android 9 and later). `media::save` also takes a `Documents/` or `Download/` folder, for any file (Camera's scanned PDFs in Documents/Scans).

**16 December 2026 (Plenty Camera 0.21.1):** the live picture is no longer CameraX's `PreviewView`. A NativeActivity window draws no views (Android gives the app the surface, so the window isn't hardware drawn), so the `setScaleX`/`setScaleY` PreviewView uses to correct its `SurfaceView` (laid out at the camera's buffer size, 1440 × 1080 sideways) never reached the screen: the picture was squashed into a landscape box at the top with black below. The shell now answers CameraX's surface request with a plain `SurfaceView` whose own size is the picture's shape (the camera turns and mirrors what it sends a `SurfaceView` itself); `place` is in the window's pixels and the content frame's offset is taken off once. Every size involved is logged under the tag `PlentyCamLayout` (sizes only). `files::click` is a firmer vibration than `tick`, for a photo taken.

**What an app adds:** `include(":shell-camera")` with `project(":shell-camera").projectDir = file("…/plenty-core/crates/plenty-shell/android-camera")` in its `settings.gradle.kts`, `implementation(project(":shell-camera"))` in its app, and (in its own manifest) `RECORD_AUDIO` if it films with sound. The camera permission comes with the library.

**Not yet proved on a phone** (Plenty Camera's part B checks these first): the see-through window on the Pixel 9a, the face statistics, the phone maker's modes, and Ultra HDR. RAW (`DngCreator`), HEIC (`HeifWriter`), slow motion (Camera2 high-speed) and the time-lapse encoder are not in this first cut: Plenty Camera holds them with its suggestion.

## Plenty Music's pieces (branch `music-core`, 16 December 2026)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `playing::update`, `playing::stop` | `PlentyPlaying`: Android's own `MediaSession` and `MediaBrowserService` in one foreground service of type `mediaPlayback` (no AndroidX media library): the lock screen and notification controls (`Notification.MediaStyle`, on Media3's channel id `default_channel_id` so an old app's choice carries over), Bluetooth, headset and watch buttons, the queue, audio focus (a call pauses, a short sound ducks) and headphones unplugged. After Android closes the app, a headphone or car button starts the service again (the session's media-button receiver, a foreground-service PendingIntent): it goes into the foreground at once with the paused queue's notification (the last update, kept in no-backup files), then hands the button to the app's `media` hook, which plays (17 Dec 2026, `housekeeping-core`; not yet on the Pixel) | Only Java reaches the media session, the notification and `AudioManager` |
| `PlentyPlaying.event` → the app's `media` hook (`app_hooks!`) | Every button, Android Auto's browsing (`browse`, answered with `playing::items_json`) and voice search (`search`, `find`), focus changes, unplugging, Bluetooth devices connecting and going (`PlentyPlaying.Bluetooth`, which an app subclasses under its old receiver name; "is a car" from the device class) | The calls come from Android |
| `PlentyPlaying.Wake`, `PlentyPlaying.WakePick`, `PlentyPlaying.WakePause` → the `media` hook (`Event::Wake`, `WakeChoices`, `WakePause`) | Another family app's calls (Plenty Clock's alarm): play now with a fade (the activity finishes straight away), pick what to wake to (Android's own list dialog, the answer handed back as `play` and `name`), and pause for a snooze. An app subclasses each under its old name, with the family's signature permission | Only Android hands one app's intent to another |
| `phone::android_id` | Android's ID for the app's signing key, as it is (Music's Jellyfin device id is `plenty-music-<id>`, so the server sees the same device after the update) | Only Java reaches `Settings.Secure` |
| `playing::phone_songs` | Android's media library (MediaStore), for songs on this phone (needs Music and audio) | Only Java reaches the content resolver |
| `playing::output` | What's playing out of the phone: "This phone", "Headphones", "USB audio" or a Bluetooth device's name (each keeps its own equaliser) | `AudioManager.getDevices` |
| `secret::KeystoreSealer::named` | Opens a Kotlin app's own sealed values under its own Keystore alias (Music 0.20.4's `plenty_music_secrets`, values `ks1:` + base64) | The Keystore |

An app subclasses `PlentyPlaying` under its old service name (Music: `org.plentysoftware.music.player.PlaybackService`) and declares it with the `android.media.browse.MediaBrowserService` filter; `update` finds it by that filter. The player itself is the new crate `plenty-player` (plain Rust: gapless, crossfade, levelling, the equaliser, fades); decoding and the speaker come from `plenty-audio` and the shell's AAudio once Voice Recorder's pieces are released (Core 0.21.0).

**Checked on the computer only (16 December 2026):** `plenty-player`'s tests (gapless joins with no gap, trimming as it streams, LAME/iTunSMPB/edit-list reading, crossfade never inside an album, the sleep fade, a 6 dB band boost measured), `playing`'s events and JSON. The Java and the Android half of `playing` are compiled by Plenty Music's build. Not yet on the Pixel 9a.


## Plenty Gallery's pieces (branch `gallery-core`, 16 December 2026)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `media::list` | Every photo and video in Android's media index (`MediaStore.Files`, images and videos) as JSON; read and checked by plain Rust (`media::read_list`, tested) | The media index is Android's |
| `media::thumbnail` | A small JPEG Android makes and keeps (`ContentResolver.loadThumbnail`, Android 10+; the old thumbnails before) | Android's thumbnail cache |
| `media::picture` | A picture decoded by the phone (`ImageDecoder`, Android 9+; `BitmapFactory` before) to a size, upright; the pixels checked by plain Rust (`media::picture_from`, tested) | The phone's own decoders read HEIC, AVIF and the rest |
| `media::save`, `media::scan` | A copy into Pictures or Movies through the media index (a name already there gets " (2)"); telling the index files changed | The media index is Android's |
| `media::wallpaper` | `WallpaperManager` (home, lock or both) | Android's wallpaper service |
| `media::free_space`, `media::unmetered` | Free room on the storage (`StatFs`); whether the connection is metered (`ConnectivityManager`) | Android's storage and network services |
| `media::video_info`, `media::frame`, `media::trim` | A video's length, sound, turn and size, and one moment of it as a picture (`MediaMetadataRetriever`); a new MP4 from part of one, without its sound or turned (`MediaExtractor` and `MediaMuxer`: the samples copied, never encoded again, so the start moves back to the nearest key frame) | Android's media framework (the second pass, 16 December) |
| `widget::WidgetView::photo` | A photo file on a widget, made small (`PlentyMedia.small`, `setImageViewBitmap`): Gallery's folder widget | Widgets are drawn only by Android |
| `media::play`, `media::last_position` | A video full screen in `PlentyVideo` (Android's `VideoView` with its own controls; speed, looping, no sound, where to start) and where it stopped (-1: it couldn't be played). The app declares `org.plentysoftware.shell.PlentyVideo` in its manifest | Android's media player (family answer 48) |

**Checked on the computer only (16 December 2026):** `read_list` and `picture_from` (tests), the shell's Rust with
Clippy. `PlentyMedia` and `PlentyVideo` are compiled by Check's `shell-java` job. Not yet on the Pixel 9a.

## Plenty Files' pieces (branch `files-core`, 16 December 2026)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `storage::all_files_allowed`, `storage::ask_all_files` | Whether All files access is allowed (`Environment.isExternalStorageManager`, Android 11+; the storage permission before) and Android's page to allow it | Only Java reaches Android's settings and permission checks |
| `storage::places` | The storage places mounted now (`StorageManager.getStorageVolumes`, `StatFs`, `StorageStatsManager`) as JSON; which is an SD card or a USB drive is plain Rust (`storage::read_places`, `is_usb`, tested) | Android's storage service is Java only |
| `storage::scan` | Tells Android's media index files changed or went (`MediaScannerConnection`) | Java only |
| `reply::asked`, `reply::give`, `reply::cancel` | Answering another app that asked for files (`GET_CONTENT`, `PICK`, `OPEN_DOCUMENT`, `CREATE_DOCUMENT`, the ringtone picker; branch `files-core`, for Files and Gallery): the question as JSON (`PlentyReply.asked`, read by `reply::read_asked`, which types it takes is plain Rust, tested), one or more files handed back through the `PlentyFiles` provider (read, or write for a file it asked to make; the ringtone picker's extra too) with `setResult` and `finish`, or nothing. The app's manifest has the `<intent-filter>`s on its activity | `setResult` and the provider's grants are Android's |
| `storage::open_page` | Android's storage settings (Eject safely), default apps, and "Clear temporary app files" (`StorageManager.ACTION_CLEAR_APP_CACHE`, Android 11+, needs All files access) | Android's own pages |
| `storage::open`, `storage::install`, `storage::share` | Any file on the phone opened (VIEW or EDIT, with or without the chooser), installed (an APK) or shared, through `PlentyFiles` with the app's own `plenty_file_paths.xml` covering the phone's storage | Intents and content addresses are Java |

Everything else Files needs is already here: `secret::Sealed` opens 0.20.4's sealed cloud passwords where they are
(`plenty_files_secrets`), `biometric::unlock` for the safe folder, `shortcut::pin` for folder shortcuts, `pdf` for PDF
pages, `print`, `job` for long copies with progress, `files::Pick` for pickers, `nearby::Wifi` for the multicast lock.

**Checked on the computer only (16 December 2026):** `read_places` and `is_usb` (tests), the shell's Rust with Clippy.
`PlentyStorage` is compiled by Check's `shell-java` job. Not yet on the Pixel 9a.

## Plenty Talk's pieces: calls, texts and contacts (branch `talk-core`, 16 December 2026)

For Plenty Talk, Phone, Messages and Contacts (one codebase). Every system class hands straight to the app's Rust
through **one** hook, `plenty_telecom_event` (`app_hooks! { …, telecom: path }`), as a kind and a JSON text, and
passes back Rust's answer; the table of kinds is in `src/telecom.rs`. The words on the call notification come from
Rust. Apps without calls or texts leave the hook out (it answers nothing).

| Rust | Java | What |
|---|---|---|
| `telecom` | `PlentyTelecom` (static), `PlentyInCall` (InCallService), `PlentyInCall$Button` (notification buttons), `PlentyScreening` (CallScreeningService), `PlentyRoles` (activity), `PlentyMissed` (receiver: `android.telecom.action.SHOW_MISSED_CALLS_NOTIFICATION`, handed to the hook as `missed_calls` with `count` and `number`) | The roles (`holds`, `role_available`, `ask_role`, `open_default_apps`); calls (`calls`, `act`, `mute`, `route`, `place_call`); SIMs, voicemail's number, the carrier; the call log; Android's blocked numbers |
| `texting` | `PlentySms` (static), `PlentySmsIn` (receiver: SMS_DELIVER), `PlentyMmsIn` (WAP_PUSH_DELIVER), `PlentySmsReport` (unexported: the sent, delivered, MMS sent and downloaded answers), `PlentyRespond` (service: respond via message) | Sending texts (`send`), picture messages as the app's own MMS bytes (`send_mms`, `download_mms`, through files in the cache's `plenty` folder and `PlentyFiles`), a conversation's thread (`thread`) |
| `rows` | `PlentyRows` (static) | Android's content stores row by row (`query`, `insert`, `update`, `delete`, `batch`, `read`, `write`): contacts, the call log, SMS and MMS. The shapes are the app's |
| `contacts` (Calendar's) | `PlentyContacts` | Calendar's birthdays as before; `WRITE`, `may_write`, `ask_both` for Talk |
| (through `telecom`, kind `home`) | `PlentyTalkHome` (provider) | The Talk family's private contacts and bin at the Kotlin apps' address (`<package>.family`, signature permission `org.plentysoftware.permission.FAMILY`), so a family member still on 0.20.4 keeps reaching them |

**What an app adds to its manifest** (only the flavours that hold the role): the in-call service
(`android.permission.BIND_INCALL_SERVICE`, `android.telecom.InCallService`, meta-data `android.telecom.IN_CALL_SERVICE_UI`
true and `IN_CALL_SERVICE_RINGING` true), the screening service (`BIND_SCREENING_SERVICE`), `PlentyRoles`, and for
texting `PlentySmsIn` (`BROADCAST_SMS`, SMS_DELIVER), `PlentyMmsIn` (`BROADCAST_WAP_PUSH`, WAP_PUSH_DELIVER with
`application/vnd.wap.mms-message`) and `PlentySmsReport` (unexported) and `PlentyRespond`
(`SEND_RESPOND_VIA_MESSAGE`, `android.intent.action.RESPOND_VIA_MESSAGE` with sms, smsto, mms, mmsto); the dial,
call, `tel:`, `sms:`, `smsto:`, `mms:`, `mmsto:`, SEND and contacts intents on `PlentyActivity`. The call screen is
the app's own screen in `PlentyActivity` (opened with `plenty_open` = `call`), so the app stays usable during a call.

`plenty-ui` gains `ui/people.slint` (`Person`, `GroupChips`, `PinnedPeople`, `LetterStrip`, `RoundCallButton`,
`CallGrid`, `CallCard`, `CallBar`, `DialKeys`), `plenty_ui::people` (initials, the strip's letters, ink on a colour), and twelve
icons (README).

## Little Joey's pieces (branch `joey-core`, 16 December 2026)

| Call | What Android does | Why it can't be plain Rust |
|---|---|---|
| `listen::start(phone, words)`, `listen::stop(phone)`, `listen::is_on(phone)` ("Listening") | `PlentyListen`, a quiet foreground service (special use on Android 14 and newer, the lowest notification importance) showing the app's words ("Listening for Need a hand?"), so the process stays while the app's Rust thread holds Plenty Connect's live channel open (`plenty_sync::live`). It remembers it's on; when Android starts it again by itself, or after a restart or update (`PlentyListen$Boot`), it loads the app's Rust and hands the app's background hook the job `plenty-listen` (`Java_org_plentysoftware_shell_PlentyListen_started`, reviewed: only what JNI gives it, never panics). No new app hook | Services and boot receivers are Java classes Android starts |
| `tracking::start(phone, listen)`, `tracking::stop`, `tracking::take`, `tracking::is_on`, `all_the_time`, `precise`, `battery_ok`, `ask_battery`, `open_app_location`, `battery` ("Tracking", `find-core`) | `PlentyTracking`, a foreground service of type `location` (Plenty Find's location all the time, Declan's yes A1) with the app's notification words and one action button: Android's own `LocationManager` (GPS and network at the rate Rust asks, the passive provider), the significant-motion one-shot, the accelerometer at 50 Hz only while asked (total g and g along the ground, gravity taken out by a low-pass filter), and `addProximityAlert` around up to 100 places (`PlentyTracking$Near`). What it hears waits as lines Rust takes (`tracking::Heard`). It remembers it's on; when Android starts it again, or after a restart (`PlentyTracking$Boot`), it loads the app's Rust and hands the app's background hook the job `plenty-tracking` (`Java_org_plentysoftware_shell_PlentyTracking_started`, reviewed as Listening's). The app declares the service (`foregroundServiceType="location"`), both receivers, `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE_LOCATION`, `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` and `RECEIVE_BOOT_COMPLETED`. Never Google's services; positions never logged | Services, location listeners and sensors are Java classes Android calls |
| `presence::start(phone)`, `presence::stop`, `presence::take`; `presence::Uses` ("Presence", `find-core`) | `PlentyPresence`: "screen unlocked" (`USER_PRESENT`), "screen on" and "screen off", heard by a receiver registered on the app's context only while Rust asks (Find: only while driving), as lines Rust takes; the first line says how the screen is when it starts. `Uses` (plain Rust, tested) turns them into the times the phone was unlocked and on. No permission | Android delivers these broadcasts only to receivers registered in code |
| `map::people(phone, geojson)`, `map::circles(phone, geojson)` (`find-core`) | The shared map's people layer (round pins with initials on the person's colour, a label under, dimmed when offline, never clustered; a tap gives `pin <id>`) and circles (places, Show only my area) from `plenty_ui::pins::people_geojson` and `circles_geojson`. `map::open` also takes a style as JSON (Plenty Connect's countries, `plenty_sync::maptiles::style`) | MapLibre Android draws them |
| `nfc::available`, `nfc::opened_with(phone, app)`, `nfc::write(phone, link)`, `nfc::write_result`, `nfc::cancel` ("NFC") | `PlentyNfc`: the link of the sticker the screen was opened with (the manifest's `NDEF_DISCOVERED` filter for the app's own `plenty-<app>:` scheme), taken once; writing one NDEF link to the next sticker held to the phone while the app is open (reader mode, then off). Nothing else on a sticker is read | NFC tags reach only an activity or Android's reader mode |
| `nfc::has_nfc`, `nfc::start_reading`, `nfc::stop_reading`, `nfc::take_tag`, `nfc::opened_with_message`, `nfc::write_message(phone, ndef, lock)`, `nfc::write_outcome` ("NFC", Plenty Code Scanner) | `PlentyNfc`: any tag held to the phone while the app is open (reader mode): its kind, size, bytes used, whether it can be written, its id and NDEF message, as one line; writing any NDEF message, formatting an empty tag, locking it after the app's question; the outcome in words the app shows | NFC tags reach only an activity or Android's reader mode |
| `handoff::wifi`, `handoff::contact`, `handoff::event` (Plenty Code Scanner) | `PlentyHandoff`: Android's "add networks" question for a Wi-Fi code (Android 11 and newer), and the contacts and calendar insert screens, filled in. The person confirms each there | `WifiNetworkSuggestion` and the insert screens are Java only |
| `screen::allow_while(phone, on)` (Plenty Code Scanner) | `PlentyScreen.secure`: screenshots allowed while Show full screen or My card is open, whatever Hide from screenshots says (answer C1); a held screen still wins | Window flags change on the screen's thread |

**What an app adds to its manifest** (Little Joey):

```xml
<uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
<uses-permission android:name="android.permission.FOREGROUND_SERVICE_SPECIAL_USE" />
<uses-permission android:name="android.permission.RECEIVE_BOOT_COMPLETED" />
<uses-permission android:name="android.permission.NFC" />
<uses-feature android:name="android.hardware.nfc" android:required="false" />
<service android:name="org.plentysoftware.shell.PlentyListen" android:exported="false"
    android:foregroundServiceType="specialUse">
    <property android:name="android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE"
        android:value="Keeps a family's live connection open so a call for help arrives straight away" />
</service>
<receiver android:name="org.plentysoftware.shell.PlentyListen$Boot" android:exported="false">
    <intent-filter>
        <action android:name="android.intent.action.BOOT_COMPLETED" />
        <action android:name="android.intent.action.MY_PACKAGE_REPLACED" />
    </intent-filter>
</receiver>
<!-- inside PlentyActivity -->
<intent-filter>
    <action android:name="android.nfc.action.NDEF_DISCOVERED" />
    <category android:name="android.intent.category.DEFAULT" />
    <data android:scheme="plenty-littlejoey" />
</intent-filter>
```

`screen::phone_dark(phone)` and `screen::dark_since(phone)` (second pass): whether the phone's own dark mode is on, and when it came on while the screen was open (`PlentyActivity.onConfigurationChanged` notes it; the app reads it on its own tick). The shell's `<queries>` list Little Joey for the family door.

`files::Pick::Image` (fix pass): one photo through Android's photo picker (`MediaStore.ACTION_PICK_IMAGES` on Android 13+, and 11 and 12 with the picker's update; the gallery's `ACTION_PICK` on older phones), never the file picker, whose Recents shows the person's own file names.

Plenty Core's other new pieces for Little Joey: `plenty_sync::live` (the long poll on `/api/v1/live`), `plenty_model::share::{log_people, with_log}` (log only), `plenty_ui::theme::Overlay` (night look over the person's theme) and `settings::make_it_yours_with` (the app's own colour presets). The running timer's notification is the existing `notify::Notice` (`ongoing`, a `clock` counting up, three buttons).

**Checked on the computer (16 December 2026):** nothing locally (the laptop builds no Core); GitHub's Check runs the Rust, clippy for Android and the Java. Not yet on the Pixel 9a.

## The privacy round's pieces (branch `privacy-core`, 17 December 2026)

The shared pieces of Declan's answers P1 to P4 (docs/PRIVACY-ROUND.md). Each app turns on only what fits it.

| Call | Why it can't be Rust | Android |
|---|---|---|
| `lockscreen::set` / `shown` | Plain Rust: `notify` asks it before showing anything, so a private notification says only the app's words ("New message") and is marked `VISIBILITY_PRIVATE`. Notifications the shell's Java shows itself (reminders, beeps, Talk's messages) get the app's words from Rust: the app passes `lockscreen::shown`'s answer. | all |
| `shield::sensitive(phone, on)` | Android's `addScreenRecordingCallback` (`PlentyShield`): while a sensitive screen is open and the screen is recorded or cast, `FLAG_SECURE` (combined in `PlentyScreen` with Hide from screenshots and `secure_while`, so none undoes another). `DETECT_SCREEN_RECORDING` is in the shell's manifest (normal, no question). | 15+ (nothing before) |
| `shield::guard_taps(phone, on)` | `Window.setHideOverlayWindows`: other apps' overlays are hidden while an important step is on screen. A Rust screen is one surface fed from the input queue, so a view's `filterTouchesWhenObscured` never sees its taps; hiding overlays is the one way. `HIDE_OVERLAY_WINDOWS` is in the shell's manifest (normal). | 12+ |
| `shield::private_keyboard(phone, on)` | A system property the patched Slint text box reads in `onCreateInputConnection` (`IME_FLAG_NO_PERSONALIZED_LEARNING`), then `restartInput`. Apps apply `vendor/slint-private-keyboard.patch` with `tools/slint-private-keyboard.sh "$RUNNER_TEMP/slint"` after downloading Slint (Core's Check does). | 8+ |
| `signer::digests(phone)` | `PackageManager`'s signing certificates (`PlentySigner`, SHA-256 in Java); `plenty_privacy::genuine::verdict` decides. | all |
| `files::copy_sensitive`, `files::clear_copied` | `ClipboardManager` (`PlentyClip`): the copy is marked `EXTRA_IS_SENSITIVE`; clearing happens only while the clipboard still holds the app's own copy (its label and time), and says `Later` when Android won't let a background app look. | all |
| `hotspot::start` / `state` / `stop` | `WifiManager.startLocalOnlyHotspot` (`PlentyHotspot`): a link with no internet. Needs `hotspot::needed(sdk)` asked once: Nearby devices (13+) or precise location (8 to 12). | 8+ |
| `wifi_join::join` / `state` / `leave` | `WifiNetworkSpecifier` with `requestNetwork` (`PlentyWifiJoin`); Android asks the person itself. While joined the process is bound to the link (`bindProcessToNetwork`), so the send reaches the other phone. | 10+ |
| `bluetooth::listen` / `connect` / `state` / `stop`, `bluetooth::Stream` | Bluetooth LE: an L2CAP channel announced with the QR code's token (`PlentyBluetooth`), as Android no longer tells an app its own Bluetooth address. `Stream` is `Read + Write` over JNI. Needs `bluetooth::needed(sdk)` asked once. | 10+ |

**What an app adds to its own manifest** (only an app that sends to a device nearby without shared Wi-Fi):

```xml
<uses-permission android:name="android.permission.ACCESS_WIFI_STATE" />
<uses-permission android:name="android.permission.CHANGE_WIFI_STATE" />
<uses-permission android:name="android.permission.CHANGE_NETWORK_STATE" />
<uses-permission android:name="android.permission.NEARBY_WIFI_DEVICES" android:usesPermissionFlags="neverForLocation" />
<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" android:maxSdkVersion="32" />
<uses-permission android:name="android.permission.BLUETOOTH" android:maxSdkVersion="30" />
<uses-permission android:name="android.permission.BLUETOOTH_ADMIN" android:maxSdkVersion="30" />
<uses-permission android:name="android.permission.BLUETOOTH_SCAN" android:usesPermissionFlags="neverForLocation" />
<uses-permission android:name="android.permission.BLUETOOTH_ADVERTISE" />
<uses-permission android:name="android.permission.BLUETOOTH_CONNECT" />
```

**Checked (17 December 2026):** the pure parts' tests and the Java compile in GitHub's Check. Not yet on the Pixel 9a: the hotspot, joining, Bluetooth (and its real speed, which may move the 500 MB limit), recording, and the private keyboard with Gboard.
## Plenty Health's pieces (branch `health-core`, 17 December 2026)

- **Health Connect** (`hconnect.rs`, `PlentyHealthConnect`, `PlentyHealthRationale`; Declan's yes of 16 December, answer A1). Google's Jetpack client `androidx.health.connect:connect-client` 1.1.0 (Apache-2.0) reaches the Health Connect app on Android 9 to 13 and uses Android's own Health Connect on 14 and newer, so there is one path for every version; Android 8 has none (`status` says missing). Every call that waits returns a ticket at once and its JSON answer waits in the Java until Rust asks (`answer`), so nothing blocks the screen. The Kotlin suspend calls are driven from Java with a plain `Continuation`. Reading gives whole numbers (`hconnect.rs` lists the units); writing and deleting only touch the app's own records, by their client record id (the app's own record id). The permission screen is Health Connect's own (`ask`); the app's manifest declares the permissions it may ask for, `<queries>` for `com.google.android.apps.healthdata`, `PlentyHealthRationale` for `androidx.health.ACTION_SHOW_PERMISSIONS_RATIONALE`, and on Android 14+ an activity alias for `android.intent.action.VIEW_PERMISSION_USAGE` with category `android.intent.category.HEALTH_PERMISSIONS`. The rationale screen opens the app at its Permissions page (`plenty_open=permissions`).
- **A Quick Settings tile that acts** (`PlentyTile`, `widget::TILE`): with `org.plentysoftware.tile_tap` meta-data the tile doesn't open the app; its key goes to the app's widget hook as widget `-1`, which does the job and sets the tile's line (Health's Add water: "Added 250 mL").
- **`plenty-nutrition`** (new crate): nutrients in whole units, the Australian food list (a read-only SQLite file the app bundles) searched by words, and Open Food Facts (product and search only, through `plenty_sync::http::Http`, the agreed User-Agent) with its phone-only cache. Recipes can use it later.

## Plenty Core 0.33.0's calls

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `files::Pick::Images(most)` | Android's photo picker with `EXTRA_PICK_IMAGES_MAX` (the gallery's own pick on older phones), the answer read with `files::many` | Only an activity gets the picker's answer |
| `files::Pick::Family { package, action, extras }`, `apps::answer`, `apps::can_answer` | Another Plenty app's screen started for a result (`PlentyPick` kind `family`); its extras come back as JSON | Only an activity gets another app's answer |
| `alarm::Ring::hand_over`, `ring::hand_over` | `PlentyRing` doesn't play its own sound; `PlentyRingScreen` (or the app's own ringing screen) starts `PlentyPick` kind `handover`, which starts the other app's play screen for a result over the lock screen; no answer in 15 seconds, or a no, and `PlentyRing` plays the ring's own sound; a snooze sends the other app's pause broadcast | Android lets only a visible activity start another app's screen |
| `apps::open` | `getLaunchIntentForPackage`, else F-Droid's `market://details?id=` in F-Droid itself, else the app's page on plentysoftware.org | Opening another app is Android's |
| `camera::record_with`, `camera::Mic` | `PlentyCamera.record(…, mic)`: a Bluetooth headset made the call device (`setCommunicationDevice`, or SCO before Android 12) while filming, let go after; the rest is Android's own routing | CameraX can't be told which microphone; the audio route is Android's |
| `smb::Share` (`android-smb`, `PlentySmb.java`) | smbj 0.13.0 (SMB 2 and 3): open, list, stat, read a range, download, upload, mkdir, delete, rename, close, by a number per open share; problems as plain words | The family's SMB client is a Java library (as Kotlin Files used); a Rust SMB 3 client would bring an async runtime |
| `widget::request_tile` | `StatusBarManager.requestAddTileService` (Android 13 and newer) for the app's `PlentyTile`, its answer through `PlentyPick.deliver` | Android's own question |
| `nearby::send_text`, `nearby::receive_text` | Send once's QR code, or a one-time Wi-Fi link (`plenty_backup::lan`) from this phone's Wi-Fi address | The address is Android's |
| `lockscreen::set_lock_screen` | `notify`: `setPublicVersion` with the app's plain words and `VISIBILITY_PRIVATE`, or `VISIBILITY_SECRET` | Notifications are Android's |
| `privacy_round` | Plain Rust over plenty-sync's outside settings and plenty-privacy, plus `signer::digests` for Is this app genuine?; `files::share_file` and `share_files` call `privacy_round::prepared` first | Only `genuine` reaches Android |

**`android-smb`, what an app adds:** `include(":shell-smb")` with `project(":shell-smb").projectDir = file("…/plenty-core/crates/plenty-shell/android-smb")`, and `implementation(project(":shell-smb"))`. The INTERNET permission comes with it.

## Shell modules by name (Plenty Core 0.25.0 and 0.26.0)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `reply` (`PlentyReply`) | Answering another app that asked for files (`GET_CONTENT`, `PICK`, `OPEN_DOCUMENT`, `CREATE_DOCUMENT` and the ringtone picker): `asked` reads the question, the app shows its own screens for choosing, then `give` hands back one or more files (or `cancel` nothing) and the app closes, back to the app that asked. The files go through the shell's `PlentyFiles` provider, so they must be covered by the app's `res/xml/plenty_file_paths.xml`; each answer only lets the asking app read them (and write the one it asked to make). The app's manifest gives the `<intent-filter>`s for the questions it answers. Calls are in "Plenty Files' pieces" above (0.25.0) | `setResult` and the provider's grants are Android's |
| `storage` (`PlentyStorage`) | The phone's storage for a file manager: whether All files access is allowed and Android's page to allow it, the storage places mounted now, telling Android's media index a file changed, Android's storage, default-app and "Clear temporary app files" pages, installing an APK, and opening or sharing any file on the phone with another app. An app that hands out files gives its own `res/xml/plenty_file_paths.xml` with an `external-path` (and the cache's `plenty` folder), which takes the place of the shell's (0.25.0) | Android's storage service, media index and settings pages are Java only |
| `calstore` (`PlentyCalendarStore`) | Android's calendar store, read and written: phone accounts' calendars (DAVx⁵, Google and others) read and changed, and an app's own read-only local account (Calendar's Show in other apps, so Plenty Clock and widgets see its calendars). The Java side only passes things through: the calendars, one calendar's stored events with their reminders and people, and a batch of `Op`s Rust built. `calendar` stays the simple read-only view (Clock's). Titles and places are personal: never logged (0.26.0) | Android's `CalendarContract` is Java only |
| `contacts` | Contacts' birthdays and anniversaries, read only, with `READ_CONTACTS`, asked for first with a plain reason. Names are personal: never logged. Talk will read contacts through here too (0.26.0) | Android's contacts store is Java only |
| `calnotify` | Calendar's reminder channels: each calendar's channel plays Android's notification sound on the stream the person chose in "Plays as" (alarm, ringtone, notifications or system), through Do Not Disturb, with or without vibration; "Keep ringing" makes a shown reminder repeat its sound until it's dismissed (Android's insistent flag); channels of older choices are tidied away. Only Android's own notification classes are used (no Java of ours) (0.26.0) | Android's notification channels and sound streams are Android's |

## Plenty Core 0.34.0: permissions, one at a time (plan 3.1 and 3.2)

One missing permission at a time, each taking the person as close as Android allows to its own switch, and back to the app by itself (Declan's rule, 19 December; outcome letter 1.1.0).

- **Rust (`permission.rs`, plain Rust tested on the computer, the asking on the phone):** `Need` (every runtime permission the family uses, the special switches and the two default roles; `Need::ALL` in the family's worst-first order, `name`/`from_name` as `family.toml` writes them), `State` (`Granted`, `CanAsk`, `SettingsOnly`, `NotOnThisPhone`), `route(need, sdk, state)` (the table below), `state(phone, need)`, `fix(phone, need, then)` (asks for one and answers once, true when allowed), `Needs::next(phone)` (the one to show), `words(need, app)` (title, why, button), `guide(need)` (the one line under App info), `setup_needs`/`first_use_needs` (from `family.toml`) and `SetupNeeds` (the setup step with "Not now"). `has` and `ask` stay for apps that use them.
- **Java:** `PlentyPick` asks for one permission (Android's question, the ones the app declares; location all the time after location), opens a switch's page (`startActivityForResult`, so the page can be closed again), asks for a role, or makes Android's media request; each answers once, when the person is back or the switch is on. `PlentyPermissionWatch` holds the checks (`granted` by key, `declared`, `asked`, `rationale`) and the watch: while a page is in front it checks every 500 ms for 2 minutes; once allowed, the page the pick opened is closed (`finishActivity`), and if the app still isn't in front half a second later its screen is started again in its own task (`FLAG_ACTIVITY_REORDER_TO_FRONT`, never a second copy), and if Android didn't allow that (background starts are limited differently on Android 14, 15 and 16) a quiet notification "Allowed. Back to <App>" opens it. Back always returns, and answers with what the phone says then.
- **The route for each need** (App info only as the last resort):

| Need | Asked with | When Android won't ask any more |
|---|---|---|
| Camera, Microphone, Location, Photos, Photos and videos, Contacts, Calendar, Phone, SMS, Nearby devices (12+), Physical activity (10+) | Android's question, through `PlentyPick` | App info, with `guide` ("In Settings, tap Permissions › Camera › Allow") |
| Notifications | Android's question (13+) | The app's notification settings (`APP_NOTIFICATION_SETTINGS`), also before 13 and when every permission is held but the app's notifications are off |
| Location all the time | Location first, then the background question (on 11+ the app's location page, watched) | App info, "› Location › Allow all the time" |
| All files access | `MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` for the app (11+; the storage question before) | — |
| Manage media | `REQUEST_MANAGE_MEDIA` (12+; allowed before) | — |
| Exact alarms | `REQUEST_SCHEDULE_EXACT_ALARM` (12+; allowed before) | — |
| Full-screen alarms | `MANAGE_APP_USE_FULL_SCREEN_INTENT` (14+; allowed before) | — |
| Battery | `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` (when the app declares it) | The battery optimisation list |
| Show over other apps | `MANAGE_OVERLAY_PERMISSION` for the app | — |
| Health Connect | Health Connect's own screen (`hconnect::open`); Health reads what's allowed with `hconnect::granted` | — |
| Default phone or texting app | `RoleManager`'s question (10+; the older requests before) | Default apps |

- **Slint:** `NeedCard` (one need on home: icon, title, why, the guide when there is one, one button) and `NeedsPage` (the setup step: big icon, "Step 1 of 2", the button and Not now) in `pieces/needs.slint`. `NeedsYou` shows only its first row and `warning::more_line` is always "": one problem at a time.
- **`family.toml`:** each app's `setup_needs` (asked one at a time after the family's first screen and before home) and `first_use_needs` (asked by `fix` where the feature is first used), as `plenty_model::family::NEEDS`.
- **What an app does:** fill its two lists (a Core pull request); after first open, show `NeedsPage` for `SetupNeeds::next` until it's None (Not now is `skip`); on home, one `NeedCard` for `setup_needs(package).next(phone)`; at the point of use, `fix(phone, need, …)` and go on when it answers true; delete its own permission strips, lists and "· 2 more" lines. Nothing in its manifest changes except that `PlentyPick` (already the shell's) does the asking.

## Plenty Core 0.34.0's other shell pieces (plan 2.10, and from Camera)

- **Open with, and remember** (`apps.rs`, `PlentyOpenWith`; CAM-07, WAL-06, WAR-03): `apps::choose(phone, kind, address, prefer)` opens a photo, video, PDF, web link or new event in the app kept for it (or the only one), else answers `Choice::Ask` with the apps, the preferred Plenty app first (Plenty Gallery for photos and videos, Plenty Files for PDFs, Plenty Calendar for events), for the app's centred menu with Always and Just once; `open_in` opens it there and keeps it for Always. The choices live in the app's own `plenty-open-with.json`; `kept`/`keep` are Settings' "Open photos with" (an app, or Ask each time). The shell's manifest `<queries>` lists the apps that view images, videos and PDFs and that insert events.
- **Add to calendar** (`plenty_ui::add_to_calendar`, `AddToCalendarSheet`, `calstore::add`): an all-day event, to one or more of the phone's calendars or a new one (made in the app's own local account), reminded 1, 2 or 4 weeks before at 9 am, on a date, or not; never after the day. Where it goes is chosen once (`calendar_app`: here, or another calendar app's new-event screen through `open_in_app`, Plenty Calendar first, which gets the reminder's minutes as `plenty_remind_minutes`).
- **Location, one fix now** (`location::fix_now`, FIND-01, WX-09): a position from the last two minutes straight away, else every source asked at once with GPS waiting up to 60 seconds (`GPS_WAIT`: phones without Google's location service, GrapheneOS and CalyxOS, have only GPS), else the last day's position with its age; `Fix::{Got, LastKnown, Off, NotAllowed, NoFix}` each with its words, and "Looking for GPS…" while it waits. Each source now fails on its own in `PlentyLocation`.
- **Map colours** (`map::recolour`, `plenty_ui::pins::map_colours`, `crates/plenty-ui/maps/plenty-dark.json`; FIND-05): the dark map's water, parks and roads coloured by rules on the style's layer ids, applied over any style and every style loaded after.
- **Gallery's media** (`media.rs`; GAL-02, GAL-03): `can_manage`, `request_trash`, `request_restore`, `request_delete` (Android's own question, one yes for them all; `Asked::NotOnThisPhone` on Android 10 and older), `content_uri`. `storage::all_files_allowed` reads the real All files state.
- **Camera** (`camera.rs`, `PlentyCamera`; CAM-01 and Camera's Pro): `lenses` (every lens, the lenses inside a logical camera included), `open_lens` (a lens by its camera id, through its logical camera with the physical id on Android 9 and newer), `lens_zoom`; `white_balance(Some(kelvin))` (`wb_gains`, the camera's own white balance off), `exposure_lock`, and `used` (the exposure time, ISO, colour gains with the nearest Kelvin, and focus of the newest frame). Pro's manual settings, Kelvin and the lock are sent to Camera2 together, so one never undoes another; they're cleared when the camera closes.
- **Camera, Plenty Core 0.34.1** (CAM-03, Camera's Long exposure and Night): `take_exposed` takes one photo with its own exposure time and ISO, the camera's own exposure off for that photo only, then puts back what was set (Auto, or Pro's settings), so the live picture is quick again. `long_exposure(total, the lens's longest exposure)` says how: one real shutter time where the sensor allows (`Facts`' shutter range), a stack only beyond that.

## Plenty Core 0.34.0: sync, the door and joining (plan 1.1 to 1.6)

Core runs every app's sync; the app only says what its data is.

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `sync_job::register`, `sync_job::app`, the `sync:` hook in `app_hooks!` | The app's `plenty_sync::round::SyncApp`: registered by the screen at start, or made from the phone by the app's `sync:` hook when a background job or another app's door call arrives without the screen | Android starts the job and the door in the app's process without its screen |
| `sync_job::ensure`, `minutes`, `set_minutes`, `adopt`, `run_job` | One WorkManager repeat job, `plenty.sync`, every 15 minutes unless the person chose otherwise (`plenty_sync::schedule`, kept per phone), stopped when the app isn't joined. `adopt` moves an app's old kept interval across once, an old default becoming 15 | Background work is Android's |
| `sync_job::run_now` | The first round after joining, Sync now and the door's sync, on a thread straight away, never as a one-off job Android runs when it likes | A thread kept for the process |
| `family::core_door` | Core's door for every syncing app (`plenty_sync::door::CoreDoor`), answering `status`, `state`, `code`, `join`, `leave`, `sync` and `resync` from the app's `SyncApp` and the kept `SyncState`; status keys are only added, so older apps still read it | The door is the shell's content provider `PlentyFamily` |
| `family::installed`, `PlentyFamilyDoor` | The family's apps on this phone, from `family.toml`'s list through the manifest's `<queries>`, each with its icon and whether its door answers | Package visibility is Android's |
| `join::ShellJoin::new(phone, name, sync_app)` | The join runner's Android side: the camera and paste, donors through their doors (the Plenty Connect app first), the Getting, Got it and Join again? pages, then `sync_job::ensure` and the first round | The camera, the clipboard and the other apps' doors are Android's |

**What an app adds:**

```rust
plenty_shell::app_hooks! {
    background: jobs::run,
    door: plenty_shell::family::core_door,
    notification: notes::button,
    sync: data::sync_app,   // fn(&Phone) -> Option<Arc<dyn SyncApp>>
}
```

and at start `plenty_shell::sync_job::register(app.clone())` and `sync_job::ensure(phone)`. An app keeps no door, sync job, join thread or interval of its own.

## Plenty Core 0.34.5: calls and texts as Fossify does them

From `20261224 Fossify reference for Talk 1.0.0` (Fossify's Phone and Messages are the reference for how these work).

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `notify::show_message`, `conversation::{Message, Person, Line}` | `PlentyMessages.style`: `Notification.MessagingStyle` with a `Person` per sender (`setUri` the lookup address or `tel:`, `setKey`, `setImportant` for starred), `CATEGORY_MESSAGE`, `addPerson` for everyone, the lines of the notice already showing read back from `getActiveNotifications` (`EXTRA_MESSAGES`), and a long-lived conversation shortcut (`ShortcutManager.pushDynamicShortcut`, `reportShortcutUsed`, `setShortcutId`) | Android's notifications and shortcuts |
| `PlentySmsIn` (and `PlentyMmsIn`, `PlentySmsReport`) | One worker thread for every text, picture message notice, report and download, `PendingResult.finish()` in a `finally`; the delivered report's `status` read with `SmsMessage.createFromPdu` | A broadcast receiver runs on Android's main thread |
| `telecom::keep_mms_notice` | `PlentySms.keepNotice`: an m-notification-ind row in `content://mms/inbox` and its sender in `…/addr` | Android's MMS store |
| `telecom::act(…, "sim", id)` | `Call.phoneAccountSelected` for a call in `STATE_SELECT_PHONE_ACCOUNT` (`choose_sim`) | The in-call service |
| the call notice | `PlentyInCall`: `addPerson` (the lookup address or `tel:`), Answer as an activity (`PlentyActivity` answers with `plenty_call_act`), the call screen opened when `areNotificationsEnabled` or `canUseFullScreenIntent` says the full-screen notice can't show | The in-call service and Android's notifications |
| `ScreenAnswer::skip_log` | Ignored since Plenty Core 0.35.0: a rejected call always goes in the call log (`setSkipCallLog(false)`; TALK-08) | The call-screening service |
| `rows::query_why` | `PlentyRows.lastFailure()`, the reason for the last read on this thread | Android's content stores |
| `rows::batch_why` | `PlentyRows.lastFailure()` after `batch` (and `insert`, `update`, `delete` keep it too; Plenty Core 0.34.9) | Android's content stores |
| `contacts::default_account` | `RawContacts.DefaultAccount.getDefaultAccountForNewContacts` on Android 16 and later (read by name), `Settings.getDefaultAccount` on 14 and 15; the reason logged (Plenty Core 0.34.9) | The contacts store |
| `accounts::ensure_plenty_account`, `accounts::plenty` | `PlentyAccounts.ensure` (AccountManager.addAccountExplicitly), `PlentyAuthenticator` and `PlentyAuthService` (the authenticator the shell's manifest declares, type `org.plentysoftware.account`, `res/xml/plenty_authenticator.xml`): one local Plenty account, no password, nothing synced (Plenty Core 0.34.9) | AccountManager |

**Rules (the Standard and the Core guide):** let Telecom ring (no `IN_CALL_SERVICE_RINGING`); receivers never work on the main thread; every text notice is a message notice; buttons that show a screen are activities; Do Not Disturb belongs to Android (no `bypass_dnd` on message or call channels).

## Plenty Core 0.35.0: emergency numbers, texts' result codes (TALK-08)

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `telecom::emergency_numbers` | `PlentyEmergency.numbers`: 000, 112 and 106 always (`telecom::ALWAYS_EMERGENCY`), then `TelephonyManager.getEmergencyNumberList` (Android 10 and later; the SIM's own list and the country's, needs `READ_PHONE_STATE`) | Telephony |
| `telecom::is_emergency` | `PlentyEmergency.isEmergency`: the three, then `TelephonyManager.isEmergencyNumber` (Android 10 and later) or `PhoneNumberUtils.isEmergencyNumber` | Telephony |
| `telecom::last_emergency_call`, `telecom::blocking_paused` | `PlentyEmergency.lastCall`: the time of the last call out to an emergency number, kept by `PlentyInCall.onCallAdded` and `PlentyTelecom.placeCall` in device-protected preferences (never the number) | The in-call service |
| the call screening's own rule | `PlentyScreening`: a call from an emergency number, or any call within 24 hours of a call to one, rings: the app isn't asked, and nothing is blocked, rejected or silenced. A rejected call always goes in the call log | The call-screening service |
| `telecom::Sent` `code` and `http`, `telecom::MmsDownloaded` | `PlentySmsIn`: Android's raw result code on every sending answer and download (`ok` only for `Activity.RESULT_OK`, so 0, `RESULT_ERROR_NONE`, is never sent: a phone with no SIM gives it for a text that never went), and a picture message's `SmsManager.EXTRA_MMS_HTTP_STATUS`; `telecom::why_not_sent` and `failure_key` give the plain reason | A broadcast receiver |

**Android's own block list (`BlockedNumberContract`).** A number on Android's block list is blocked by Android itself, before any app is asked. After an emergency call Android lifts its own list for a while by itself (the carrier's emergency callback window, set by the carrier and often 2 hours, sometimes shorter), then blocks again. An app can't change that window, and can't lift Android's list for 24 hours without removing the numbers. So Core's 24-hour pause covers the app's own rules (blocked, hidden, unknown, scam, prefix and country, silence), which the screening service skips for 24 hours; a number the person also put on Android's own list rings only within the carrier's window. Talk says so on its Blocked page.

## Plenty Core 0.35.0: instant sync, sync settings, comebacks and hand-offs

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `push::start` (from `sync_job::ensure`), `push::distributors` | `PlentyPush.register` and `unregister`: UnifiedPush's connector side spoken directly (`org.unifiedpush.android.distributor.REGISTER` to the push app, with the app's instance token, its package and the `pi` PendingIntent; `queryBroadcastReceivers` for the push apps, in the manifest's `<queries>`) | The phone's push app |
| `Java_org_plentysoftware_shell_PlentyPush_event` | `PlentyPush`, the exported receiver for `NEW_ENDPOINT`, `MESSAGE` (acknowledged with `MESSAGE_ACK`), `UNREGISTERED` and `REGISTRATION_FAILED`, on one worker thread. Rust drops anything without the app's own token; a ping starts `plenty_sync::push::JOB`, a one-off WorkManager round under the person's sync settings, and the endpoint goes to Plenty Connect (`PUT /api/v1/push`) | A broadcast receiver |
| `sync_job::ensure`, `sync_job::run_now` | The repeat's constraints follow Only on Wi-Fi and Only while charging (`plenty_sync::schedule::SyncNeeds`, both off by default); a round other than Sync now or Resync waits for them as a one-off job; `PlentyNetwork.charging` | WorkManager, `BatteryManager` |
| `lock::on_comeback` hooks | Posted to the event loop by `lock_glue!` (`lock::set_poster`, a one-shot timer of about a frame), so the first frame back is drawn first; App lock's own hook still runs at once on Android's Start | Slint's event loop |
| `apps::hand_to` | `PlentyHandTo.open`: the preferred Plenty app (and its debug build) when it's on the phone and answers, else Android's chooser (`Intent.createChooser`) | Android's activities |

