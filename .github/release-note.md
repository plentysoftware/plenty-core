# Plenty Core 0.28.0 (beta)

Little Joey 0.1.0's pieces, shared by the family.

- **Log only sharing** (`plenty_model::share::log_people`, `with_log`): a person can be shared a record as `<person>=log`, so they add their own entries and change or delete only those. It's read without a new `Right` value, so apps that match on `Right` work as before. The share sheet shows a Log only chip when the app gives it words.
- **The family live channel** (`plenty_sync::live`): a long poll on Plenty Connect's `/api/v1/live`, through the same signed, sealed request as sync, with backoff. It needs a server that lists `live` in its features; without one, apps sync as before.
- **Listening in the background** (the shell's `listen`, `PlentyListen`): a quiet foreground service that keeps an app listening for the live channel, started again after a restart.
- **NFC stickers** (the shell's `nfc`, `PlentyNfc`): an app's own `plenty-<app>:` sticker links, read and written.
- **Overlay** (`plenty_ui::theme::Overlay`, `apply_theme_over`): an app's own look laid over the person's theme (such as Little Joey's night look), with text kept at 4.5:1; `settings::make_it_yours_with` for an app's own colour presets.
- **The dark-mode signal** (`screen::dark_since`): the phone's dark mode, and when it came on.
- **`files::Pick::Image`:** one photo through Android's photo picker (Android 13 and up, and 11 and 12 with the picker's update; the gallery's own pick on older phones), never the file picker.

Everything in 0.27.0 still holds.
