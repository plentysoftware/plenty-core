20261217 · Privacy round plan · 1.1.0

# The privacy round: Plenty Core's shared pieces

_Branch `privacy-core` (from `main` 0.28.0). From the privacy feature map 1.0.0 (14 December 2026) and Declan's
answers P1 to P4 (`20261216 New apps and privacy answers 1.2.0.md`, rows 11 to 14). One Plenty Core release carries
the pieces; **each app turns on only the pieces that fit it** (P1: "a camera app doesn't need a URL cleaner"). No app
changes in this round: each picks its pieces up at its next update._

## What's not in this round

- **Plenty Protect's own tools** are dropped (P2). Scam call and text checks are Plenty Talk's (already built on
  `talk-core`). Code Scanner keeps its own check for scanned links (`plenty-links::check`, below).
- **The editors** (photo redactor, watermark maker, audio redactor) stay with their apps' design chats (Gallery, Voice
  Recorder); not shared pieces yet.
- **End-to-end for everything**, the recovery key and passkeys need their own Plenty Connect design (map, last page).

## The pieces

Each switch is a setting kept in the app's settings file (the Kotlin `Prefs` style). "Shown" means the row appears in
Settings › Privacy and security only when the app turns that piece on (`plenty_ui::privacy::Pieces`).

| Piece | Core home | Setting key · start (P4) | Apps that get it (map, P1) |
|---|---|---|---|
| Share privately: strip location and hidden details from pictures (JPEG, PNG, WebP), PDFs and office files (Word, Excel, PowerPoint, OpenDocument) | `plenty_privacy::strip` | `plenty_share_privately` · **on** | Gallery, Camera, Files, Voice Recorder, Warranty, Wallet, Little Joey, Plants, and every app that shares files or pictures: Notes, Budget, Recipes, Talk (picture messages), Health (the doctor's summary) |
| Plain file names when sharing (`IMG_20261214_183012.jpg` goes out as `photo-1.jpg`) | `plenty_privacy::names` | `plenty_plain_names` · **on** | The same apps as Share privately |
| Rough location for outside services (rounded to about a suburb) | `plenty_privacy::rough` | `plenty_rough_location` · **on** | Weather, Refuel (and Maps when it's rewritten) |
| Clipboard clear after copying something sensitive | `plenty_privacy::clipboard`; the shell's `files::copy_sensitive`, `files::clear_copied` | `plenty_clipboard_clear_ms` · **60 000** (1 minute; 0 is never) | Wallet, Code Scanner, Notes |
| Private notifications ("New message" only, no names or details) | the shell's `lockscreen` and `notify` | `plenty_private_notifications` · **off** | Talk (Messages), Find, Health (cycle notifications always private), Little Joey, Calendar |
| Lock exports and backups with a password, in the open `age` format | `plenty_privacy::lock` (the `age` crate) | `plenty_lock_exports` · **off** (offered with a strength meter, not forced) | Every app with Your data's Export; the file lock itself in Files, Notes (locked notes out as locked files), Gallery (locked album), Voice Recorder |
| Offline mode: stops every outside connection, Plenty Connect included | `plenty_sync::outside` | `plenty_offline` · **off** | Every app that goes online (Plenty Connect or an outside service) |
| Use a proxy or Tor (Orbot): outside services only, never the household's own Plenty Connect | `plenty_sync::outside` | `plenty_proxy` · **off** (empty) | Apps with outside services: Weather, Refuel, Recipes, News, Music, Price Tracker, Bookmarks, Calculator (rates), Plants, Warranty (Find my product) |
| Keep for: clean up piled-up things after a set time; search history off | `plenty_privacy::keep` (the rule; each app clears its own) | `plenty_keep_for_days` · **off** (0) | Talk (call log, messages), Find (location history), Music (listening history), News (read articles), and every app that remembers searches |
| What this app sent: every outside address reached this month, how often and when, nothing personal | `plenty_privacy::sent`, recorded by `plenty_sync::outside` | always there | Every app with outside services (the same list as the proxy) |
| Is this app genuine? (the app's signature against the Plenty app key) | `plenty_privacy::genuine`; the shell's `signer::digests` | always there (About) | Every app |
| Hide while the screen is shared or recorded (Android 15 and newer) | the shell's `shield` (and `screen`) | always on | Every app, on its sensitive screens: Wallet's ID cards, locked notes, Health, Files' Safe folder, Gallery's locked album, Bookmarks' locked folders, App lock, any password box, pairing QR codes |
| Tap protection on important buttons (taps ignored while another app draws over the screen) | the shell's `shield::guard_taps` | always on | Every app, while a dangerous or paying step is on screen (Delete for good, Allow, Pay, Join) |
| Private keyboard (the keyboard doesn't learn what's typed) | the shell's `shield::private_keyboard`, with Slint's text box patched (`vendor/slint-private-keyboard.patch`) | always on in sensitive boxes | Every app with a password box; Wallet (card numbers), Notes (private notes), Health, Budget (account numbers) |
| Sending to a nearby phone without shared Wi-Fi (P3): a private Wi-Fi link, then Bluetooth (up to 500 MB, warned each time) | the shell's `hotspot`, `wifi_join`, `bluetooth` (Bluetooth LE, found by a token in the QR code); the rules and codes in `plenty_sync::ways` | none (offered when same Wi-Fi fails) | Every app that sends to a device nearby (Move, pairing, phone-to-phone sync) |
| Link cleaner and link safety check (already built) | `plenty-links` (`clean`, `check`) on branch `bookmarks-core`, released with Bookmarks | none | Cleaner: Talk (Messages), News, Notes, Code Scanner, Recipes, Price Tracker, Bookmarks. Safety check: Talk, Code Scanner, News |
| Locked containers sealed end to end (already built) | `plenty_crypto::container` on `bookmarks-core` | none | Bookmarks' locked folders; later Wallet's ID cards and Gallery's locked album |

## How an app takes a piece

1. It lists the pieces it turns on in `plenty_ui::shared::Ctx::privacy` (`Pieces`); only those rows show.
2. Its settings file starts with P4's values (`plenty_privacy::switches::DEFAULTS`); `plenty_backup::settings::privacy_rules`
   keeps a crafted file from turning a protection off or setting a proxy (this phone only).
3. It calls the piece where it acts: `strip` and `names` before sharing, `rough` before an outside request,
   `outside::set` at start and whenever the switches change, `copy_sensitive` then `ClipTimer`, `lockscreen::set`.

## Passes on `privacy-core`

1. This plan (docs only).
2. The Rust pieces with tests: `plenty-privacy` (new crate), `plenty_sync::outside`, `plenty_sync::ways`, the backup
   rules.
3. The shell parts: `lockscreen` with `notify`, `shield`, `signer`, clipboard, `hotspot`, `wifi_join`, `bluetooth`.
4. The Settings rows in plenty-ui's Privacy and security page, each shown only when the app turns its piece on.

No version raise, no merge into `main`, no tag: the release is the main session's.

## Where it stands (17 December 2026, 1.1.0)

- **All four passes are on `privacy-core`.** Every piece in the table has its Core home and tests; GitHub's Check
  builds the Rust, clippy for Android and the shell's Java.
- **Not yet on the Pixel 9a:** the private Wi-Fi link, joining it, Bluetooth (and its real speed, which sets the
  500 MB limit), hiding while recorded, tap protection and the private keyboard.
- **Held, each with a suggestion in Core's STATUS:** one proxy setting for every Plenty app; Share privately for
  videos and recordings; wiring the private Wi-Fi link and Bluetooth into phone-to-phone sending and its "Couldn't
  reach the other device" screen.
- **What each app adds at its next update:** its `Pieces` in `Ctx::privacy`, `outside::set` and `set_recorder` at
  start, `tools/slint-private-keyboard.sh` after downloading Slint, and the calls where each piece acts.
