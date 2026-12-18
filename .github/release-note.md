# Plenty Core 0.32.0 (beta)

The alignment Core. Every Plenty app moves to it at once (the alignment round), from whichever Plenty Core it's on now (0.11.1 to 0.31.2), and is released as 0.22.0. It fixes what the round's reading of every app found broken or rough in more than one app, and makes the screens check honest about walks that stop early. The full list of what was asked for, and what waits for later and why, is in the inbox's `20261218 Plenty Core 0.32.0 scope 1.1.0`.

## What's new and fixed

- **Other ways to sync works in every app.** Sync with another device and Sync through a folder now open their pages in Plenty Core itself (`Nav::tap`), as Transfer between devices already did. In seven apps both rows did nothing, so pairing and folder sync couldn't be reached.
- **Transfer between devices' buttons and What's stored can't be missed any more.** Save to a folder, Share, Send to a device nearby, From a file, Scan another device's code and What's stored come to the app as one kind of tap, `Tapped::Move(Move)`, which the compiler asks every app to answer. `plenty_ui::transfer` says what each does and writes What's stored's words.
- **Your own things come back after a reinstall or on a new phone.** `Engine::sync_restoring` runs Plenty Connect's restore before every sync (no app called it, so a reinstall left your things on the old install's name). `plenty_store::StoreRestore::new` builds the restore for an app that keeps its things in `plenty-store`.
- **Records made before joining** are moved onto this phone's ids by Plenty Core: `plenty_store::rekey` (the seven new apps' own `rekey.rs`, with its tests) and `Engine::ready_to_push`, which brings down what's on the server first, so nothing is sent before.
- **The bin in backups keeps sharing.** `bin.json` carries a thing's household share and puts it back. `binfile::restore_items` brings back an app's own bin list by the same rules.
- **About:** Privacy is the last row, after Credits (Standard §8.13).
- **Large text:** first open's buttons scroll with the words, so the promise is never cut off behind them; bottom-bar labels keep a gap and grow only as far as their tab has room ("Calendar", not "Calend"); a search box's hint stays inside the box.
- **Smaller things:** Going online says "Switch off any you don't want" only when something there can be switched off; outlined pieces (chosen tiles, radio cards, picked rows) use the readable tint of the accent in dark; "N settings brought back." no longer says the app restarts; `TextBox` has `accepted` (Enter on a one-line box).
- **The screens check (`tools/screens.py`)** opens and pictures every bottom-bar tab; reports a walk that ends before Settings' last row, or never opens Privacy and security or About, as a problem (it said "Problems: None"); checks sideways from the pictures' own size and makes the screen wide when Android won't turn it; runs the app in Australian English (`PLENTY_SCREENS_LOCALE`, default `en-AU`); and takes made-up content: `PLENTY_SCREENS_BEFORE` (a script run once before the walks) and `PLENTY_SCREENS_FILES` (test photos, songs and files pushed to the emulator). It also closes an open keyboard before Back, carries on down a page from where it is after each page it opens (with one more sweep from the top), and taps a first open's button that's still below the page's end after scrolling to it.
- **Slint from one pinned source.** `tools/slint.sh` fetches the pinned Slint (checked by its SHA-256), adds the private keyboard and puts it in `slint/` beside the repository; every `Cargo.toml` names it by a relative path. No path on Declan's computer is left in a public `Cargo.toml`, and no workflow rewrites one with `sed`.
- **`CHANGES.md`**: every Plenty Core release, with what each app changes, so a move from an old Core reads one list.

## What each app changes (from 0.31.2)

