20261213 · Screen toolkit trial report · 1.1.0

# Screen toolkit trial report

Phase 0 of the Plenty Rust plan (§7): the same three screens built in **Slint**, **egui** and **Dioxus**, in the Plenty look, run and measured on Declan's Pixel 9a (Android 17). The screens, the shared maths and the drawn icons are in `plenty-core/trial/`; what all three build is `trial/SPEC.md`. Trial code only: nothing here is a design decision for the real apps.

## The choice: Slint (added in 1.1.0)

Declan chose to test Slint's in-progress screen-reader changes first (13 December 2026). I built the same Slint trial against them (slint-ui/slint pull request #14976, `fidderr/slint@a7e3398`, Slint 1.20.0 in development) and ran it on the Pixel 9a:

- **Android now sees every control**: the title, History and Settings, every key by its spoken name, the search bars as text fields with their hints, each Settings row with its value ("Theme, True black"), the switch as a toggle that's on, and the Theme dialog's three choices as radio buttons with the chosen one marked. After a fix in my markup (the text inside each control is now hidden from screen readers), each control is read once.
- **Still missing in that change:** while a dialog is open, the page behind it is still in the screen reader's reach. Parts 3 and 4 of the same series fix that; they're open too.
- **Text sizes:** in Slint 1.20 the window's default font size reads as 0 to the app, so all trial sizes now use Slint's `rem` unit (relative to the phone's text size), which works in 1.19 and 1.20 alike. Same look as before.
- **Size:** the library is 12.6 MB (1 MB more than Slint 1.19); the app 12.6 MB.

**Decision (the build session under rule 13, recorded in `docs/STATUS.md`): Slint is the toolkit.** It passes the deciding test with these changes, and it was already the best fit for the plan (it draws its own screens in Rust; it follows the text size; it handles the status bar, icons and scrolling by itself). Until the changes are in a Slint release, Plenty Core pins that exact commit; `plenty-ui` hides the toolkit, so the pin can move to a release without touching any app. Still to cover: bold text (no toolkit follows it: a Plenty "Bold text" setting in Accessibility), dialogs hiding the page behind them for screen readers (Slint parts 3 and 4), dialogs moving up above the keyboard (our layout), and the Back gesture (the shell).

## In short (1.0.0)

- **No toolkit passes everything today.** The deciding test is the screen reader (Standard §13), and each toolkit falls short somewhere else.
- **Dioxus passes the most**: TalkBack can see and work everything, it follows the phone's text size, its text box and keyboard behave best, and its app is the smallest. But its screens are drawn by Android's web view (the phone's built-in browser engine), not by Rust, and it brings the most non-Rust code.
- **Slint fits the plan best but has no screen reader on Android yet.** It draws its own screens, follows the text size, handles the status bar and icons by itself, and scrolls smoothly. Its Android screen-reader support is being written now (6 of 7 changes still open, not released). No design change can make up for it.
- **egui falls short on three things a design change can't fix**: text typed on the keyboard never reaches its text box, it doesn't follow the phone's text size, and it can't find the status bar without system code. Its screen reader does work.
- **My recommendation:** don't choose yet. First, a short follow-up (about a day): build the Slint trial from its in-progress screen-reader changes and test TalkBack on the phone. If it works, choose **Slint** and plan around its release. If not, **Dioxus** is the one that passes today, if you're happy with screens drawn by the web view. Your decision either way (question 1).

## What was built

Three screens, identical in each toolkit:
- **Calculator:** the top bar (title, History and Settings icons), a display card, and a 4 × 5 keypad. The answer shows as you type.
- **History:** a search bar and 5,000 rows.
- **Settings:** a search bar, a header card, rows, a switch, a Theme dialog (three choices) and a Decimal places dialog with a text box.

All three use one shared Rust crate for the maths (`trial/calc-core`, tested), so only the screens differ. Colours were checked against WCAG AA (my first spec failed twice; both fixed). Release builds use Plenty Core's size settings and code shrinking.

## Results

| Test | Slint 1.19.1 | egui 0.38.0 | Dioxus 0.7.10 |
|---|---|---|---|
| **TalkBack can see and work it** | **No.** Android sees only the window title (Slint's Android support is unreleased) | **Yes**, all controls with their spoken names, once AccessKit's Android part is switched on (egui leaves it off); GameActivity only | **Yes**, through the browser engine (real buttons, radios, a switch) |
| Phone's text size (largest) | **Yes**, once every size is relative (my first build had fixed sizes) | **No** | **Yes**, nothing cut off |
| Bold text | No | No | No |
| Typing in the text box | Yes; number keyboard. My layout let the keyboard cover Save (Slint reports the keyboard's position; I didn't use it) | **No**: the keyboard opens, but no typed text reaches the box. Letter keyboard only | **Yes**; number keyboard; the dialog moves up above it by itself |
| Text selection | Android's cursor handle appears | (can't type) | The browser's own (Android standard) |
| 5,000-row list scrolls smoothly (60 Hz) | Yes: 174 frames, median 16 ms, none slower than 25 ms | Yes: 172 frames, median 16 ms, none slower | Yes: 165 frames, median 16 ms, 5 slower (3%) |
| True black, dark, light | Yes | Yes | Yes |
| Top bar behind the status bar | Yes, built in | Needs system code (the shell); a labelled stand-in in the trial | **No**: `dx`'s Android template targets API 34, so no edge to edge; grey band above, black band below |
| Touch targets 48 dp | Yes | **No** for egui's own controls (radio rows about 22 px); fine where I drew my own | Yes |
| Drawn (SVG) icons | Built in, tintable | With `egui_extras` | Inline SVG |
| Symbols and other scripts | The phone's fonts | **Its own small fonts only**: ◐ ♪ ⓘ came out as boxes; other languages would need fonts in every app | The phone's fonts |
| Bold weight in its own font | Yes | **No** (no bold font bundled) | Yes |
| Release app, arm64 | 11.6 MB | 4.9 MB | **3.6 MB** (app bundle) |
| Clean build | 89 s | 73 s | 79 s |
| Rebuild after one change | 41 s | 29 s | 28 s (with packaging) |
| Non-Rust code in every app | A small Java helper, inside its library | Google's GameActivity and AndroidX AppCompat (Java) | 8 Kotlin files from `dx`, plus Google's WebKit, AppCompat and Material; **the screens themselves are drawn by the web view** |
| How it fits our shell (`plenty-shell`) | Android's NativeActivity; our shell can be the activity | GameActivity must be the activity | `dx` generates its own Kotlin activity; ours would have to replace or merge with it |
| Downloads and tools | 561 crates | 320 crates (+ `egui_extras`) | 543 crates, the `dx` tool (82 MB, must match the library's version exactly), its own Gradle setup (+1 GB) |

## Design changes that would let each pass (your rule, 12 December 2026)

- **Slint:** no design change can add a screen reader. Two small ones help: move dialogs up when the keyboard opens (Slint reports the keyboard's position), and accept that bold text isn't followed until Slint supports it (or offer our own "Bold text" in Accessibility, which the Standard already lists).
- **egui:** draw every control ourselves at 48 dp, bundle fonts for symbols and every language we support, and get the status bar's height from the shell. **But no design change fixes typing or the phone's text size**: those need work inside egui itself or the shell.
- **Dioxus:** no design change needed for the core tests. Updating `dx`'s Android template to API 35 or later (edge to edge) is a template fix, not a design change.
- **None follows bold text.** A Plenty "Bold text" setting in Accessibility (already in the Standard) would cover all three.

## Questions for you

1. **Which path?** (a) Try Slint's in-progress screen-reader changes first (my suggestion: about a day, and it means building Slint from its GitHub branch, not a release); (b) choose Dioxus now; or (c) stop and look again later.
2. **Is Dioxus "Rust screens"?** Everything we'd write is Rust, but the drawing is done by Android's web view. Under "Rust first" that may count as non-Rust, which by your rule needs your say-so.
3. **Your own check.** The three trial apps are on your Pixel 9a ("Trial: Slint", "Trial: egui", and Dioxus's). Please try each with TalkBack on and with the text size turned right up. In egui, try typing in Settings › Decimal places, which is where it fails.
