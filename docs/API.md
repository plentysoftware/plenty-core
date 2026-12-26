# Plenty Core: the Slint pieces' names (from 0.34.8)

The pieces and globals an app's `.slint` uses, by name, as `@plenty/plenty.slint` and `@plenty/people.slint` export
them. This lists what Plenty Core 0.34.8 adds or changes; everything older is in `CHANGES.md` and each piece's own
comment in `crates/plenty-ui/ui/`.

## PlentyTheme (Edition 5, set by the glue)

| Name | What it is |
|---|---|
| `info` | Every ⓘ information icon: blue, never the accent |
| `raised`, `field`, `field-accent`, `line`, `accent-tint` | Dialogs, menus and sheets; text boxes, second buttons and keys; the accent's words on `field`; the faint row line; an icon tile's tint |
| `card-corner` 24, `bar-corner` 28, `popup-corner` 28, `sheet-corner` 32, `bubble-corner` 22, `field-corner` 16, `message-corner` 20, `row-corner` 20 | The corners |
| `search-height` 52, `tab-pill-width` 64, `tab-pill-height` 32, `popup-most` 400, `popup-sides` 24 | Sizes |

## Hosts

| Name | Added |
|---|---|
| `PlentyAskHost` | `middle-label`, `chose-middle`, `close-middle()`, `icon`, `has-icon` |
| `PlentyQrHost` | `logo`, `has-logo`, `logo-label` |
| `PlentyMenuHost` | `roomy` |

## Pieces

| Piece | Properties and callbacks |
|---|---|
| `IconTile` | `icon`, `big`, `tint`, `fill`; 40 px (48 big), the accent's soft tint |
| `Row` | `tile` (its icon in an `IconTile`) |
| `Dialog` | `middle-label`, `icon`, `has-icon`; `middle()` |
| `EmptyScreen` | `second-button`, `icon`, `has-icon`; `second()` |
| `MenuRow`, `Menu` | `roomy` (72 px rows), `MenuRow.line-above` |
| `QrCode` | `logo`, `has-logo`, `logo-label` |
| `TopBar` | `large`, `scrolled` (the app's list's `-viewport-y`) |
| `HistoryItem` | struct: `kind` (0 in, 1 out, 2 missed, 3 blocked), `title`, `time`, `note`, `duration`, `spoken` |
| `HistoryDay` | struct: `label`, `rows: [HistoryItem]` |
| `HistoryRow` | `item`; `tapped()` |
| `HistoryList` | `days: [HistoryDay]`; `tapped(day, row)` |
| `TimelineItem` | struct: `kind` (0 day, 1 theirs, 2 mine, 3 call), `text`, `time`, `ink`, `tag`, `scheduled`, `soft`, `call: HistoryItem`, `spoken` |
| `TimelineList` | `items: [TimelineItem]`; `tapped(i)`, `held(i)` |
| `Bubble` | `text`, `time`, `mine`, `soft`, `ink`, `tag`, `scheduled`, `spoken`; `tapped()`, `held()` |
| `DayPill` | `label` |
| `Sheet` | `title`, `line`, `main-label`, `main-enabled`, `close-label`, children; `main()`, `closed()` |
| `ProgressCard` | `title`, `fraction`, `left-line`, `right-line`, `stop-label`; `stop()` |
| `DialMatch` | struct: `name`, `number`, `initial`, `colour`, `ink`, `photo`, `has-photo`, `spoken` |
| `DialPad` | `number`, `hint`, `matches: [DialMatch]`, `call-label`, `backspace-label`, `voicemail-spoken`, `in-call`; `pressed(d)`, `held(d)`, `backspace()`, `cleared()`, `call()`, `match-chosen(i)` |
| `DialKeys`, `DialKey` | `key-size` (72 on the pad, 64 on a call) |
| `HeaderCard` | up to four `shortcuts`, `danger-line` |

## Rust

`theme::{raised_on, field_on, line_on, info_on}`, `menu::width` (one width; `width_for` gives the same), `screenshots::Answer
{ once }` and `Answer::once()`, `share_menu::{Way::line, Way::icon, logo_label}`, `share_menu_glue!`'s
`set_qr_logo`, `words::no_lone_word`, `format::{duration, duration_spoken, day_month, date, time, count, plural,
looks_raw}`, `plenty_shell::files::{screenshot_once, screenshot_once_saved}`.
