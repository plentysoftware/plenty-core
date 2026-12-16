# Plenty Core 0.30.0 (beta)

The privacy round's shared pieces, four fixes found since 0.29.0, and two fixes from Plenty Refuel's phone check.

## What's in it

- **The privacy round** (plan: `docs/PRIVACY-ROUND.md`; each app turns on only the pieces that fit it, and only those rows show):
  - a new crate, `plenty-privacy`: Share privately (takes where a photo was taken, the phone that took it and other hidden details out of JPEG, PNG, WebP, PDF and office files before they leave the app; your own copy isn't changed), plain file names, rough location (about 1 km), the file lock (the age format with a password, so locked files open with the free age tools on any computer), the clipboard timer, Keep for, What this app sent, and Is this app genuine?;
  - `plenty_sync::outside`: offline mode, and a proxy or Tor for outside services (names are looked up through the proxy, so nothing leaks around Tor); What this app sent keeps the host only, for 31 days;
  - `plenty_sync::ways`: the rules and codes for the nearby ways of sending;
  - a settings file, Move or a settings copy can only turn privacy switches on, never off, and never sets a proxy;
  - the shell: private notifications, hiding sensitive screens while the screen is recorded (Android 15), tap protection while an important step is on screen (Android 12), the private keyboard, the app's signature, sensitive copies, the private Wi-Fi link and joining it, and Bluetooth sending (Android 10 on both phones);
  - Privacy and security's new rows, What this app sent's page, and Is this app genuine? in About.
  Not yet checked on a phone.
- **Help's Plenty Software row works in every app.** Settings now answers it itself with `Tapped::Open("https://plentysoftware.org")`; before, it reached no app.
- **Music:** a headphone or car button after Android has closed the app plays, with the paused notification showing straight away.
- **Release builds:** the shell carries the R8 rule for the QR scanner itself, so apps no longer need their own.
- **A search box's keyboard** closes when you tap anywhere else, and the tap still does what it was for (a tab, a result, the map). The keyboard's Search key closes it too.
- **Your data and Transfer between devices** mention a password or Plenty Connect details only when the app's file offers them (`settings::App.export`). By default both, so every app reads as before.
- **The screens check** (`tools/screens.py`) scrolls a row out from under the bottom bar before tapping it, so the tap reaches the row, not the tab over it.
- **Checks:** the two-phones sync test no longer fails at random (the test's fault, not the sync's). The sample app's Screens build now builds as the apps do (Android 8 and up, whisper.cpp's plain build, the C++ library it needs, and the same LAME as the apps), so it links again.

## What each app changes when it updates to 0.30.0

The compiler asks for the first three.

1. In the Settings tap match, add one arm: `Tapped::Open(url) => phone.open_link(&url)`. An app's own `"plenty_software"` case, if it has one, is harmless and can go.
2. In each `plenty_ui::shared::Ctx { … }`, add `privacy: Default::default()` (or the app's own privacy pieces).
3. In any `settings::App { … }` built without `..Default::default()`, add `export: Default::default()`. An app whose export file has no password or no Plenty Connect details sets `export: Export { password, connect }` to match.
4. In each build workflow, after Slint is downloaded, run `plenty-core/tools/slint-private-keyboard.sh "$RUNNER_TEMP/slint"` (the private keyboard; without it nothing breaks, the keyboard just isn't asked).
5. Only for apps that turn on Offline mode, a proxy or What this app sent: call `plenty_sync::outside::set` and `set_recorder` at start.
6. Optional: remove the app's own R8 `-dontwarn` rule for zxing's ScanContract (the shell has it now).

Everything in 0.29.0 still holds.
