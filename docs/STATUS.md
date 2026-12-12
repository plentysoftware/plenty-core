# Plenty Core: status

## Tonight's instructions (Declan, 13 December 2026, going to bed)

- **Keep working through the whole of Plenty Core overnight**: finish each block, then move straight on to the next, in the plan's order.
- **The phone:** leave Stay awake on, and don't change it or any other phone setting (no text-size tests).
- **Stop-list items** (rule 13) go under Held below, then carry on with anything else. **Every decision** goes under Decisions.

## Where it's at

- **0.7.0 (beta) released** 13 Dec (`v0.7.0`): the engine, the Plenty look, the shared screens (Settings, Connect, joining, Move, the share sheet, Send once), and the phone's system parts (Keystore key, background work, notifications, permissions, pickers and folders, QR codes, Back, the family and pairing doors), every word from the Kotlin, each checked on the Pixel 9a.
- 13 Dec: **the whole stack on the phone**: the sample joined a test server (Node on this computer, reached over USB with `adb reverse`) from its join screen, signing with its Keystore key over the encrypted link, and synced a note; the server shows the person and the note. Pairing, background work (also with the app closed), a picked folder for folder sync, and the family door (two Rust apps asked each other) also ran on it.
- Computer: Fedora 44, Rust 1.100.1, Java 17 (`~/opt/jdk-17`), Android SDK 36, NDK r30, Node 22; phone **Pixel 9a**. Use `~/.local/bin/android`, never `sdkmanager`. Vectors: 14 folders (now `protocol/`: 162 real calls from the black-box tests, every answer understood), 1,186 checks agree; 4 known share differences (Rust follows Node). Kotlin writer on `plenty-apps` branch `core-vectors`. Black-box: `plenty-connect` draft PR #2 (not merged until Declan reviews): 17 of 29 files moved, suite passes both ways; 12 left (paused 13 Dec for the crates: those test server modules from inside).

## Decisions made for Declan

_Rule 13 in the working notes: I decide and keep going; each decision here with its reason._

- 13 Dec: **Screen toolkit: Slint**, pinned to its screen-reader changes (fidderr/slint@a7e3398, one 14 MB tarball in `~/plenty/trial-deps`) until released. Why: with them Android sees every control; best fit for the plan. Open: bold text, dialogs hiding the page for screen readers, dialogs above the keyboard. Back: done in `PlentyWindow` (13 Dec).
- 13 Dec: "Merging into main" means merging a branch; Plenty Core's own commits carry on. Shared-gap rule in the working notes (rule 14) and Standard 2.4.0; guide 1.4.0 and starter 2.4.0 brought into line. Why: the guide had no rule to raise an app's Core pin; the starter's named link was stale.
- 13 Dec: `SyncSource`, `Ledger`, `FileHash` live in `plenty-model` (§4 keeps the store below sync). `SyncSource` is `pending`/`sent(mark)`/`apply`, not marks kept by sync: a change made while sending, or refused, stays waiting; a change waiting here wins over the server's copy. `DeviceKey` gains `forget` (leaving).
- 13 Dec: HTTP is `ureq` 3 with rustls on **ring** (rustls marks ring as lacking post-quantum exchange; aws-lc-rs needs cmake for Android). Revisit when building for the phone. Rust reads addresses a little more strictly than Java (`10.1`, `user@`): only ever means "use https".
- 13 Dec: Phone-to-phone and folder sync are tested Rust-to-Kotlin with `tools/interop/kotlin-phone` (the real plenty-apps sync files compiled from the clone; only `ConnectPush.deletes`, in an Android file, is stood in for, same rule). Why: the household must mix old and new phones during the move.
- 13 Dec: The shell's Java is one Android library (`crates/plenty-shell/android`: `PlentyWorker` so far, WorkManager 2.10.0 as the Kotlin apps use) with R8 keep rules for what Rust calls; notifications use Android's own `Notification.Builder` (no androidx to keep). On the Pixel 9a I allowed the **sample app's** notifications, its camera once, and its access to Documents (where it wrote and removed one test file); all the sample's own, gone when it's uninstalled; no phone setting changed. Why: to prove each piece.
- 13 Dec: The shared contacts (`PlentyFamily`, `FamilyContacts`) and the default-app guide wait for the first of Talk, Contacts, Phone or Messages to be rewritten, then come into Core with the Rust contact model (rule 14). Why: they run on the Contacts app's own contact records; porting them now would guess at that model.
- 13 Dec: Small crates added, each for a format that needs it: `flate2` (gzip), `zip`, `ureq`+`rustls`, `qrcode` (making QR codes only; pure Rust, MIT/Apache). Region defaults are a table the Kotlin `PlentyFormatDefaults` writes on Java 17 (`vectors/region/`); Android's own locale data may differ (Australia's first day: Sunday here). To check on the phone in Phase 4.

## Held (waiting for Declan's go)

- **For Declan:** Phase 2 is done when `plenty-check` joins your real server: make a QR code on its web page, then `cargo run -p plenty-sync --example plenty-check -- join '<link>' ~/plenty/check` (then `sync ~/plenty/check notes`). Needs you (sign-in).
- **For Declan (phone settings):** click-test `samples/` (the Plenty sample app is on the Pixel 9a) with TalkBack on and the largest text; also scan a real code (pairing), Export and Import everything, Copy details on the crash note, the family door between a Rust app and a Kotlin one (I didn't touch your real apps), and **Voice Access and Switch Access**: Slint's buttons reach Android as clickable actions but not marked clickable (AccessKit), so those may skip them. I left the phone's settings alone.
- Idea (after the move): the server's `not-yours` and `gone` answers to a phone renaming records carry no words (found writing `vectors/errors/`).

## Next

1. **In flight (13 Dec, about 6:40 am):** (a) `tools/screens.py`, the screens check for Rust apps (first open, every Settings page and button, switches put back, long lists closed; variants only on an emulator, on a phone only `PLENTY_SCREENS_ON_PHONE=1` normal). A run on the Pixel 9a was going; then read its report, fix what's wrong, delete its shots (`~/.the build session/jobs/91074a2c/tmp/screens`). (b) `.github/workflows/screens.yml` runs it in CI (Slint fork fetched by SHA-256, x86_64 build, Gradle 9.8.2, emulator API 35): first run untested, watch it. (c) `plenty_shell::pickers` (Android's date and time pickers, `PlentyPickers.java`) and the sample's "Pick a date" row: built, not yet tried on the phone. Then 0.8.0 (menu, crash note, feedback, pickers, screens check, protocol vectors). Later: widgets and tiles, the shared contacts, app by app (Decisions); the 12 black-box files on Declan's PR.

## Open questions

- For a design chat: the real Plenty icon set. `plenty-ui/ui/icons` has 12 plain stand-ins (search, filter, sort, more, plus...).
