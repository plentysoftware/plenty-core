# Plenty Core 0.6.0 (beta)

The parts that reach the phone's own system, so a Rust app can do everything today's apps do. Nothing changes for anyone using the apps yet; no app uses it so far.

**What's new**
- **Pairing your phones**: the Pair a phone page and the check of the six digits, with today's words. On a Pixel 9a the sample app paired using the Rust handshake.
- **Working in the background**: syncs and scheduled backups can run on their own, even with the app closed (Android starts it for the job).
- **Notifications and permissions**: notifications (a tap opens the app), and asking for a permission with Android's own question; the Permissions page shows what's allowed.
- **Files and folders**: Android's own pickers for a file or a folder, and a picked folder works for syncing through a folder (on the Pixel 9a the sample wrote, read back and removed a file in one).
- **Scanning QR codes**: the same scanner and words as today's apps.
- **Join once for the whole phone**: the door between Plenty apps, at the same address and with the same rules as today's apps, so new and old apps can join and sync together. Two Rust apps asked each other through it on the Pixel 9a.
- **Messages on Settings pages**: "Saved", "Paired with…" and problems now show over any Settings page, as today's apps do.

**Not yet:** buttons on notifications, sharing a file (sharing words works), widgets and Quick Settings tiles, and the Back button.
