# Plenty Core: status

## Tonight's instructions (Declan, 13 December 2026, going to bed)

- **Keep working through the whole of Plenty Core overnight**: finish each block, then move straight on to the next, in the plan's order.
- **The phone:** leave Stay awake on, and don't change it or any other phone setting (no text-size tests).
- **Stop-list items** (rule 13) go under Held below, then carry on with anything else. **Every decision** goes under Decisions.

## Where it's at

- **0.8.0 (beta) released** 13 Dec (`v0.8.0`): the engine, the Plenty look, every shared screen (Settings, Connect, joining, Move, the share sheet, Send once, the ⋮ menu, the crash note) and the phone's system parts (Keystore key, background work, notifications, permissions, pickers, folders, QR codes, Back, the doors between Plenty apps), every word from the Kotlin, each checked on the Pixel 9a. The screens check (`tools/screens.py`, CI's Screens workflow) walks the sample's Settings with no problems.
- 13 Dec: **the whole stack on the phone**: the sample joined a test server (Node on this computer, reached over USB with `adb reverse`) from its join screen, signing with its Keystore key over the encrypted link, and synced a note; the server shows the person and the note. Pairing, background work (also with the app closed), a picked folder for folder sync, and the family door (two Rust apps asked each other) also ran on it.
- Computer: Fedora 44, Rust 1.100.1, Java 17 (`~/opt/jdk-17`), Android SDK 36, NDK r30, Node 22; phone **Pixel 9a**. Use `~/.local/bin/android`, never `sdkmanager`. Vectors: 14 folders (now `protocol/`: 162 real calls from the black-box tests, every answer understood), 1,186 checks agree; 4 known share differences (Rust follows Node). Kotlin writer on `plenty-apps` branch `core-vectors`. Black-box: `plenty-connect` draft PR #2 (not merged until Declan reviews): 17 of 29 files moved, suite passes both ways; 12 left (paused 13 Dec for the crates: those test server modules from inside).

## Decisions made for Declan

- 14 Dec: **0.9.0 folded into 0.10.0:** it was never tagged and `main` gained the 0.10.0 work (Settings controller, glue, one-screen first open, `when`, Paste and the key tap) before the screens check finished; one release, tested as a whole. The screens check runs one job per screen (all six in one job passed the time limit).
- 14 Dec: Declan said **go** on Plenty Calculator. Order (rule 14): Plenty Core 0.9.0's last gaps (shell widget, tile, shortcuts; Move without Connect), release the beta, then Calculator on it.

