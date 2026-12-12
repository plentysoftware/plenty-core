# Plenty Core 0.3.0 (beta)

The first of the screens, and the first piece that reaches the phone's own system. Nothing changes for anyone using the apps yet; no app uses it so far.

**What's new**
- **The Plenty look** (`plenty-ui`): the colours worked out from Make it yours and Accessibility (light, dark and true black; the accent made readable on every page; high contrast, bold text, bigger buttons), every region's formats (dates, 12- or 24-hour time, units, currency, the first day of the week), and the shared words. The pieces every screen is made of: the window, top and bottom bars, search, cards, rows, switches, buttons, the main + button, filter chips, text boxes, dialogs, choices, the "done" message with Undo, empty screens and Settings pages. A sample app made only of these runs on a Pixel 9a.
- **The phone's own key** (`plenty-shell`): made and used in Android's secure Keystore, under the same name today's apps use, so an app rewritten in Rust keeps its key and its place on your Plenty Connect server. The private key never leaves the Keystore.
- **Move over Wi-Fi** (`plenty-backup`): one file straight to another phone on the same Wi-Fi, sealed, to whoever scans the code.

**Not yet:** notifications, background syncing, pickers and the door between Plenty apps (the rest of the shell), and the full shared Settings.
