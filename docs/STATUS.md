# Plenty Core: status

_At most 40 lines (Check fails a longer one: outside review DOC-04). Earlier rounds and releases: [`HISTORY.md`](HISTORY.md); every release's changes: [`CHANGES.md`](../CHANGES.md) and its GitHub note. Nothing is compiled on a laptop: Check and Screens run on GitHub._

## Where it's at
- **0.35.3 in its checks (branch `core-0353-r`, from `v0.35.2`):** link previews for Talk (T3: `plenty_shell::net::preview`, names out on the internet only), `fetch_outside` refusing nobody's addresses, the swipe row that swipes around a row that holds (the Slint patch, the sample's page and Screens' `swipe_check`), the switching guide's pages (X14), every exported component reviewed (ENG-04; three fixed), Core's Screens at most 40 walks at once, and the shards dealt by round 5's measured times. CHANGES.md, 0.35.3. Round 2 adds Talk's T15 (face down silences, pocket mode rings louder: `telecom::ringing_moves`) and T14 (`speech::speak_over_ring`), and `PlentyStart` (the screen's thread no longer reads the APK at start: Connect's StrictMode). Round 5: a row that leaves the app no longer ends its page's walk (an offline case that fails on round 3's walk and without the end-pull reset), and another app's "isn't responding" is waited out for up to 2 minutes, each Wait logged. Round 6: a scroll that seems to move nothing gets the screen settled and up to two more scrolls before a row search stops. Round 7: a row search goes to the page's end (80 scrolls, was 20: row 45 of Settings' 57 was never reached sideways). Round 8: the speed check's first open waits out another app's question, and a missing tab bar leaves its look and picture. Round 9: a row under a header card is pulled out before its tap, and each Back to Settings waits to show. Round 10: an end pull that moves nothing is made again inside the list. Round 11: ammonia 4.2.9 (RUSTSEC-2026-0756).
- **0.35.2 released (31 Dec) as a pre-release, `v0.35.2` on `0f766ae`:** bundle 5's Core pieces, C4's rest (the whole database encrypted with SQLCipher), the emergency sheet and the letter, DES-03, HEALTH-01, ENG-04's Lint and StrictMode, DOC-04. Check 52814266260, Sample APK 52814400488, Screens 52814406884 (75 walks, longest 98 min) and the self-test 52814429985 green on `a4a9d54`.
- **0.35.1 released (30 Dec) as a pre-release, `v0.35.1` on `c9827fc`:** what Talk was waiting on (C-T1 to C-T11) and the Messages bundle's pieces. Check 52703001617, Sample APK 52703014588, Screens 52703021763 and the self-test 52703028394 green on `b973de6`.

## C4's cipher build (0.35.2)
- rusqlite offers no cipher build without OpenSSL: SQLite3 Multiple Ciphers isn't an option, and SQLCipher's own LibTomCrypt isn't compiled by libsqlite3-sys 0.39 or 0.40 (0.41 has only a custom-provider hook set through an environment variable). So `bundled-sqlcipher-vendored-openssl`: SQLCipher 4.20.0 on SQLite 3.54.1 (rusqlite 0.43; round 1's SQLCipher 4.19 had SQLite 3.53.4, RUSTSEC-2026-0502) and OpenSSL 3.6.3, built from source for each phone type.
- The sample's arm64 APK: 46.3 MB → 51.3 MB (+5.0 MB, all in its native library; 0.35.2's new pieces are in that too). Sample APK's build: 8 min 46 s → 14 min 43 s, its first build of OpenSSL and SQLCipher (no cache yet for them). Sample APK 52703014588 (0.35.1) and 52746098948 (0.35.2, `f52a5b7`). Warm: 8 min 3 s (52814400488). Screens' prep: 22 min 44 s cold, 13 min 30 s warm on the Rust cache (round 5).

## Left for later
- **0.35.4: T12, offline numbering and places for every country** (Talk): its own piece, from libphonenumber's metadata, with a size budget and a README list of what it can't do.
- **0.35.4, for Connect:** a `SetupSteps` piece (Set-up rerun's "Walk through every option again", a stepper over every set-up choice), and a join-progress hook for "Getting your things": each app reports "1,204 of 1,330 things" while its first sync after joining runs, so Connect shows "3 of 4 apps joined" with one bar.
- **0.35.4:** settings.slint's Fixed row spoken without its empty parts (it reads "Running, ." with no value), with a test that a row without a value or a line has no stray punctuation.
- Colour emoji and the pinch, checked on the phone once Talk uses these pieces.
- Map tiles in the cache stay unsealed (the public map's pictures; Android's file encryption covers them).
- Scan's live viewfinder (CameraX under the Slint screen) goes with Scan's own list.
- Sideways, Settings › Core 0.35.0 pages alone takes about 65 minutes: splitting the sample's longest pages would shorten that shard.

## Held (waiting for Declan's go)
- Privacy round: setting the proxy once for every Plenty app; Share privately for videos and recordings; the private Wi-Fi link and Bluetooth in phone-to-phone sending (once proved on two phones).
- Required reviewers on the signing environment (every release would wait for a tap); not added.

## Click-test first
- The privacy pieces (0.30.0) on a phone: the hotspot, joining, Bluetooth, recording, the private keyboard with Gboard.
- 0.35.2's lost-phone ring and I'm OK's unlock-first button, on the test phone, once Connect and Talk use them.
- 0.35.3's swipe fix, link previews, face down, pocket mode and reading over the ring (whether Android lets the ringtone duck), in Talk on the Pixel 6a.

## Open questions
- Clock's styled ringing screen: the app's own screen through `app_screen` once unlocked, or plenty-ui drawing inside the shell's plain screen? For Clock's design round.
