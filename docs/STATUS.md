# Plenty Core: status

_At most 40 lines (Check fails a longer one: outside review DOC-04). Earlier rounds and releases: [`HISTORY.md`](HISTORY.md); every release's changes: [`CHANGES.md`](../CHANGES.md) and its GitHub note. Nothing is compiled on a laptop: Check and Screens run on GitHub._

## Where it's at
- **0.35.5 in its checks (branch `core-0355`, from `v0.35.4`):** every store sealed on the phone by default for everyone (`data_lock::is_on`), a Keystore key lost for good handled without losing anything (`PlentySecret.dataKeyState`, `plenty_store::datakey`, `Store::start_again`: the old copy kept whole until removed in Your data; `apply_data_lock_checked`), its open-time cost measured by Check, SECURITY.md's "What's sealed on the phone"; the restore check's "log" store kind; TopBar's big title folding at 72 px and unfolding at 4 px; Restore and Household waiting for the test server; Android's Back leaving Set-up, rerun. Round 1 (`bbc459a`) green: Check 53247531856, Sample APK 53247538897, Screens 53247542144 (78 of 78), self-test 53247554567. Round 2 (`5755823`): Check and Sample APK green; 7 Screens walks and 1 self-test walk failed on the new rerun check's tap (the top bar's Back taken for the foot's), fixed in round 3.
- **0.35.4 released (2 Jan 2027) as a pre-release, `v0.35.4` on `e979440`:** T12, Where's this number from? (`plenty-numbers`, libphonenumber 9.0.46 offline), Settings › Set-up, rerun (Connect's A14), the join-progress hook (Connect's A23), every Settings row spoken without its empty parts, the Screens snapshot step that can't hang, and rows stepped back to from a page's end. Check 53226201993, Sample APK 53226210478, Screens 53226220305 (78 of 78) and the self-test 53226228758 green.
- **0.35.3 released (1 Jan 2027) as a pre-release, `v0.35.3` on `bfa810c`:** link previews for Talk, the swipe row around a row that holds, the switching guide (X14), every exported component reviewed (ENG-04), and Screens fairer to the apps and to itself. Check 53144627918, Sample APK 53144640227, Screens 53144644661 (78 of 78) and the self-test 53144648780 green.
- **0.35.2 released (31 Dec) as a pre-release, `v0.35.2` on `0f766ae`:** bundle 5's Core pieces, C4's rest (the whole database encrypted with SQLCipher), the emergency sheet and the letter, DES-03, HEALTH-01, ENG-04's Lint and StrictMode, DOC-04. Check 52814266260, Sample APK 52814400488, Screens 52814406884 (75 walks, longest 98 min) and the self-test 52814429985 green on `a4a9d54`.

## C4's cipher build (0.35.2)
- rusqlite offers no cipher build without OpenSSL: SQLite3 Multiple Ciphers isn't an option, and SQLCipher's own LibTomCrypt isn't compiled by libsqlite3-sys 0.39 or 0.40 (0.41 has only a custom-provider hook set through an environment variable). So `bundled-sqlcipher-vendored-openssl`: SQLCipher 4.20.0 on SQLite 3.54.1 (rusqlite 0.43; round 1's SQLCipher 4.19 had SQLite 3.53.4, RUSTSEC-2026-0502) and OpenSSL 3.6.3, built from source for each phone type.
- The sample's arm64 APK: 46.3 MB → 51.3 MB (+5.0 MB, all in its native library; 0.35.2's new pieces are in that too). Sample APK's build: 8 min 46 s → 14 min 43 s, its first build of OpenSSL and SQLCipher (no cache yet for them). Sample APK 52703014588 (0.35.1) and 52746098948 (0.35.2, `f52a5b7`). Warm: 8 min 3 s (52814400488). Screens' prep: 22 min 44 s cold, 13 min 30 s warm on the Rust cache (round 5).

## Left for later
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
- 0.35.4's Where's this number from? in Talk's call details and unknown senders; the set-up rerun and Getting your things in Connect (with two apps joining), on the Pixel 6a.

## Open questions
- Clock's styled ringing screen: the app's own screen through `app_screen` once unlocked, or plenty-ui drawing inside the shell's plain screen? For Clock's design round.
