# plenty-ui icons

White line icons on a 24 × 24 grid, 2 wide with round ends, tinted in the accent by the pieces. Never edited by hand
unless listed under "Plenty Core's own". `crates/plenty-ui/src/icons.rs` hands them out by name.

## Today's Settings row icons (from the Kotlin)

Converted from plenty-apps commons `res/drawable/plenty_ic_*.xml` by `tools/icons/convert.py` (which also converts a rewritten app's own icons with `--from <drawable folder> <prefix>`) (a test checks they're
still the Kotlin's): about, accessibility, archive, backup, bell, bin, block, call, checklist, data, filter, globe,
help, home, import, info, key, language, lock, message, person, send, shield, sort, sync.

## Plenty Core's own (Declan, 14 December 2026)

| Icon | Used for | Why |
|---|---|---|
| `feedback.svg` | Send feedback | The Kotlin's was the one filled icon among outlines; this is an outline like the rest |
| `palette.svg` | Make it yours | A paintbrush: the Kotlin's palette read as a face at this size |
| `format.svg` | Format | A ruler: Format had the same globe as Language and region |
| `plenty-connect.svg` | Plenty Connect | A one-colour Plenty Connect logo (a shield inside two sync arrows), tinted like the rest so it follows the person's colours |
| `gear.svg` | The Settings cog, every top bar | A plain six-tooth gear: the stand-in's thin spikes looked like a sun from a distance |
| `pin.svg`, `pin-filled.svg` | A card's pin in `ArrangeGrid` (unpinned, pinned) | From Plenty To Do's design (14 December 2026), for every app with pinned cards |
| `minus.svg` | Zoom out on the map picker and the zoomable picture | The partner of `plus` (branch `weather-core`) |
| `place.svg` | The map picker's pin | A plain map pin (branch `weather-core`) |
| `play.svg`, `pause.svg` | The timeline's Play and Pause | Plenty Weather's radar playback (branch `weather-core`) |
| `backspace.svg` | The number keypad's delete key | Calculator's own delete key, moved here when Clock's keypad needed it too (Standard 3.1.0 §5.4) |
| `account.svg` | Plenty Budget's Accounts (and any app's accounts) | A card: rounded rectangle 18 × 13 at 3,6, a line across at y 10, a short line at 15.5–17.5, 14.5 (Budget handover §12 #10, branch `budget-core`) |
| `goal.svg` | Plenty Budget's Savings goals | A target: circles of radius 9, 5 and 1 at the centre (the same) |
| `export.svg` | Save out rows (Budget's Export activity as CSV, Warranty's Save out) | `import`'s tray with the arrow pointing up: both apps named an `export` icon that didn't exist, and their rows had none (Budget's Pixel check, 15 Dec 2026, branch `budget-core`) |
| `recipes.svg`, `basket.svg`, `history.svg`, `book.svg`, `plan.svg` | Plenty Recipes' own Settings rows and tabs (Recipes and meal plan, Shopping list, Cooking history, Books, Plan) | Redrawn on the grid from 0.20.4's: a pot with steam, a basket, a clock with a turning arrow, an open book, a calendar with lines (Recipes handover §7.1, §12 #8, branch `recipes-core`) |
| `timer.svg` | Timers (Recipes' Cooking, Clock later) | A stopwatch (the same) |
| `link.svg` | From a website, web links | Two chain links (the same) |
| `heart.svg`, `heart-filled.svg` | Favourite (off, on) | A heart, outline and filled (the same) |
| `edit.svg` | Edit | A pencil (the same) |
| `stop.svg` | Stop (a timer, a job) | A rounded square, the partner of `play` and `pause` (the same) |
| `format-attach`, `format-heading`, `format-bold`, `format-italic`, `format-strikethrough`, `format-bullet-list`, `format-checkbox`, `format-numbered-list`, `format-table`, `format-quote`, `format-code`, `format-dividing-line`, `format-link` | The formatting row (`FormatRow`), in that order: Add a photo or file, then the 12 Markdown tools | Drawn by the Plenty Notes design (handover 1.1.0 §15), for every app with a Markdown editor (Notes, Recipes, Plants; branch `notes-core`) |
| `smile.svg` | The any-emoji sheet's Smileys group (`EmojiSheet`) | A plain face: circle of radius 9 at the centre, two dots for eyes, a curved mouth; the sheet's groups are line icons, as Used lately's clock, since a colour emoji there failed the contrast rule (Plenty Core 0.35.1) |

## Stand-ins

back, chevron, chevron-back (the chevron turned back: Previous match in find), clock, more, plus, close, check, search: plain drawings of our own, until a design chat draws the rest of
the Plenty icon set (STATUS, Open questions).
| `change.svg`, `share.svg`, `camera.svg`, `scan.svg`, `calendar.svg`, `file.svg`, `copy.svg` | Change (the pencil), Share, Take a photo, Scan a receipt, Add to calendar, a file without a picture, Make a copy | Plenty Warranty's handover §7.1.1 (branch `warranty-core`): Core's set lacked them; drawn in the same style |
| `turn.svg`, `whole.svg`, `add-page.svg`, `again.svg`, `open-elsewhere.svg` | The scanner's Turn, Whole photo, Add a page, Take again; the viewer's Open in another app | The same (the receipt scanner and viewer) |
| `next.svg`, `previous.svg`, `shuffle.svg`, `repeat.svg`, `repeat-one.svg`, `queue.svg`, `lyrics.svg`, `speaker.svg`, `download.svg`, `downloaded.svg`, `offline.svg` | The player pieces (`MiniPlayer`, `PlayerControls`, Now playing's pills) and downloads, for every app that plays | From the Plenty Music design's icon set (14 December 2026), branch `music-core` |
| `up.svg`, `down.svg` | `ArrangeRow`'s Move up and Move down | The same |
| `mic.svg`, `lines.svg`, `star.svg`, `star-filled.svg`, `back-10.svg`, `forward-10.svg`, `list.svg`, `flag.svg` | Plenty Voice Recorder: the Record tab and Recording's Settings row, Transcription's row, Starred, the player's Back and Forward 10 seconds, the Recordings tab, markers | Drawn on the grid to match (Voice Recorder handover §7.1, §12, branch `recorder-core`); star and list suit any app with favourites or a list tab |
| `voicemail`, `people`, `dialpad`, `add-call`, `merge`, `swap`, `hold`, `mute`, `end-call`, `note`, `scam`, `archive-outline` | The Talk family's call screen, Calls' top bar (Voicemail), Accounts (two people), the dialpad, call notes, scam checks, and Messages' plain Archive button | Drawn on the grid for Plenty Talk (design handover §12 #7, Declan's scam checks of 16 December 2026; branch `talk-core`) |
| `flash-auto`, `flash-photo`, `flash-always`, `flash-off` | A camera's flash: Auto, On when taking a photo, Always on (the torch), Off | Declan's four (16 Dec 2026, Plenty Camera's Pixel recheck): a bolt with an A, a bolt with a small camera, a plain bolt, a bolt struck through; Android's fonts have no such symbols (branch `camera2-core`) |
| `inbox`, `layers`, `rss`, `rules`, `tabs`, `tidy`, `type` | Plenty Bookmarks: Unsorted, smart folders, the RSS feed, Rules, open tabs, Clean up, Text and theme | From the Bookmarks design handover's own set (handover §12.1 #8, branch `bookmarks-core`); its `book`, `globe`, `link` and `offline` match Core's, which are kept |
| `folder`, `tag`, `people`, `page`, `check-circle` | Folders (the Folders tab), a tag chip, a shared folder, Page copies, Link checks | Plenty Core's own, in the same line style (the same) |
| `food`, `baby`, `car`, `money`, `work`, `travel`, `game`, `music`, `film`, `shopping`, `tools` | Folder icons (with `folder`, `home`, `book`, `heart`, `star`): `plenty_ui::tags::FOLDER_ICONS` | The handover's set of folder icons (§12.1 #7), for any app with folders |
| `code-scan.svg` | Scanning a code: Plenty Code Scanner's Scan tab and tile, Camera's Scan | Plenty Code Scanner handover §12.1 item 9 (branch `codes-core`): scanner corners with the scan line |
| `mail.svg` | Email (a contact card's `ContactActions`, beside Call, Text and Share) | An envelope: a rounded 18 × 14 box at 3,5 with its flap meeting at 12,13.5 (Plenty Core 0.34.7; Declan, 25 Dec 2026: Email had the send arrow) |
| `bolt.svg`, `my-location.svg` | Charging (a chip's bolt, `ChipsWithMore`), Go to my location (the shared map) | Plenty Refuel (handover §5.1, §5.2), branch `refuel-core`; Find uses the map's too |
| `incoming-call.svg`, `outgoing-call.svg`, `missed-call.svg` | A call's direction in `HistoryList` and a timeline's call row (missed in red, blocked with `block`) | Plenty Core 0.34.8: the redesign's call history (page 14), arrows in the line style |
| `screenshot.svg`, `qr-code.svg` | The screenshot notice's icon; Share with a QR code in the share menu | Plenty Core 0.34.8: Declan's feedback 2 and 3 (the redesign's pages 16 and 17) |
| `eye`, `eye-off`, `eye-log`, `wifi`, `mobile-data`, `charging`, `undo`, `restore`, `upload`, `reset`, `copy-to`, `device` | Show and hide a password, the activity log, sync over Wi-Fi or mobile data, only while charging, undo, restore, back up, reset, copy to, a device | Plenty Core 0.34.8: the redesign's 31 new icons (the look audit, row 44), in the same line style |
| `child`, `sos`, `warning`, `consent`, `family`, `gift`, `calendar-time`, `hourglass`, `map`, `email`, `apps`, `guide` | Child accounts, emergency, a warning card, consent, the family, birthdays, a reminder's time, time left, a place, email, every app, the guide | Plenty Core 0.34.8, the same set; `guide` moved up 1 px to fit its box |
| `text-size`, `motion`, `touch`, `simple`, `sparkle`, `tile`, `shortcut` | Accessibility's text size, motion, touch and Simple mode; what's new; Quick Settings tiles; home screen shortcuts | Plenty Core 0.34.8, the same set and the 8 more; `sparkle` moved 1 px left into the middle |

## Plenty Core 0.34.0: every icon fits its box

`icons_fit` (a test in `crates/plenty-ui/src/icons.rs`) reads every icon here: what it draws, strokes included, stays at
least 1 px inside its box and within 1.5 px of its middle. Its short allow-list says why each exception is meant
(the Plenty Software logo, the crosshair of `my-location`, the cloud of `thing-storm`). Redrawn for it (Declan, 19 Dec:
"the Share icon looks odd; several icons aren't centred"): `share.svg` (three dots, 2.5 round, with the lines meeting
them; the old dots sat 3 px off their lines and past the box), `tools.svg` (moved 1.9 px right and 1.1 px up, into the
middle) and `flash-photo.svg` (moved 0.5 px left, inside the margin).

