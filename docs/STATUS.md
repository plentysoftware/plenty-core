# Plenty Core: status

_Kept under about 40 lines. Release history and older decisions: the inbox's progress doc (`3-Plenty-Core/20261216 Family rebuild progress 1.33.0.md`, "Plenty Core history") and each release's note on GitHub._

## Where it's at
- **0.31.2 (beta), 17 December 2026 (tag `v0.31.2` at 67ab370, PR #10; Check 50014690425 and Screens 50014687470 green in all seven variants):** three limits of the screens check (`tools/screens.py`) fixed: a choice of one is put back by tapping the one that was on before (a second tap never undid it, so the walk's last choice got saved); after a Save, a row whose words changed is found again by its name (up to the first comma, full stop or ·) when exactly one row has it; never tapped: Stop watching, Stop following, Stop sharing, Stop tracking, Unfollow, Unsubscribe, Unwatch; Back from a changed form answers Save your changes? with Don't save (also Throw away, Discard). Found by Refuel, Price Tracker and Health moving to 0.31.1.
- **0.31.1 (beta), 17 December 2026 (tag `v0.31.1` at 488bed2; Check 49989489535, the shell's Java re-run after a Maven download hiccup, and Screens 49989493773 green in all seven variants, no keyboard in any picture):** a text box takes the focus, and brings up the keyboard, only on a real tap, never after a drag or scroll that started on it (`TapToType` around every box: TextBox and the password boxes, SearchBar, WriteYourOwn, FindBar, MarkdownEditor). Apps change nothing; Little Joey can drop its workaround (rust 6a3251c) at its next Core update.
- **0.31.0 (beta), 17 December 2026 (branch `core-0310`, PRs #1 to #9, tag `v0.31.0` at fb63ae1; Check 49979024427 and Screens 49979029703 green, sideways re-run after a Maven download hiccup):** the new apps' Core branches merged, so every app builds on released Core: `health-core` (Health Connect, steps, a tile that acts, `plenty-nutrition`, Format's Energy row), `codes-core` (`plenty-codes` for Code Scanner, `handoff`, NFC tags, the beep), `refuel-core` (the shared map, ChipsWithMore, BandChart, the call budget), `find-core` (`tracking`, `presence`, `maptiles`, tel: and sms: links), `news-core` (ThingLook, `fetch_answer`, WorkManager), `talk-core` (telecom, dialpad, quiet reminders, sounding channels, `shared_contacts`), `pricetracker-core` (the `webpage` shell piece and SwitchRow's spoken label: Price Tracker 0.21.0 pins it). Also `plenty_store::binfile` with `bin.json` (the bin in backups, one shared way) and `tools/screens.py` carrying on after a form's Save. What each app changes: `.github/release-note.md`.
- **0.30.1 and 0.30.0 (17 Dec):** small phones at large text; the screens check's first-open fixes; the privacy round (`plenty-privacy`, `outside`, the shell's privacy parts) and housekeeping. **0.29.0:** Bookmarks' pieces. **0.28.0:** Little Joey's.
- **Apps and the Core they're on:** Little Joey 0.28.0, Bookmarks 0.29.0; Health, Code Scanner, Refuel, Find, News, Talk and Price Tracker on their own branch commits (now all inside 0.31.0). All nine new apps' `rust` branches are on `v0.31.1` (Refuel, Price Tracker and Health on `v0.31.2`); each moves to the newest at its next update.
- **Branches kept:** the app branches above (apps pin their commits until they move) and `screens-tool` (apps' Screens fetch `tools/screens.py` from its commits ee864bb and fcc6cc2). Delete each only once no app pins it.
- Computer: Fedora 44, Rust 1.100.1, Java 17, Android SDK 36, NDK r30; phone Pixel 9a. Nothing is compiled on the laptop: Check and Screens run on GitHub.

## Decisions made for Declan
- 17 Dec (0.31.1): the fix is a SwipeGestureHandler round each box, off while the box has the focus, rather than a TouchArea that focuses the box: Slint's own tap still places the cursor where the finger lands, and a page that scrolls still sees the drag first. Not proved by the Screens walk: a tap opening a box (the walk doesn't tap boxes); the first app on 0.31.1 checks it on the Pixel.
- 17 Dec (0.31.0): `pricetracker-core` is merged whole, webpage piece included, because Price Tracker 0.21.0 (released) pins 826a594, which carries it. `screens-tool` itself isn't merged: its screens.py fixes are already on main.
- 17 Dec (0.31.0): `find-core` held an older copy of Refuel's ChipsWithMore; `refuel-core`'s newer one (8ef99b2: chips take their own width) is kept. Conflicts elsewhere kept both sides.
- 17 Dec (0.31.0): the bin's helper is `plenty_store::binfile` (beside the store, so `plenty-backup` doesn't take on SQLite); `bin.json` adds no part to the manifest, so Choose what to bring back offers the same ticks; a bin over 16 MB is left out rather than refusing the whole file.
- 17 Dec (0.31.0): when the screens check can't open a form again after its Save, that's now a problem in its report (before, the walk stopped quietly).
- 17 Dec, Declan ("all yes"): the privacy round's design calls are accepted as written (private notifications hide the words everywhere; tap protection only while an important step is on screen; Bluetooth sending needs Android 10+ on both phones; offline mode stops Plenty Connect but still allows same-Wi-Fi sending).
- 17 Dec (`health-core`): Health Connect goes through Google's Jetpack client on every Android from 9. Not built yet: a changes token in `hconnect` (deletions come back as Health Connect's ids only).

## Held (waiting for Declan's go)
- Privacy round: setting the proxy once for every Plenty app (suggestion: through the family door, in a later Core); Share privately for videos and recordings (suggestion: blank MP4's `©xyz` in place); the private Wi-Fi link and Bluetooth in phone-to-phone sending (once proved on the Pixel 9a and an older phone).
- The test person on Declan's real server goes on 12 January 2027 unless an admin removes them sooner.

## Click-test first
- 0.31.1 in the first app that moves to it, on the Pixel: a tap on a name or date box opens it with the cursor where you tapped; a swipe that starts on a box scrolls (or does nothing on a short page) and never brings up the keyboard; Back then leaves the page.
- The new apps on 0.31.0 as each moves: its own pieces exactly as on its branch (nothing changed in them). A backup made after moving, brought into a fresh install: what was in the bin is in the bin, with its days left.
- The privacy pieces (0.30.0) on the Pixel 9a: the hotspot, joining, Bluetooth, recording, the private keyboard with Gboard.

## Next
- **Records made before joining** (17 Dec): seven new apps carry the same `crates/logic/src/rekey.rs`. Suggested home: `plenty_store::rekey::on_join(store, collection, prefix, rule)` plus `plenty_sync::Engine::ready_to_push`, with the same tests; then each app's file goes. Now possible, as every app can move to 0.31.0.
- Each app moves to 0.31.2 at its next update (0.31.0's release note lists what changes). Note: `plenty_store::binfile` doesn't keep a record's household share, so apps that share records with the household (like Find) set it again on restore.

## Open questions
- Clock's styled ringing screen (handover 5.3): the app's own screen through `app_screen` once unlocked, or plenty-ui drawing inside the shell's plain screen? For the design chat.