- 13 Dec: **Screen toolkit: Slint**, pinned to its screen-reader changes (fidderr/slint@a7e3398, one 14 MB tarball in `~/plenty/trial-deps`) until released. Why: with them Android sees every control; best fit for the plan. Open: bold text, dialogs hiding the page for screen readers, dialogs above the keyboard. Back: done in `PlentyWindow` (13 Dec). Also (13 Dec): "merging into main" means merging a branch; Plenty Core's own commits carry on. Shared-gap rule in the working notes (rule 14) and Standard 2.4.0; guide 1.4.0 and starter 2.4.0 brought into line. Why: the guide had no rule to raise an app's Core pin; the starter's named link was stale. Also (13 Dec): `SyncSource`, `Ledger`, `FileHash` live in `plenty-model` (§4 keeps the store below sync). `SyncSource` is `pending`/`sent(mark)`/`apply`, not marks kept by sync: a change made while sending, or refused, stays waiting; a change waiting here wins over the server's copy. `DeviceKey` gains `forget` (leaving).
- 13 Dec: HTTP is `ureq` 3 with rustls on **ring** (rustls marks ring as lacking post-quantum exchange; aws-lc-rs needs cmake for Android). Revisit when building for the phone. Rust reads addresses a little more strictly than Java (`10.1`, `user@`): only ever means "use https".
- 13 Dec: Phone-to-phone and folder sync are tested Rust-to-Kotlin with `tools/interop/kotlin-phone` (the real plenty-apps sync files compiled from the clone; only `ConnectPush.deletes`, in an Android file, is stood in for, same rule). Why: the household must mix old and new phones during the move.
- 13 Dec: The shell's Java is one Android library (`crates/plenty-shell/android`: `PlentyWorker` so far, WorkManager 2.10.0 as the Kotlin apps use) with R8 keep rules for what Rust calls; notifications use Android's own `Notification.Builder` (no androidx to keep). On the Pixel 9a I allowed the **sample app's** notifications, its camera once, and its access to Documents (where it wrote and removed one test file); all the sample's own, gone when it's uninstalled; no phone setting changed. Why: to prove each piece.
- 14 Dec (for Calculator): Recycle bin in the sub-page style ("Bring it back", the Kotlin's word for "Put back"). Make it yours as the Standard 2.4.0: Theme (Light, Dark, True black; True black for new installs; Follow phone kept only if carried over), App colour, Accent, Same colours; Widgets with Widget style (Match the app, Light, Dark: my choice of values, none were given) for apps with widgets; Style, Corners, Spacing kept; Names under the tabs only with a bottom bar. Newer words in `plenty-ui/words/core.json`, never replacing the Kotlin's.
- 14 Dec: **Standing go from Declan:** anything an app being updated needs that Plenty Core lacks (screens, styling, behaviour, features) goes into Core without asking, recorded here. Apps themselves still wait for his go.
- 13 Dec: The shared contacts (`PlentyFamily`, `FamilyContacts`) and the default-app guide wait for the first of Talk, Contacts, Phone or Messages to be rewritten, then come into Core with the Rust contact model (rule 14). Why: they run on the Contacts app's own contact records; porting them now would guess at that model.
- 13 Dec: Small crates added, each for a format that needs it: `flate2` (gzip), `zip`, `ureq`+`rustls`, `qrcode` (making QR codes only; pure Rust, MIT/Apache). Region defaults are a table the Kotlin `PlentyFormatDefaults` writes on Java 17 (`vectors/region/`); Android's own locale data may differ (Australia's first day: Sunday here). To check on the phone in Phase 4.

## Held (waiting for Declan's go)

- 13 Dec, **Phase 2 against Declan's real server:** `plenty-check` joined (encrypted, key checked), synced a test record both ways in `pricetracker` (the test person's own), deleted it, then left the server altogether (`leave-server`, data to go). Restore found nothing to bring back (first install): not yet proven on the real server. The test person goes from the server on 12 January 2027 unless an admin removes them sooner.
- **For Declan (phone settings):** click-test `samples/` (the Plenty sample app is on the Pixel 9a) with TalkBack on and the largest text; also scan a real code (pairing), Export and Import everything, Copy details on the crash note, the family door between a Rust app and a Kotlin one (I didn't touch your real apps), and **Voice Access and Switch Access**: Slint's buttons reach Android as clickable actions but not marked clickable (AccessKit), so those may skip them. I left the phone's settings alone.

## Next

1. **In flight (14 Dec), Declan's go on Calculator:** **0.10.0 (beta) released** (tag v0.10.0 at efcadc7, 0.9.0 folded in; all six screens jobs green). Next Core release 0.10.1: the glue's app icons (864ac6b) and `region::currency_sign` (3f7749b), once their screens run is green. Calculator: milestone 1 and all eight of 0.20.4's tools run on the Pixel 9a (`plenty-calculator` branch `rust`; progress in its `docs/REWRITE.md`); the converter is next. Docs updated with every change.

## Open questions

- For a design chat: the rest of the Plenty icon set. Settings rows use today's 27 row icons (`tools/icons/convert.py`), except Core's own by Declan's word (14 Dec): Send feedback as an outline, a paintbrush for Make it yours, a ruler for Format, a one-colour Plenty Connect logo, and a simpler gear for Settings. Other screen icons (back, more, plus, search...) are still stand-ins.
