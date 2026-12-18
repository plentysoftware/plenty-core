# Plenty Core 0.33.0 (beta)

**Join Plenty Connect, one way for every app.** Until now every app joined differently: some only let you paste a link, some went straight to the camera (and showed Android's false "Barcode Scanner: Sorry, the Android camera encountered a problem" when the camera was refused), and none offered the Plenty Connect already on the phone. Now Plenty Core has one flow, and every app that syncs uses it.

## What you see

- **What's already on the phone comes first.** If the Plenty Connect app, or another Plenty app, is joined on this phone, Join Plenty Connect opens on **Use Plenty Connect?**, naming the household. One tap joins as the same person and syncs your things down. Below it: **No, set it up another way**.
- **Otherwise, one page with both ways:** **Scan the QR code** and **Paste a join link** (a box with its own Paste button, then **Join**), and a line saying where the code and link come from: your Plenty Connect server's web page (Add a device), or another Plenty app's Settings › Plenty Connect.
- **The camera is asked for only when you tap Scan,** after a word on why.
- **Camera refused, or no camera:** the page stays, Paste is still there, and it says plainly that the camera wasn't allowed (or that there's no camera). Android's scanner error never shows.
- **Settings › Plenty Connect** (not joined, or when it must join again) has one **Join Plenty Connect** button that opens the same page. Its words no longer mention "the button below".
- The action button says **Join** everywhere.

## What each app must do

**Every app that syncs** (Notes, To Do, Calendar, Gallery, Files, Recipes, Voice Recorder, Budget, Weather, Wallet, Warranty, Plants, Talk, Little Joey, Health, Find, Code Scanner, Refuel, Bookmarks, News, Price Tracker):

1. Point the `plenty-core` submodule at `v0.33.0`.
2. **Slint, three lines.** In the main `.slint`: import `PlentyJoin, JoinStart` from `@plenty/plenty.slint`; add `PlentyJoin` to the `export { … }` line; put `if PlentyJoin.open: JoinStart { }` last in the window, over everything. In the window's Back: add `(PlentyJoin.open ? 1 : 0) +` to `depth`, and make the first case `if (PlentyJoin.open) { PlentyJoin.tapped("back"); }`.
3. **Rust, one line** after `slint::include_modules!()`: `plenty_ui::join_glue!(AppWindow);` It makes `join_open`, `join_back` and `join_close`.
4. **One function** that opens the flow, with the app's own join (its existing join screen):
   ```rust
   fn open_join(win: &AppWindow, phone: &'static Phone, ...) {
       let host = plenty_shell::join::ShellJoin::new(
           phone,
           &w("app_name"),
           move || client.is_joined() && !client.needs_rejoin(),
           move |link, now| { if now { join(link) } else { start_join(link) }; Ok(()) },
       )
       .with_syncs(what_this_app_syncs);
       join_open(win, Rc::new(host));
   }
   ```
   `now` is true for "Yes, use Plenty Connect" (join straight away, as today's `uc_yes` does) and false for a scanned or pasted link (show the join screen first, as today's `start_join` does).
5. **Call it** from first open's Join Plenty Connect (`fo-third` / `on_fo_join`) and from Settings: the compiler asks for `Tapped::Join` in the Settings tap's `match`; answer it with `open_join(…)`.
6. **Delete** the app's own join pieces:
   - its paste dialog (`open_link_dialog`, `link_done`, the `dialog == N` "Paste a join link" in the `.slint`), its `"paste"`, `"scan"` and `"connect_scan"` cases for joining, and its `Pick::Code` for joining (keep `Pick::Code` for pairing and Move);
   - its own "Use Plenty Connect?" (`use_connect`, `uc-yes`, `uc-no`, and the `joined_here` check at first open): the flow does it;
   - the line that strips Core's scan row (`.retain(|r| !matches!(r, Row::Action { id: "scan", .. }))`): the page now has one Join Plenty Connect row;
   - `welcome_back` can stay `None`.
