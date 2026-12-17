# Plenty Core 0.31.0 (beta)

The new apps' own Plenty Core pieces come home: until now Health, Code Scanner, Refuel, Find, News, Talk and Price Tracker were each built on a Plenty Core branch of their own. Now every app builds on a released Plenty Core. Also: the screens check carries on after a form's Save, and the recycle bin goes into backups in one shared way.

## What's in it

- **Plenty Health's pieces:** Health Connect (reading and writing health records on Android 9 and newer), the phone's own step counter, a Quick Settings tile that does its job without opening the app (Add water), the Australian food list and Open Food Facts (`plenty-nutrition`), and Format's Energy row (kilojoules or Calories; kilojoules in Australia and New Zealand unless chosen).
- **Plenty Code Scanner's pieces:** what a code holds, GS1 numbers, designed codes and label sheets, link checks and NFC tags (`plenty-codes`); handing a code's Wi-Fi, contact or event to the phone's own screens; a short beep when a code is read; the NFC and Wi-Fi settings pages; the code-scan icon.
- **Plenty Refuel's pieces:** the shared map (MapLibre: pins with labels, clusters, the credit line, Go to my location), starred chips with an Other menu (held and dragged into order), numbers with units in a row, the band chart, and a call budget for free services that limit how often they're asked.
- **Plenty Find's pieces:** location all the time (the location service, significant motion, proximity alerts), whether the person is using the phone, map tiles from the household's own Plenty Connect, and Call and Message links that open the phone's dial and messages screens without calling or sending anything.
- **Plenty News' pieces:** a colour and icon for each thing (13 colours, 48 icons, the picker), polite feed checks that remember what was already seen and wait when a site asks, background work only on Wi-Fi or while charging, tracking pixels and `ref_src` taken out. Feed checks go through offline mode and the proxy like every other outside fetch.
- **Plenty Talk's pieces:** calls, call screening and texts through the phone's own telecom service, the dialpad, picture messages, missed calls, quiet reminders and notification channels with their own sound, the phone's emergency information, and the household's shared contacts kept as private contacts.
- **Plenty Price Tracker's pieces** (0.21.0 is built on them): a web page read out of sight, one shown on screen with the app's one button, and whether the phone is on Wi-Fi; a switch row can say what its switch is for.
- **The recycle bin in backups, one shared way** (Declan, 17 December): `plenty_store::binfile` writes the store's bin into the backup's `bin.json`, and puts it back into the bin with each thing's own deletion day: never live, nothing already on the phone changed, and anything binned 30 days ago or more left out. A backup without it (an older one) simply has no bin to bring back.
- **The screens check carries on after a form's Save.** Save rightly closes a form and goes back to the page it came from; the check used to lose its place there (Refuel's Your cars, Find's Keep history for, Health's About you). It now opens the form again and checks the rest of it. If it can't, that's reported as a problem rather than skipped quietly.

## What each app changes when it moves to 0.31.0

- **Every app:** point the `plenty-core` submodule at `v0.31.0`. If its Screens workflow fetches `tools/screens.py` from a fixed commit (`CORE_SCREENS`, from the `screens-tool` branch), point that at `v0.31.0` too, or use the submodule's own copy.
- **Apps still on 0.29.0 or older, or on their own branch from it** (Health, Code Scanner, Refuel, Find, News, Talk, Price Tracker, Little Joey, Bookmarks): 0.30.0's changes apply as well. Add `Tapped::Open(url) => phone.open_link(&url)` (the compiler asks for it), `privacy: Default::default()` in `Ctx` (or the app's privacy pieces), `export: Default::default()` in a full `settings::App`, and run `tools/slint-private-keyboard.sh "$RUNNER_TEMP/slint"` after downloading Slint.
- **Apps that keep the bin inside their own data file** (the new apps did this on their `rust` branches, 17 December): write it with `plenty_backup::everything::bin_part(|| plenty_store::binfile::write(&store, COLLECTIONS, now).map_err(|e| e.to_string()))` and bring it back with `plenty_store::binfile::restore(&store, bytes, COLLECTIONS, now)` when `opened.bin()` has one. Keep reading the bin from the app's own data file for backups made before the move.
- **Plenty Code Scanner:** use Plenty Core's `plenty_crypto::container` for locked files instead of its own copy of the format.
- **An app that builds `plenty_ui::region::Choices` field by field** adds `energy` (or ends with `..Default::default()`). No app does today.
- **Nothing else changes for people:** the pieces each app already used are the same code it was built on.

Everything in 0.30.1 still holds.
