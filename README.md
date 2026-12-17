# Plenty Core

The Rust workspace every [Plenty Software](https://plentysoftware.org) app and the Plenty Connect server are built on: sync, the encrypted link, backups, the shared data shapes, storage on the phone and the Plenty look, written once and used on Android, iPhone and the server.

**Status: 0.31.2 (beta).** Sixteen Plenty apps are rebuilt on it and released as betas on GitHub and F-Droid (Calculator, Clock, To Do, Weather, Wallet, Warranty, Budget, Notes, Recipes, Plants, Voice Recorder, Gallery, Music, Camera, Files and Calendar), and so are the Plenty Connect server and app. Since 0.31.0 the new apps' pieces are here too (Little Joey, Bookmarks, Health, News, Code Scanner, Refuel, Find, Talk and Price Tracker), so every app builds on a released Plenty Core. 0.31.1 makes every text box open the keyboard only when it's tapped, never after a scroll or drag that started on it; 0.31.2 makes the screens check walk further through forms. Each kept its app ID, its data and everything it did. Each app moves to the newest Plenty Core at its next update; they all line up at 1.0, when the apps leave beta.

## What's in it

| Crate | What it does |
|---|---|
| `plenty-model` | The shared data shapes: records, ids, shares |
| `plenty-crypto` | Signing, sealing and the encrypted link, the same as Plenty Connect protocol v1; locked files; App lock's PIN and pattern |
| `plenty-protocol` | Every request and answer the Plenty Connect server knows, each problem in plain words |
| `plenty-sync` | Syncing with Plenty Connect, phone to phone and through a folder; the family door between Plenty apps |
| `plenty-backup` | Backups, Export everything, and Transfer between devices |
| `plenty-store` | Storage on the phone, the 30-day recycle bin, and reading what the old Kotlin app left behind |
| `plenty-ui` | The Plenty look: every shared screen (Settings, Make it yours, first open, the recycle bin, joining, Switch to, tool screens, App lock, choosing several in a list), the words and the icons |
| `plenty-shell` | The one small piece that reaches the phone's system: the Keystore, notifications, background work, pickers, sharing, widgets, the Quick Settings tile and shortcuts, the fingerprint prompt |
| `plenty-testkit` | Test vectors and a test server |

`samples/` holds a sample app that uses every piece, for checking on a phone.

## Building and checking

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

GitHub Actions also builds the Android sample and runs the screens check, which goes through first open and every Settings page and button on six screens: normal, large text, a small phone, a tablet, sideways, and dark.

## Read more

- [In plain words](docs/PLENTY-CORE-PLAIN.md)
- [The plan](docs/PLAN.md)
- [The guide](docs/PLENTY-CORE.md)
- [What the screens do differently from today's apps](docs/UI-CHANGES.md)
- [The shell: every system call and why it can't be Rust](docs/SHELL.md)
- [Releasing an app rebuilt on Plenty Core](docs/APP-RELEASE.md)
- [The Plenty Software Standard, edition 2](docs/PLENTY-SOFTWARE-STANDARD-EDITION-2.md)

## Thanks

Plenty Core stands on these open-source projects: [Slint](https://slint.dev) (the screens), [rusqlite](https://github.com/rusqlite/rusqlite) and SQLite, [RustCrypto](https://github.com/RustCrypto) (aes-gcm, hkdf, hmac, p256, pbkdf2, sha1, sha2), [rustls](https://github.com/rustls/rustls) and [ureq](https://github.com/algesten/ureq), [serde](https://serde.rs) and serde_json, [zip](https://github.com/zip-rs/zip2) and [flate2](https://github.com/rust-lang/flate2-rs), [qrcode](https://github.com/kennytm/qrcode-rust), [jni](https://github.com/jni-rs/jni-rs) and [android-activity](https://github.com/rust-mobile/android-activity), [base64](https://github.com/marshallpierce/rust-base64), [rand_core](https://github.com/rust-random/rand), [thiserror](https://github.com/dtolnay/thiserror) and [zeroize](https://github.com/RustCrypto/utils). The shared map uses [MapLibre Native](https://github.com/maplibre/maplibre-native), Health Connect goes through Android Jetpack's [Health Connect client](https://developer.android.com/jetpack/androidx/releases/health-connect), and designed codes are drawn with [resvg](https://github.com/linebender/resvg).

Free software under the GPL-3.0. © 2026 Plenty Software.
