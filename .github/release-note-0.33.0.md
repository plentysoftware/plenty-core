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

Everything in 0.32.0 still holds.