1. **The submodule** at `v0.32.0`.
2. **`Tapped::Move(m)`** in the Settings tap's `match` (the compiler asks for it). Apps that already answered the words pass them on: `Tapped::Move(m) => settings_action(win, st, phone, m.id())`. Every one of the six must do something: Save (the Export everything file through `save_file`), Share (`share_files`), Nearby (`plenty_backup::lan::send` and its code), From a file (`pick_file`, then bring it in), Scan (`scan_code`, `lan::Offer::parse`, `lan::receive`, then bring it in), What's stored (a dialog from `plenty_ui::transfer::whats_stored(data_dir, &own_lines)`). Plenty Price Tracker's `crates/app/src/more.rs` does all six. An app's own `"open_phone"` and `"open_folder"` cases are no longer reached and can go; an app that offers folder sync must give the folder page from `own(settings::FOLDER)` (Talk).
3. **The restore:** sync with `Engine::new(&client, &store).sync_restoring(&plenty_store::StoreRestore::new(&store, &prefix, &COLLECTIONS))` in place of `.sync()`; it gives back the sync's report and what was restored, so an app that used the report takes its `.0` (an app with its own store implements `RestoreApp`). For the same device back after leaving and joining again, the app's `AppInfo` must send `group: plenty_shell::phone::group(..)` and `install: plenty_shell::phone::install(..)` (the server only revives a device it can match by both). Household: add the reinstall and the leave-and-join-again steps.
4. **Records made before joining** (Little Joey, Bookmarks, News, Code Scanner, Health, Find, Refuel): delete `crates/logic/src/rekey.rs`; use `plenty_store::rekey` (the same functions and names) and replace the app's own `ready` with `engine.ready_to_push(rekey::due(&store, COLLECTION, &prefix), || …on_join…)`.
5. **The bin:** an app that restores with `binfile::restore` drops any code that set a thing's share again (Find). An app that kept its bin in its own data file may bring that list back with `binfile::restore_items`.
6. **Slint:** in Build, Release and Screens replace the Slint step (curl, sha256sum, tar, `slint-private-keyboard.sh`, `sed`) with one line, `bash plenty-core/tools/slint.sh`; in `crates/app/Cargo.toml` name it `path = "../../../slint/api/rs/slint"` and `slint-build = { path = "../../../slint/api/rs/build" }`.
7. **Licence:** the workspace's `license = "GPL-3.0-only"`, as Plenty Core, F-Droid and the website say.
8. **Screens:** expect new problems where a walk stops early, Privacy and security or About are never opened, or sideways pictures are upright; fix them in the app, never by narrowing the check. A walk that reaches Settings' end takes longer (the sample's long Settings takes about two hours): give the Screens job the time it needs (`timeout-minutes`), never fewer pages. Pass the app's made-up content with `PLENTY_SCREENS_BEFORE=tools/screens-before.sh` (and test files with `PLENTY_SCREENS_FILES`) where the workflow ran it by hand. The emulator needs Android 13 or later (API 33+) for the app's language.
9. **Photos** only through Android's photo picker (`files::Pick::Image`), never the file picker, whose Recents shows people's own file names: Budget's receipts, Camera's Scan from a photo, Notes, Plants, Recipes, Wallet and Files.
10. Nothing to do for Privacy last in About, Going online's words, first open, the bottom bar or the search box: they change by themselves.

## Moving from an older Plenty Core

Apps move straight from their Core (0.11.1 to 0.31.2) to 0.32.0. Read `CHANGES.md` from your Core up: every "Apps change" line since applies. The ones most apps meet:

- **From 0.12.0 or older:** `Phone::kept` (the screen restarted in the same process keeps working).
- **From 0.13.0 or older:** `PlentyOpen` for the app-settings button and join links.
- **From 0.15.0 or older:** the manifest names `org.plentysoftware.shell.PlentyActivity` (not `android.app.NativeActivity`) and the app checks `took_new_intent` on Resume (Calculator, To Do, Weather, Wallet).
- **From 0.16.x or older:** FirstOpen's `whole-icon` for a full-colour icon; `plenty_backup::csv`'s formula guard in place of an app's own.
- **From 0.29.0 or older:** the `Tapped::Open(url) => phone.open_link(&url)` arm; the privacy round: `privacy` in `Ctx`, each app's pieces turned on (`docs/PRIVACY-ROUND.md`), `settings::App.export` matching the app's file, and the private keyboard (now inside `tools/slint.sh`).
- **From 0.30.0 or older:** any screen the app draws itself takes `padding-bottom: PlentyTheme.inset-bottom` outside its ScrollView.
- **From 0.30.1 or older:** `plenty_store::binfile` for the bin in backups (optional; see 5 above).

Everything in 0.31.2 still holds.
