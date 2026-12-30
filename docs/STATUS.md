# Plenty Core: status

_At most 40 lines (Check fails a longer one: outside review DOC-04). Earlier rounds and releases: [`HISTORY.md`](HISTORY.md); every release's changes: [`CHANGES.md`](../CHANGES.md) and its GitHub note. Nothing is compiled on a laptop: Check and Screens run on GitHub._

## Where it's at
- **0.35.2 in its checks (branch `core-0352`, from `v0.35.1`):** bundle 5's Core pieces (widgets N2 and T29, tiles and shortcuts C6, statistics bars T26, the viewfinder T18, Send my settings C14, the form field's × and the people row's icon, the lost phone's ringing screen K10, I'm OK asking for the unlock first X13, one My card through the door CODE-S-01), C4's rest (the whole database encrypted with SQLCipher, kept files and thumbnails sealed, the shared folder emptied), the emergency sheet and the admin's letter (K15, K18, pulled in from 0.35.3), list bottom padding (DES-03), the safety page (HEALTH-01), Android Lint failing Check and StrictMode in debug builds (ENG-04), and this 40-line STATUS (DOC-04). CHANGES.md, 0.35.2. **Green on `a4a9d54` (round 5):** Check 52814266260, Sample APK 52814400488, Screens 52814406884 (75 walks, longest 98 min) and the self-test 52814429985.
- **0.35.1 released (30 Dec) as a pre-release, `v0.35.1` on `c9827fc`:** what Talk was waiting on (C-T1 to C-T11) and the Messages bundle's pieces. Check 52703001617, Sample APK 52703014588, Screens 52703021763 and the self-test 52703028394 green on `b973de6`.
- **0.35.0 released (29 Dec) as a pre-release, `v0.35.0` on `83d2c2e`:** bundle 3 of the work plan (instant sync, Undo, clashes, the privacy pages, App lock's waits, the data lock for records).

## C4's cipher build (0.35.2)
- rusqlite offers no cipher build without OpenSSL: SQLite3 Multiple Ciphers isn't an option, and SQLCipher's own LibTomCrypt isn't compiled by libsqlite3-sys 0.39 or 0.40 (0.41 has only a custom-provider hook set through an environment variable). So `bundled-sqlcipher-vendored-openssl`: SQLCipher 4.20.0 on SQLite 3.54.1 (rusqlite 0.43; round 1's SQLCipher 4.19 had SQLite 3.53.4, RUSTSEC-2026-0502) and OpenSSL 3.6.3, built from source for each phone type.
- The sample's arm64 APK: 46.3 MB → 51.3 MB (+5.0 MB, all in its native library; 0.35.2's new pieces are in that too). Sample APK's build: 8 min 46 s → 14 min 43 s, its first build of OpenSSL and SQLCipher (no cache yet for them). Sample APK 52703014588 (0.35.1) and 52746098948 (0.35.2, `f52a5b7`). Warm: 8 min 3 s (52814400488). Screens' prep: 22 min 44 s cold, 13 min 30 s warm on the Rust cache (round 5).

## Left for later
- Colour emoji and the pinch, checked on the phone once Talk uses these pieces.
- Map tiles in the cache stay unsealed (the public map's pictures; Android's file encryption covers them).
- Scan's live viewfinder (CameraX under the Slint screen) goes with Scan's own list.
- X14's guide pages (0.35.3).
- 0.35.3 first: Core's own Screens at most 40 walks at once (`max-parallel`), so the apps keep runners.

## Held (waiting for Declan's go)
- Privacy round: setting the proxy once for every Plenty app; Share privately for videos and recordings; the private Wi-Fi link and Bluetooth in phone-to-phone sending (once proved on two phones).
- Required reviewers on the signing environment (every release would wait for a tap); not added.

## Click-test first
- The privacy pieces (0.30.0) on a phone: the hotspot, joining, Bluetooth, recording, the private keyboard with Gboard.
- 0.35.2's lost-phone ring and I'm OK's unlock-first button, on the test phone, once Connect and Talk use them.

## Open questions
- Clock's styled ringing screen: the app's own screen through `app_screen` once unlocked, or plenty-ui drawing inside the shell's plain screen? For Clock's design round.
