20261213 · Screen toolkit trial spec · 1.0.0

# The screens every toolkit builds (Phase 0 trial)

The same three screens in **Slint**, **egui** and **Dioxus**, in the Plenty look (Standard 2.3.0 §5, §8, §13; the app layout sheet), as Plenty Calculator. Only the screens differ: the maths is shared (`trial/calc-core`). Trial code only: it never ships, and nothing here is a design decision for the real Calculator.

## Colours and themes

| | True black (default) | Dark | Light |
|---|---|---|---|
| Background | `#000000` | `#121212` | `#F3F4F8` |
| Cards, keys | `#1C1C1E` | `#1E1E1E` | `#FFFFFF` |
| Text | `#FFFFFF` | `#FFFFFF` | `#14213D` |
| Quiet text | `#A8B0BD` | `#A8B0BD` | `#5B6678` |

- **App colour** `#B3471D` (bars, white text on it). **Accent** `#FF8A4C` (things you press: `=`, main dialog button, switches on), with dark text `#1A1A1A` on it.
- Operator keys: accent at 20% over the card colour, with accent-coloured text in true black and dark, and app-colour text (`#B3471D`) in light (orange on white is only 2.3:1). `AC`: red text, `#FF6B6B` in true black and dark, `#D93A3A` in light (each above 4.5:1 on its key). Cancel's outline, Settings icons and values, and dialog choice marks: the accent in true black and dark, the app colour in light.
- Every text and colour pair above was checked against WCAG AA (4.5:1 text, 3:1 outlines).

## Every screen

- **Top bar:** app colour, edge to edge **behind the status bar**, its content below the status bar, curved bottom corners (24 dp). Title on the left; icons on the right, the Settings cog last. On sub-screens a back arrow at the far left.
- **Touch targets** at least 48 dp. **Every icon button has a spoken label.** States (on/off, chosen) are spoken.
- **Text follows the phone's text size and bold text.** Nothing is cut off at the largest size: text wraps, screens scroll.

## 1. Calculator (the main screen)

- Top bar: title **Basic**; icons **History** (clock) and **Settings** (cog).
- A display card: the sum so far (quiet text, right-aligned) above the answer (large, right-aligned). Long sums wrap or shrink, never cut off.
- Keypad, 4 × 5, rounded keys with space between:
  `AC ( ) % ÷` · `7 8 9 ×` · `4 5 6 −` · `1 2 3 +` · `0 . ⌫ =` (`⌫` is spoken "Delete", `=` is the accent key).
- The answer shows as you type (`calc-core`). `200 + 10%` gives `220`; dividing by zero says "Can't divide by zero" in plain words.

## 2. History (the long list)

- Opened from **History**. Back arrow, title **History**, a search bar in the top bar ("Search history").
- **5,000 rows**, each a card row at least 64 dp: the sum (`12 × 3`) and its answer (`= 36`), made by `calc-core`.
- Typing in the search bar narrows the list as you type. Tapping a row puts its answer back on the Calculator.
- Must scroll smoothly (measured with `dumpsys gfxinfo`).

## 3. Settings (a page, a dialog and a text box)

- Opened from the cog. Back arrow, title **Settings**, a search bar ("Search settings"), then a centred header card ("Calculator", one line under it).
- Rows (icon in the accent, label, value or switch, › where a row opens something):
  - **Theme** › shows the current theme. Opens a **dialog**: title "Theme", three choices (True black, Dark, Light; the chosen one spoken), buttons bottom right: **Cancel** (outlined) and **Use** (filled, accent). The whole app changes theme at once.
  - **Decimal places** › opens a **dialog with a text box**: title "Decimal places", one line ("How many to show, from 0 to 10."), a number box, **Cancel** and **Save**. A wrong value says what's wrong under the box, in plain words, and Save waits.
  - **Sounds**: a switch (spoken on or off).
  - **About**: a row that opens nothing, to show a plain row.

## What's measured on the Pixel 9a

TalkBack reads and works everything · the phone's text size (largest) and bold text · keyboard, cursor and selection in the text box · the 5,000-row list scrolls smoothly · true black, dark and light · release app size (arm64, Plenty Core's size settings) · clean and one-line build time · what each would need from the shell (notifications, widgets, pickers). If one falls short, the report says what design change would let it pass (Declan, 12 December 2026).
