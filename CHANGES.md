# Plenty Core: changes

Every Plenty Core release, newest first, with what changed and the code changes an app makes when it moves past that release; an app on an older Core reads every section above its own version.

## 0.33.0 (not released yet)

Join Plenty Connect, one way for every app (Declan, 18 December 2026; the phone click-through found paste only, scan only with Android's false camera error, or no Join at all). Release note: `.github/release-note-0.33.0.md`.

- `plenty_ui::join_start`: the one join flow's rules and words (`Flow`, `first_page`, `Tap`, `Effect`, `Scanned`, `Host`, `JOIN_ID`) and `join_glue!(Window)` (`join_open`, `join_back`, `join_close`). "Use Plenty Connect?" first when another Plenty app (or the Plenty Connect app) is joined here; otherwise, or after "No, set it up another way", Scan the QR code and Paste a join link on one page, with where the code comes from; the camera asked for only when Scan is tapped, after a word on why; refused or no camera keeps the page with Paste and says so. "Join" on the button.
- `plenty.slint`: the `PlentyJoin` global and the `JoinStart` piece.
- `plenty_shell::join::ShellJoin` (the flow's Android side), `files::Pick::Qr` and `scan::Qr`. `PlentyPick` checks the camera before any scanner opens (`Code`, `Barcode`, `Qr`), so zxing's "Barcode Scanner: … camera encountered a problem" never shows; zxing's own words replaced for a camera that fails while open. plenty-shell takes plenty-ui on Android.
- `plenty_sync::link::JoinLink::read`: a scanned code and a pasted link (with words round it) read as the same join.
- Settings › Plenty Connect (not joined, or must join again): one Join Plenty Connect row, `Tapped::Join`; the page's words no longer promise "the button below". First open's step-by-step Join step says Join Plenty Connect.
- The sample opens the flow from Settings and first open; the screens check opens Settings › Plenty Connect › Join Plenty Connect once per run (Scan, Paste and Join there; on the emulator the camera's why, then refused or no camera said plainly and no scanner error) and backs out.
- **Apps change:** point the submodule at `v0.33.0`.
- **Apps change:** in the `.slint`, import and export `PlentyJoin`, put `if PlentyJoin.open: JoinStart { }` last, and add it to Back (`depth` and `PlentyJoin.tapped("back")`); in Rust, `plenty_ui::join_glue!(AppWindow);` and one `open_join` building `plenty_shell::join::ShellJoin` with the app's own join; call it from first open's Join Plenty Connect and from `Tapped::Join`.
- **Apps change:** delete the app's own join: paste dialogs (`open_link_dialog`, `link_done`), `"paste"`, `"scan"` and `"connect_scan"` for joining, `Pick::Code` for joining, the own "Use Plenty Connect?" (`use_connect`, `uc-yes`, `uc-no`), and `.retain(… id: "scan" …)`. By app: the release note.
- **Apps change:** Little Joey's first-run "Plenty Connect" radio opens `open_join`; Talk's first open opens `open_join`, not Settings › Plenty Connect. Calculator and Camera: nothing (they don't sync).
