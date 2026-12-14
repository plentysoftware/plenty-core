# Plenty Core: status

## Where it's at

- **0.12.0 (beta), 14 December 2026:** Plenty Clock's pieces: alarms that always ring (exact alarms re-set after restarts before the first unlock, the ringing service and plain ringing screen, the checks behind Clock's warning card), reading aloud, the sound picker, calendar reading, the screen saver, brightness, and the new screen pieces (top-bar chips, pinned lines, group label, warning card, two-way choice, day circles, slider, keypad, tonal buttons, pickers, Always on, Permissions reasons). Proved on the Pixel 9a: an alarm rings with the app closed, in Do Not Disturb with media muted, and after a restart before unlock. Not yet run on the phone (it needs Declan's PIN after the restart): speech, calendar, sound picker, screen calls, screen saver, Snooze re-set; flip and shake need a hand.
- **0.11.1 (beta), 14 December 2026:** a Plenty Software row at the bottom of Help and About in every app's Settings, opening plentysoftware.org (Declan's request, 14 Dec).
- **0.11.0 (beta), 14 December 2026:** the family look and shared Settings of the Plenty Software Standard 3.1.0 and the layout sheet 2.1.0 (Declan's answers to the family review): the lighter tab pill and action tabs, white chips on the bar, grey section labels, the header card's icon, accent text at 4.5:1, backups keeping 7 a day or 4 a week (or the person's choice) with no size limit on servers that list `backup-any-size`, screenshots off with the one-time question (the shell notices tries on Android 14+), Going online, the bin's switch and Export, the delete dialogs, money's thousands marks, What this app sends with Stays on this phone, the household note, one-screen first open with Join and Use Plenty Connect?'s card, "device" in pairing (core.json `replaces`), and AccessKit's clickable fix for Voice Access and Switch Access (`vendor/accesskit_android-0.9.1`, apps add a `[patch.crates-io]` line).
- **Branch `clock-shell` (14 Dec, not merged, no release):** the shell's pieces for Plenty Clock (handover §12 items 1, 2, 3, 5, 7, 8, 9 and the sound picker): `alarm`, `device`, `ring`, `speech`, `sound`, `calendar`, `screen`, more of `notify`; proved on the Pixel 9a (docs/SHELL.md, last section).
- 0.10.3 (14 Dec): everything Plenty Calculator needed; Calculator 0.21.1 is on it.
- Computer: Fedora 44, Rust 1.100.1, Java 17 (`~/opt/jdk-17`), Android SDK 36, NDK r30; phone Pixel 9a. Local Android builds: `cargo ndk -t arm64-v8a -o jniLibs build` with `ANDROID_JAR` set (SETUP-FEDORA.md), then Gradle from `~/.gradle/wrapper/dists/gradle-9.8.2-bin`.

## Decisions made for Declan

- 14 Dec: `Phone::kept` replaces each app keeping its own phone in a `OnceLock`: when Android starts the screen again in the same process, the kept phone takes the new app handle (the sample showed keep-on and brightness doing nothing in that case). Calculator and Plenty Connect move to it with their next Plenty Core update. Speech's voice list must be asked for off the screen's thread (it froze the sample).
- 14 Dec (his Plenty Software row): it goes last in Help and About, after About, as a plain row with no words under it (the main page's rule), titled "Plenty Software", with the real Plenty Software logo in its own colours (Declan asked for the actual logo, not a one-colour mark; rows can now keep an icon's own colours, `icons::OWN_COLOURS`). Released as 0.11.1 straight away, and Calculator 0.21.2 and Plenty Connect 0.31.0 move to it before they go out, so they don't need another update later.
- 14 Dec (family review answers): screenshots start off for everyone, updates included, because today's apps can't tell "never touched" from "chose off"; the one-time question puts the choice back. Android blanks a blocked screenshot itself, so "Blocked for privacy" with the logo is the app's own screen shown after it.
- 14 Dec: the "device" words replace Kotlin ones through core.json's `replaces`, so en.json stays exactly the Kotlin's (its check still passes). "This phone" stays where it means the phone in hand.
- 14 Dec: the Keep choices (2, 3, 4, 5, 7, 10, 14) live in plenty-ui and plenty-backup alike (plenty-ui doesn't depend on plenty-backup). The copy on Plenty Connect has no limit only when the server lists `backup-any-size` (Plenty Connect 0.31.0); older servers keep the 8 MB limit.
- 14 Dec: AccessKit's fix is carried as a patched copy (MIT or Apache-2.0, `PLENTY-CHANGE.md`) until AccessKit releases it.
- 14 Dec: the feature list gains `apps-first-sync` (Plenty Connect 0.30's), so the check against the Node server's list passes.
- 14 Dec (`clock-shell`): an app opts in to alarms, ringing, speech, calendar and the screen saver by declaring them in its own manifest (docs/SHELL.md), so other apps gain no permission. The plan of rings is one JSON file in device-protected storage written only by the shell's Java, so a restart before the first unlock re-sets everything without the app's Rust; a ring starts before Rust hears of it, and Stop always stops before Rust decides anything.
- 14 Dec (`clock-shell`): the ringing screen is the shell's plain one (Java, the ring's words and colours), which works before the first unlock and with the main screen open; `Ring::app_screen` opens the app at `ringing` instead once unlocked. A second Rust screen beside the main one isn't possible today (one Slint per process).
- 14 Dec (Clock's plenty-ui pieces, branch `clock-ui`): top-bar chips stay white when chosen (Standard 3.1.0), not the mock-up's accent; pinned things go one to a line (Clock's are long; Slint has no wrapping row); the Stays on this phone note becomes its own card saying "never sent", as the Clock handover §6.2; ⓘ is drawn only on the new Always on row, since drawing it on every row would change every app's look; a chip's hold reaches screen readers as "expand"; the pickers are Plenty's own (arrows, keys, spin boxes) rather than Android's.
- Earlier decisions (Slint with its screen-reader branch, ureq with rustls on ring, the App lock as Fossify's, one APK per processor, the history clean-up) stand as recorded in the 0.10.x releases.

## Held (waiting for Declan's go)

- The test person on Declan's real server goes on 12 January 2027 unless an admin removes them sooner.

## Click-test first

- 0.11.0 through Calculator 0.21.2 (its first app on it): the header card's icon on every Settings page, Backups' Keep row, Privacy and security's Going online and Hide from screenshots (try a screenshot: blocked, then the question), the bin's switch and Export, Format's thousands marks. Voice Access: every button is offered.

## Next

**The queue (Declan, 15 Dec):** 1. finish the rewrites in order: Clock (0.12.0, branches `core-0120-clock3/4`), To Do (`todo-core`, 0.13.0), Weather (`weather-core`), Wallet (`wallet-core`), then Warranty, Budget, Notes, Recipes, Plants, Voice Recorder, Camera, Music, Files, Gallery, Calendar, Talk, each with its Plenty Core pieces in a new version (Calculator 0.21.2 and Plenty Connect 0.31.0 are out). 2. **Then, at the back:** the new apps Health, News, Code Scanner and Find (design handovers in the inbox's `2-New-Apps/`), Little Joey, and the privacy feature map (`3-Plenty-Core/20261214 Plenty privacy feature map 1.0.0.pdf`). None starts before all the rewrites are done, and before building any of them: one question list to Declan with **only new questions** (where an app works, functions or syncs differently; everything already answered is applied as it is, for uniformity: Declan, 15 Dec) (Plenty Core and Plenty Connect gaps, Rust and non-Rust, privacy and security, build order; which privacy features go in Plenty Core, which rebuilt apps need an update, now or in one round) and his answers.

## Open questions

- Clock's styled ringing screen (handover 5.3: slide to stop, prove you're awake): the app's own screen through `app_screen` once unlocked, or plenty-ui drawing inside the shell's plain screen? For the design chat and the plenty-ui work.
