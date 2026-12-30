# Plenty Core

The Rust workspace every [Plenty Software](https://plentysoftware.org) app and the Plenty Connect server are built on: sync, the encrypted link, backups, the shared data shapes, storage on the phone and the Plenty look. We write each of these once and use it on Android, iPhone and the server.

**Status: 0.35.1 (beta), in its checks: what Plenty Talk was waiting on (voice messages, the SIM's subscription, chat bubbles, long batches, dialogs sideways, a question inside an answer, Hide from screenshots kept off, each window's first frame, Settings rows that fit, App lock's PIN checked alone) and the Messages pieces (the media grid, link previews, the swipe row, the voice message, text size by pinch, reactions and the any-emoji sheet, suggestion chips, a look for one person). 0.35.0 (released 29 Dec): the foundations: instant sync, sync settings, the delete brake, sync clashes, change history and Undo, What's new, Simple mode, Plenty Connect's privacy pages and the data on the phone sealed.**

There are 32 apps in the family list (`crates/plenty-model/family.toml`), counting the three Kotlin apps Plenty Talk replaced. 0.32.0's work came out as 0.33.0 (there is no `v0.32.0` tag). Each app keeps its app ID, its data and everything it did; they all line up at 1.0, when the apps leave beta.

## What's in it

| Crate | What it does |
|---|---|
| `plenty-audio` | Sound: WAV, our own FLAC encoder, MP3 with LAME, reading every common format, and sound made ready for writing down speech |
| `plenty-backup` | Backups, Export everything, Transfer between devices, and the rules for settings coming in |
| `plenty-cast` | Casting to a TV on the home Wi-Fi without Google: FCast and Chromecast's own player, through FUTO's FCast sender library (not yet tested on a real TV) |
| `plenty-codes` | QR codes and barcodes in pictures and camera frames; what a code holds; making and drawing codes |
| `plenty-crypto` | Signing, sealing and the encrypted link (Plenty Connect protocol v1); locked files; App lock's PIN and pattern |
| `plenty-links` | Links: tracking bits taken out, a link saved twice found, a page's details, readable copies, bookmark files |
| `plenty-ml` | Small picture models on the phone, with their models pinned |
| `plenty-model` | The shared data shapes (records, ids, shares) and the one family list, `family.toml` |
| `plenty-nutrition` | Food and nutrients, with the Australian food list |
| `plenty-ocr` | Reading text in pictures on the phone (receipts, recipes, the camera) |
| `plenty-pdf` | Writing PDFs, and page work on a PDF |
| `plenty-photo` | Photos and videos as files: their kinds and details, with the place a photo was taken removed on request |
| `plenty-player` | Playing a list of songs: gapless, crossfade, the queue |
| `plenty-privacy` | The privacy round's pieces: Share privately, rough location, the file lock, the clipboard timer |
| `plenty-protocol` | Every request and answer the Plenty Connect server knows, each problem in plain words |
| `plenty-shell` | The one small piece that reaches the phone's system: the Keystore, notifications, background work, permissions, pickers, sharing, widgets, the camera, calls |
| `plenty-store` | Storage on the phone, the 30-day recycle bin, and taking over what an app's Kotlin version left behind |
| `plenty-sync` | Syncing with Plenty Connect (one round for every app), joining, phone to phone and through a folder; the family door between Plenty apps |
| `plenty-testkit` | Test vectors and a test server, for tests only |
| `plenty-transcribe` | Writing down what's said, on the phone |
| `plenty-ui` | The Plenty look: every shared screen and piece (Settings, first open, joining, menus, the top bar, lists and tiles, search, the call screens), the words and the icons |
| `plenty-web` | Reading web pages a person gives an app (recipes, product pages) |

`samples/` holds a sample app that uses every piece, for checking on a phone.

## Building and checking

Every check runs on GitHub. Check, on every push:

```
cargo fmt --all -- --check
python3 tools/family.py --check
python3 tools/docs_check.py
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

with the native parts, the shell's Java and the sample built for Android. Screens builds the sample and walks first open and every Settings page and button on seven screens: normal, large text, a small phone, a small phone with large text, a tablet, sideways, and dark. The layout check joins it in 0.34.1.

## Read more

- [In plain words](docs/PLENTY-CORE-PLAIN.md)
- [The guide](docs/PLENTY-CORE.md)
- [The shell: every system call and why it can't be Rust](docs/SHELL.md)
- [Where it's at](docs/STATUS.md)
- [What changed in each release](CHANGES.md)
- [The plan for the move to Rust](docs/PLAN.md)
- [What the screens do differently from the Kotlin apps](docs/UI-CHANGES.md)
- [Releasing an app rebuilt on Plenty Core](docs/APP-RELEASE.md)

The Plenty Software Standard and the app layout sheet are kept with Plenty Software's standards; the copies that were here are pointers now.

## Thanks

Plenty Core stands on these open-source projects: [Slint](https://slint.dev) (the screens), [rusqlite](https://github.com/rusqlite/rusqlite) and SQLite, [RustCrypto](https://github.com/RustCrypto) (aes-gcm, hkdf, hmac, p256, pbkdf2, sha1, sha2), [rustls](https://github.com/rustls/rustls) and [ureq](https://github.com/algesten/ureq), [serde](https://serde.rs) and serde_json, [zip](https://github.com/zip-rs/zip2) and [flate2](https://github.com/rust-lang/flate2-rs), [qrcode](https://github.com/kennytm/qrcode-rust), [jni](https://github.com/jni-rs/jni-rs) and [android-activity](https://github.com/rust-mobile/android-activity), [base64](https://github.com/marshallpierce/rust-base64), [rand_core](https://github.com/rust-random/rand), [thiserror](https://github.com/dtolnay/thiserror) and [zeroize](https://github.com/RustCrypto/utils). The shared map uses [MapLibre Native](https://github.com/maplibre/maplibre-native), Health Connect goes through Android Jetpack's [Health Connect client](https://developer.android.com/jetpack/androidx/releases/health-connect), designed codes are drawn with [resvg](https://github.com/linebender/resvg), and the shell's camera scanner for QR codes is [zxing-android-embedded](https://github.com/journeyapps/zxing-android-embedded) (Apache-2.0) with [ZXing](https://github.com/zxing/zxing) (Apache-2.0).

Free software under the GPL-3.0-or-later. © 2026 Plenty Software.