7. A link opened from outside (`plentyconnect://join?…`): read it with `JoinLink::read` (it takes a pasted message with words round it too).
8. The Screens check (Core's `tools/screens.py`) now opens Settings › Plenty Connect › Join Plenty Connect, checks Scan the QR code, Paste and Join are there, says no and checks the page says so, and backs out. An app still on its own join fails it.

**The pieces for 0.22.0** (every feature an app left out "for want of Core" now has its Core piece; each is on the sample's Settings › Sample checks › Core 0.33.0 pieces):

1. **Several photos at once** (Notes' pictures, Plants' Your photos): `pick(phone, &Pick::Images(20), …)`, then `files::many(answer)` for the addresses; read each with `files::read`.
2. **Waking up to Plenty Music** (Clock): choose with `pick(phone, &Pick::Family { package: alarm::MUSIC_PACKAGE.into(), action: alarm::MUSIC_PICK.into(), extras: vec![] }, …)` and `apps::answer(…)` (`play`, `name`); check first with `apps::can_answer`. Keep the choice as Kotlin Clock did (`HandOver::to_sound`: `plentymusic:<what>`). Ring it with `Ring { hand_over: HandOver::from_sound(&sound, fade), … }`: the shell's ringing screen asks Music to play, the app's own ringing screen calls `ring::hand_over(phone)` as it opens, the alarm sound rings after 15 seconds (`HAND_OVER_WAIT_SECS`) if Music hasn't started, and a snooze pauses Music. Pick-for-result between any two Plenty apps is the same `Pick::Family`.
3. **The camera's microphone** (Camera, Settings › Video): offer `camera::Mic::offered(&kinds)` from `audio::mics(phone)`, keep `Mic::id()`, film with `camera::record_with(phone, name, path, sound, Mic::from_id(&kept))`, and say `Event::VideoMicMissing` when it comes.
4. **SMB** (Files' and Music's network folders): add the shell's `android-smb` library to the app's Gradle build (as `android-camera`), then `smb::Address::parse`, `smb::Share::open(phone, &address, user, password, false)` and `list`, `stat`, `read` (a range, for playing), `download`, `upload`, `make_folder`, `delete`, `rename`. Problems come as `smb::Problem` (`words()` for plain English). A share away from home is encrypted by itself (`smb::must_encrypt`).
5. **Add the Quick Settings tile** (Wallet, Warranty, Weather): `widget::request_tile(phone, "", |answer| …)`; on `TileAnswer::Unsupported` (Android 12 and older) say how to add it by editing Quick Settings.
6. **The number under a shared barcode picture** (Wallet): `plenty_codes::draw::words_under(&argb, width, c.caption(), 40)` before `to_png`.
7. **Open another app** (Weather's Open Plenty Maps): `apps::open(phone, "org.plentysoftware.maps", None)`. Not installed: its page in F-Droid, or plentysoftware.org's page without F-Droid (`apps::Opened` says which). Every Plenty app and F-Droid are in the shell's `<queries>` now.
8. **Forms above the keyboard**: nothing to do. `FormScreen` keeps the field being typed in, and Save, above the keyboard. Health takes out its own `PlentyTheme.keyboard` spacer.
9. **Two columns on a tablet or sideways** (Talk first, then any list-and-detail app): `ld := ListDetail { vertical-stretch: 1; showing: …; ListPane { wide: ld.wide; showing: …; list-width: ld.list-width; full-width: ld.width; full-height: ld.height; … } DetailPane { wide: ld.wide; showing: …; list-width: ld.list-width; full-width: ld.width; full-height: ld.height; empty: "…"; … } }`. Back and the window's `depth` come from `list_detail::back(wide, showing)` and `list_detail::depth`.
10. **Country maps that carry on** (Find, Refuel): `plenty_sync::download::download(&Download { http, url, to, size: Some(country.bytes), stop: Some(&stop), headers: vec![] }, &mut |done, total| …)` in a `job`; `download::so_far(to)` for "Carry on", `download::forget(to)` for Cancel.
11. **People photos** (Find's own photo): `people_photos::set(client, &jpeg)` (make it small first: `picture.fitted(256).to_jpeg(80)`), `remove`, `list` with `to_fetch` and `to_forget`, `get`. Only when `people_photos::has_photos(&hello)`.
12. **A link to a device nearby** (Bookmarks): `nearby::send_text(phone, package, title, &url)`; show `sent.plan` in `SendOnceDialog` (its other way is `files::share_text`). Another Plenty app reads a Wi-Fi link with `nearby::receive_text`.
13. **The privacy round in one call, on in every app that goes online**: delete the app's own copies (`apply_outside`, `sent_dir`, `clear_sent`, `share_switches`, `privacy_now`). At the start and before a background job: `privacy_round::start(phone.files(), pieces)` then `privacy_round::apply(&shared)`; again when `plenty_offline` or `plenty_proxy` changes (say the problem it gives). Settings' `Ctx`: `privacy: privacy_round::privacy(pieces, privacy_round::genuine(phone), now, offset)` with `pieces = privacy_round::online_pieces(shares_files)` plus the app's own. Settings action: `if privacy_round::action(id) { return; }`. `files::share_files` and `share_file` now do Share privately and plain file names themselves. Apps with their own Privacy and security page call `plenty_ui::shared::with_privacy`.
14. **Lock exports in the age format**: Your data shows Lock exports and backups under Choose what to export when the app turns on `lock_exports`. When `privacy_round::lock_exports()` is on, ask for a password with `PasswordFields` and lock the export with `privacy_round::lock_file(&path, &password)` before saving or sharing it.
15. **Dialogs**: `SendOnceDialog` has one button (Done); its other way is a row, still `main`, so nothing changes in the app. Give a dialog's only text box `takes-focus: true`. Replace the choice dialogs (`Choice` rows with Use) with `ChoiceDialog { options, chosen, picked(i) => … }`, which acts on one tap. `TagPicker`'s Enter adds or picks by itself. Settings as a tab: `SettingsPage { tab: <on its first page>; }` hides its Back. The top bar's switcher says "<mode>. Change" (Calculator may keep its "Change mode").
16. **Help and Send feedback**: the compiler asks for `Do::Help` and `Do::Feedback`. Help shows `HelpScreen { items: help::items(&own_questions) }`; its More help on the web is `actions::action("help_web", …)`, the app's page on plentysoftware.org, never GitHub. Send feedback shows `FeedbackScreen { details: feedback::details(…) }`; Email it and Report on GitHub open `feedback::Form::new(&app, &details).email(…)` and `.github(…)`, and None means "Write something first" (`plenty_core_feedback_empty`).
17. **Lock-screen words** (Talk, Find, Health, Little Joey, Calendar, and any app that wants them): `lockscreen::set_lock_screen(lockscreen::from_setting(&kept, &app_name, &plain_words))` at the start and when the setting changes. "Everything", "Your app's words when locked" or "Nothing on the lock screen".
18. **Talk**: the phone and texting roles come from RoleManager (PR #16), with `talk-core`'s `notify::show_with_reply`, `telecom::act("silence")`, `telecom::fetch_voicemail` and `widget::opened_stream`.
19. **Settings keeps its place**: nothing to do. Back returns to a Settings page where it was scrolled to.
20. **Back to the app's own colours**: nothing to do. Core answers it as a `Tapped::Set`, which every app already saves and applies. Talk's went unanswered before.
21. **Android Auto's typed search** (Music): the shell's media service (`PlentyPlaying`) is androidx's `MediaBrowserServiceCompat` now (`androidx.media:media:1.7.0`, as the Kotlin Plenty Music), so the car's keyboard search reaches the app as `playing::Event::Find(query)`: answer it with items, as for `Browse`. The session stays Android's own, under androidx's token. Browsing, playing, the buttons and "Hey Google, play …" (`Event::Search`) are unchanged. Nothing to do but answer `Find`; Music's subclass and manifest stay as they are.

**By app** (what's there today, from each app's `crates/app/src/`):

- **Notes, To Do, Calendar, Gallery, Files, Recipes, Voice Recorder, Budget, Wallet, Warranty, Plants** (`lib.rs`), **Weather** (`settings.rs`): first open's `on_fo_join` goes straight to `settings_action("scan")` (camera only, no paste): make it `open_join`. Delete `on_uc_yes`, `on_uc_no` and the first open's `joined_here` and `use_connect` block. In `settings_action`, drop `"connect_scan"` and the joining part of `"scan"` (keep `"move_scan"`), and the `"paste"` dialog for joining. `android.rs`'s `scan_code` stays for pairing and Move.
- **Talk** (`lib.rs`): `on_fo_third_pressed` opens Settings › Plenty Connect, whose words say you can paste but which only scans (`android.rs`'s `Pick::Code(w("plenty_connect_scan"))`): make it `open_join`, and delete that scan's join path.
- **Little Joey** (`lib.rs`): `on_fo_join` and first run's step 2 "Plenty Connect" radio (`s2_done`'s `2 => open_link_dialog(win)`) both become `open_join`; delete `open_link_dialog`, `link_done` and the `"paste"` case; `more.rs`'s `.retain(… id: "scan" …)` goes. The click-through found the radio joined nothing: check it opens Join Plenty Connect on the Pixel.
- **Health** (`lib.rs`, `more.rs`), **Code Scanner** (`lib.rs`, `more.rs`), **Find** (`lib.rs`, `more_pages.rs`), **Refuel** (`lib.rs`, `more.rs`), **Bookmarks** (`lib.rs`, `settings.rs`), **News** (`lib.rs`, `settings.rs`), **Price Tracker** (`screens.rs`, `more.rs`): paste only today. `on_fo_join` becomes `open_join`; delete `open_link_dialog`, `link_done`, the `"paste"` case and the `.retain(… id: "scan" …)`. Price Tracker's own `use_connect` first open (`screens.rs`) goes too. Their dialogs said Use, Save or Join: the flow says Join.
- **Calculator and Camera:** no change. They don't sync today, so they have no Join; whether they should is left to Declan.

## Not shown in CI

"Use Plenty Connect?" needs another Plenty app signed with the family key on the same phone; CI's builds carry another key, so the sample always shows Scan and Paste. The choice itself is unit-tested (`plenty_ui::join_start::first_page` and `Flow`), and wants one click-check on the Pixel with a family-signed build.

## Also

- `plenty_sync::link::JoinLink::read`: a scanned code and a pasted link (in quotes, angle brackets, or a sentence) read as the same join.
- `plenty_shell::files::Pick::Qr` and `plenty_shell::scan::Qr`: the join scanner's answer (read, cancelled, refused, no camera). `Pick::Code` and `Pick::Barcode` now check the camera first too, and answer nothing when it can't be used, so no app shows Android's scanner error any more.
- First open's step-by-step Join step says Join Plenty Connect (it said Scan the QR code).

## And 0.32.0, the alignment Core (it comes out in this release)

The alignment Core. Every Plenty app moves to it at once (the alignment round), from whichever Plenty Core it's on now (0.11.1 to 0.31.2), and is released as 0.22.0. It fixes what the round's reading of every app found broken or rough in more than one app, and makes the screens check honest about walks that stop early. The full list of what was asked for, and what waits for later and why, is in the inbox's `20261218 Plenty Core 0.32.0 scope 1.1.0`.

### What's new and fixed

- **Other ways to sync works in every app.** Sync with another device and Sync through a folder now open their pages in Plenty Core itself (`Nav::tap`), as Transfer between devices already did. In seven apps both rows did nothing, so pairing and folder sync couldn't be reached.
- **Transfer between devices' buttons and What's stored can't be missed any more.** Save to a folder, Share, Send to a device nearby, From a file, Scan another device's code and What's stored come to the app as one kind of tap, `Tapped::Move(Move)`, which the compiler asks every app to answer. `plenty_ui::transfer` says what each does and writes What's stored's words.
- **Your own things come back after a reinstall or on a new phone.** `Engine::sync_restoring` runs Plenty Connect's restore before every sync (no app called it, so a reinstall left your things on the old install's name). `plenty_store::StoreRestore::new` builds the restore for an app that keeps its things in `plenty-store`.
- **Records made before joining** are moved onto this phone's ids by Plenty Core: `plenty_store::rekey` (the seven new apps' own `rekey.rs`, with its tests) and `Engine::ready_to_push`, which brings down what's on the server first, so nothing is sent before.
- **The bin in backups keeps sharing.** `bin.json` carries a thing's household share and puts it back. `binfile::restore_items` brings back an app's own bin list by the same rules.
- **About:** Privacy is the last row, after Credits (Standard §8.13).
- **Large text:** first open's buttons scroll with the words, so the promise is never cut off behind them; bottom-bar labels keep a gap and grow only as far as their tab has room ("Calendar", not "Calend"); a search box's hint stays inside the box.
- **Smaller things:** Going online says "Switch off any you don't want" only when something there can be switched off; outlined pieces (chosen tiles, radio cards, picked rows) use the readable tint of the accent in dark; "N settings brought back." no longer says the app restarts; `TextBox` has `accepted` (Enter on a one-line box).
- **The screens check (`tools/screens.py`)** opens and pictures every bottom-bar tab; reports a walk that ends before Settings' last row, or never opens Privacy and security or About, as a problem (it said "Problems: None"); checks sideways from the pictures' own size and makes the screen wide when Android won't turn it; runs the app in Australian English (`PLENTY_SCREENS_LOCALE`, default `en-AU`); and takes made-up content: `PLENTY_SCREENS_BEFORE` (a script run once before the walks) and `PLENTY_SCREENS_FILES` (test photos, songs and files pushed to the emulator). It also closes an open keyboard before Back, carries on down a page from where it is after each page it opens (with one more sweep from the top), taps a first open's button that's still below the page's end after scrolling to it, brings the app back to the front when a row opened another app or Android's own screen, never walks the bottom bar's tabs as rows of a page (an app whose Settings is a tab), knows Plenty Core's own dialogs (Protect this file with a password? is answered No password) and marks Android's one-time Viewing full screen notice as seen.
- **Slint from one pinned source.** `tools/slint.sh` fetches the pinned Slint (checked by its SHA-256), adds the private keyboard and puts it in `slint/` beside the repository; every `Cargo.toml` names it by a relative path. No path on Declan's computer is left in a public `Cargo.toml`, and no workflow rewrites one with `sed`.
- **`CHANGES.md`**: every Plenty Core release, with what each app changes, so a move from an old Core reads one list.

### What each app changes (from 0.31.2)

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

### Moving from an older Plenty Core

Apps move straight from their Core (0.11.1 to 0.31.2) to 0.32.0. Read `CHANGES.md` from your Core up: every "Apps change" line since applies. The ones most apps meet:

- **From 0.12.0 or older:** `Phone::kept` (the screen restarted in the same process keeps working).
- **From 0.13.0 or older:** `PlentyOpen` for the app-settings button and join links.
- **From 0.15.0 or older:** the manifest names `org.plentysoftware.shell.PlentyActivity` (not `android.app.NativeActivity`) and the app checks `took_new_intent` on Resume (Calculator, To Do, Weather, Wallet).
- **From 0.16.x or older:** FirstOpen's `whole-icon` for a full-colour icon; `plenty_backup::csv`'s formula guard in place of an app's own.
- **From 0.29.0 or older:** the `Tapped::Open(url) => phone.open_link(&url)` arm; the privacy round: `privacy` in `Ctx`, each app's pieces turned on (`docs/PRIVACY-ROUND.md`), `settings::App.export` matching the app's file, and the private keyboard (now inside `tools/slint.sh`).
- **From 0.30.0 or older:** any screen the app draws itself takes `padding-bottom: PlentyTheme.inset-bottom` outside its ScrollView.
- **From 0.30.1 or older:** `plenty_store::binfile` for the bin in backups (optional; see 5 above).

Everything in 0.31.2 still holds.
