20261214 · Plenty Core look changes · 1.3.0

# What Plenty Core's screens do differently, and what the documents need

> **1.3.0 (14 December 2026):** everything below up to 1.2.0 is now in the Plenty Software Standard 3.1.0 and the app layout sheet 2.1.0, and Plenty Core 0.11.0 follows them (the lighter tab pill, white chips in the top bar, grey section labels, the header card's icon, accent text at 4.5:1, backups keeping 7 or 4, screenshots off with a one-time question, Going online, the bin's switch and Export, money's thousands marks, "device" in pairing). From now on this list records only where `plenty-ui` differs from those documents.

Plenty Core's screens (`plenty-ui`) follow the Plenty Software Standard 2.4.0 and the app layout sheet 1.0.0. Where they now do something those documents don't say, or differ from the Kotlin apps, it's listed here: what changed, when, why, and what each document needs. Plenty Core keeps this list current. The Standard and the layout sheet belong with the Standard's own editors, so they're never edited here.

## Changes

| Date | What | Why | Where |
|---|---|---|---|
| 22 Dec 2026 (0.34.1) | **A hold on a person's row** opens its hold menu (`has-hold`, `held`; 550ms, or a screen reader's expand) | Talk 0.24.0's hold menus on call, conversation and contact rows | `PeopleRow` |
| 21 Dec 2026 (0.34.1) | **The app's Text size on top of the phone's** (phone large · app large is 1.5×); **centred tiles**; **a thin line between the rows of a card**, each group its own card; › on Help and Send feedback; one "Nothing matches"; **JoinScreen's footer** (name box, what happened, Join) under the scrolling words; **From Plenty Connect** on Transfer between devices once the app answers it | Declan's look-book answers 5, 9 and 15; Standard 4.7.0 §5.7, §5.10, §7, §8 | `PlentyWindow`, `PlentyTheme.text-size`, `TileGrid`, `SettingsList`, `RowLine`, `JoinScreen`, `transfer::offer_from_connect` |
| 21 Dec 2026 (0.34.1) | **One centred menu** (the ⋮ too) with icon rows and the **choice circle** on pick-one lists; the quick chooser; **unread** in bold with an accent count badge; the top bar's **picture button**; **HeaderCard** centred with round shortcuts; the **call bar as a band at the top** (green, the chosen accent, orange while muted) and the **sound chooser**; a waiting call's Silence; 64px round keys at every text size; the 8px small gap; new speaker, earpiece, Bluetooth, headset and Photos icons | Declan's look-book answers 6, 7, 8, 10, 12, 14 and 16; Talk 0.24.0's approved designs; Standard 4.7.0 §0b, §5.2, §5.10, §6.6 | `Menu`, `menu::open_hold`, `menu::open_quick`, `ChoiceCircle`, `RadioCard`, `PeopleRow`, `ListRow`, `TopBar`, `HeaderCard`, `CallBar`, `CallScreen`, `DialKey` |
| 17 Dec 2026 (0.30.1) | **Scrolling screens stop above the gesture bar** (its room taken once on the screen's layout, outside the scroll, not inside the scrolled list), and the join screen and receipt viewer leave room for it; **rows with a colour or an ⓘ, Needs you's rows and ticked lists grow with their words** | Plenty Wallet's Looks check on the small phone (720 × 1280) at large text: the chooser's list ran behind the gesture bar and its rows were drawn over each other | `SettingsPage`, `ChooserScreen`, `RecycleBin`, `ModePicker`, `ListPicker`, `JoinScreen`, `ReceiptViewer`, `SettingsList`, `NeedsYou`, `TickList` |
| 17 Dec 2026 (`refuel-core`) | **A tap outside a search box with the keyboard up closes the keyboard and still acts** (a tab, a result, the map); the keyboard's Search key closes it too | Plenty Refuel's Pixel check: an open search keyboard swallowed taps until it was dismissed | `SearchBar`, `PlentyWindow` |
| 17 Dec 2026 (`refuel-core`) | **Your data and Transfer between devices mention a password or Plenty Connect details only when the app's file offers them** (`settings::App.export`, `Export { password, connect }`; both by default, so other apps read as before) | Plenty Refuel's file has neither (its Pixel check) | `settings::your_data_offering`, `settings::move_page_offering` |
| 16 Dec 2026 (`camera-core`) | **A row's long word breaks** instead of making the page wider than the phone (a file name with no spaces in the Recycle bin, Plenty Camera's Pixel check) | Slint wouldn't wrap a row's title narrower than its longest word, so the whole page grew | `Row` |
| 15 Dec 2026 (`camera-core`) | `QuickPanel` (a panel rising from the bottom: title and ✕, chip rows, switch rows, a link; two thirds high at most; closes on ✕, Back or a tap above) and `ActionCard` (kind in the accent, big and small lines, a warning box, the first button filled unless there's a warning, ✕), with `plenty_ui::quick` and `plenty_ui::action_card`; `PlentyWindow.see-through`; Make it yours shows Widget style only when the app has a home-screen widget (`has_home_widget`) | Plenty Camera handover §12 #1, #2, #3, #4 | Standard §5.3 and §6: the quick panel and the action card as shared building blocks; §5.6: Widget style only with a widget |
| 20261214 | Help and About gains a last row, **Plenty Software** (the Plenty Software logo in its own colours), opening plentysoftware.org (0.11.1) | Declan: so people can find the other Plenty apps | `settings.rs` main page, `actions.rs` `plenty_software` |
| 13 Dec | **Back** goes back a page or closes a dialog; on the main screen it closes the app | As the Kotlin apps | `PlentyWindow` |
| 13 Dec | **Messages show over Settings pages** ("Saved", "Paired with…") | Today's toasts show over any page | `SettingsPage` |
| 13 Dec | **The ⋮ menu**: a card under the ⋮, a tick on the current choice, red for the dangerous one; a tap outside or Back closes it | Kotlin `PlentyMenu` | `PlentyMenu` |
| 14 Dec | **Recycle bin** in the Settings sub-page style: header card, **Bring it back** on each item, **Empty bin** in red at the bottom behind a dialog | Calculator handover §4 #10. "Bring it back" is the Kotlin's word for the handover's "Put back" | `RecycleBin` |
| 14 Dec | **Make it yours**: Theme (Light, Dark, True black; True black for new installs; Follow phone shown only while it's carried over from a Kotlin app), App colour, Accent, Same colours in every Plenty app; **Widgets** at the top for apps with widgets, with **Widget style**: Match the app, Light, Dark; Style, Corners and Spacing kept; Names under the tabs only in apps with a bottom bar | Standard 2.4.0 §5, layout sheet page 5, Calculator handover §4 #13. Widget style's choices were given nowhere, so Plenty Core chose these three | `settings::make_it_yours` |
| 14 Dec | **"Switch to"**: a full-screen picker from the title, with search ("Search tools"), up to three recent ones, then groups two to a row; the one on screen outlined with a tick | Calculator handover §5.3 | `ModePicker`, `picker.rs` |
| 14 Dec | **Settings rows show their icons**, tinted in the accent, as the Kotlin apps do | Declan, on the phone | `SettingsList`, `icons.rs` |
| 14 Dec | **Icons Plenty Core draws its own way**: Send feedback as an outline (it was the one filled icon); a paintbrush for Make it yours (the palette read as a face); a ruler for Format (it had the same globe as Language and region); a one-colour Plenty Connect logo for its row, tinted in the person's accent; a plainer six-tooth gear for Settings (the old one looked like a sun) | Declan, on the phone, 14 December 2026 | `ui/icons/README.md` |
| 14 Dec | **"Sync with another device"** (was "Sync with your other phone"), with the page's words to match ("…or straight with another device"; "Keep %1$s the same on your devices"; the pairing hint names the new row) | Declan: it may be an iPhone, an Android phone, an iPad, a tablet, later a computer | `words/core.json` (`plenty_core_sync_device…`) |
| 14 Dec | **"Transfer between devices"** (was "Move to a new phone"), and its page's buttons **Take a copy** and **Bring in a copy** (was "Bring in"); the page's line says "for another device" | Declan: the page does both directions, and not only phones. He offered "Move to a new device" or "Transfer between devices"; Plenty Core chose the second because it covers taking and bringing in | `words/core.json` (`plenty_core_move_…`) |
| 14 Dec | **Apps without Plenty Connect** (Calculator): a Transfer between devices bring-in never offers or takes the other phone's Plenty Connect details, never opens a join, and the Move warning leaves out "your Plenty Connect details" | Calculator handover §4 #15 and §12 #5 | `everything::offered`, `everything::connect_after`, `settings::move_page(app, internet, connect)` |
| 14 Dec | **Widgets, the Quick Settings tile and shortcuts** for Rust apps: a widget's keys work through Rust; the tile and shortcuts open the app at a place; a rewritten app keeps its widgets, tile, pinned shortcuts and home-screen icon | Calculator handover §5.8 | `plenty_shell::widget`, `docs/SHELL.md` |
| 14 Dec | **First open's "Read the full privacy policy"** opens the policy in the browser (`https://apps.plentysoftware.org/privacy/`, the same for every app) and stays on the step; it had gone on to the next step | Declan, on the phone; as the Kotlin `PlentyWelcome` | `first_open::Screen::second_link`, `PRIVACY_URL` |
| 14 Dec | **First open as one screen**, for an app with nothing to set up: the icon, the app's name, its privacy promise, **Start fresh**, **Bring in a backup**, and "Read the privacy policy"; no step dots | Calculator handover §5.7 | `first_open::one_screen`, `FirstOpen.link` |
| 14 Dec | **Dialogs scroll a long list** (Calculator's 18 converter groups), with the title and the buttons always in view, inside the phone's safe area | Found on the Pixel 9a: the list pushed Use and Cancel off the screen | `Dialog` |

Also 14 Dec, the tool-screen pieces (Calculator handover §5.6): `TopBar` can make its title open Switch to (a ⏷ after the title, spoken "Basic. Switch to"); `AnswersCard` (rows of label and value, the main answer bigger in the accent, "—" when there's nothing yet, tap to copy); `Stepper` (−, the number, +; 48dp buttons, spoken "Fewer: People sharing"); number boxes are `TextBox` with the decimal keyboard, read by `tools::number` (the region's decimal mark, a point always works too, thousands marks only before exactly three digits). The shell copies a tapped answer with `files::copy_text`. Checked on the Pixel 9a with the sample's "Tool screen: Pay" (Settings, Sample checks): the handover's example gives $1,235.00 a week and $64,220.00 a year.

Also 14 Dec, Plenty Clock's pieces (Clock handover §4, §5, §6.3, §8.11 to §8.13 and §12 items 10 and 11), each off until an app uses it, so Calculator and Plenty Connect look as before. All are on the sample's "Clock pieces" screen (Settings, Sample checks):

| What | Where |
|---|---|
| **Filter chips in the top bar** that scroll sideways when they don't fit (All · Work week · Night shift), chosen filled white as the Standard 3.1.0 says; with `chips-hold`, a hold on a chip (or a screen reader's expand action) gives `chip-held(i)` | `TopBar.chips`, `chip`, `chips-hold`, `chip-chosen`, `chip-held` |
| **Pinned things** on the plain background under the bar, one to a line, each a pill as wide as its words with an optional accent icon; a tappable one is spoken as a button | `PinnedItems`, `PinnedItem` |
| **A group's label with its switch** ("Work week · On"), spoken "Work week alarms, on"; without the switch just the label ("Not in a group") | `GroupLabel` |
| **The warning card**: an icon in an accent tile, title, one line, "1 more thing to fix", one Fix it, a 2dp border; words and icon carry the meaning. `tone` lets Weather show a warning's level later | `WarningCard`, `warning::more_line` |
| **A two-way choice** (Wake-up alarm / Standard alarm) with its line under it, each spoken as a radio button | `Segmented` |
| **Day circles** from the region's first day, lit in the accent when on, each a switch spoken with the full day name; a small read-only row for cards, spoken as one line ("Monday, Tuesday and Friday") | `DayCircles`, `DayData`, `days::week`, `days::spoken` |
| **A slider** with its value spoken in words, steppable by a screen reader and the arrow keys | `PlentySlider` |
| **A number keypad** (1 to 9, 00, 0, delete; delete held clears), Calculator's keys as a shared piece, and the backspace icon moved into Plenty Core | `NumberKeypad`, `keypad::press`, `keypad::hms`, `ui/icons/backspace.svg` |
| **Tonal buttons**: filled with a soft accent tint; `icon-only` shows only the icon and still speaks the label | `Button.tonal`, `Button.icon-only` |
| **A time picker and a date picker** as Plenty dialogs: arrows that keep going when held, the up and down keys, spin boxes for screen readers; 12 or 24-hour from the caller; the date's parts in Format's order with the whole date in words | `TimePicker`, `DatePicker`, `pick::Time`, `pick::Date`, `pick::time_words`, `pick::date_order` |
| **"Always on"**: a Settings row that can't be switched, with its ⓘ (shown, and spoken with the row) | `settings::always_on`, `Row::Fixed`, `Kind::Fixed` (9), `SettingsRowData.info` |
| **A line under any Settings row** (a reason, a summary), and **Permissions in labelled sections** with each reason under its row and Allowed or Not allowed on the right, then an optional note card | `Row::lined`, `Row::base`, `settings::permissions_grouped`, `NeedGroup` |
| **What this app sends**: already one switch per kind (Clock's four); `Row::sends_kind` gives a switch's kind back. **Stays on this phone** is now a note card of its own under the switches, saying "Stays on this phone, never sent: …" with "and" before the last thing | `Connect.kinds`, `Connect.stays_here` |

Also 14 Dec, Plenty To Do's pieces (To Do handover §5.2, §5.5, §5.7 and §12, branch `todo-core`), each off until an
app uses it, so Calculator, Plenty Connect and Clock look as before. All are on the sample's "To Do pieces" screen
(Settings, Sample checks):

| What | Where |
|---|---|
| **An arrangeable grid of cards** (two columns on a phone, more on a tablet or sideways, or one column): a tap opens; a hold selects and starts selecting; while selecting every card jiggles gently (not with Less motion), taps add or take away, and a card held and dragged moves with the others making room, only among its own group (pinned first), scrolling when it nears an edge. With the sort not Custom, a drag asks the app instead. While one card is selected, **Move earlier** and **Move later** buttons show above the cards (Switch Access, screen readers, keyboards); a screen reader also gets them as the card's adjust actions, the hold as its expand action, and "Moved to 2 of 6" after a move. Cards come as sticky notes (own colour, dark ink, square boxes) or plain cards (faint edge, a progress bar, round ticks), with a pin button ("Pin House"), the first few things, "and 2 more" and a badge; selected ones get an accent outline and a tick | `ArrangeGrid`, `GridCard`, `arrange` (`move_item`, `move_in_view`, `step`, `allowed`, `columns`, `Selection`, the words) |
| **The selection bar's actions as icons** (Pin · Colour · Archive · ⋮), each spoken by its word | `BarAction.icon`, `has-icon` |
| **Pin icons**, outline and filled (from To Do's design) | `ui/icons/pin.svg`, `pin-filled.svg` |
| **Choice cards**: a few big cards, each a preview (drawn by the app), title, line and a round tick; the chosen one outlined in the accent with a filled tick; one button for a screen reader ("Sticky notes. Each list a coloured sticky note. Selected"). **A choice screen** around them: big title, line, the cards, **Carry on** pinned at the bottom | `ChoiceCard`, `ChoiceScreen` |
| **A form screen**: the top bar with back and an optional ⋮, the fields scrolling, one full-width **Save** pinned at the bottom above the keyboard (Standard §6.4); leaving with changes asks once, "Throw away your changes?" · Throw away (red) / Keep editing. plenty-ui had no such screen (its dialogs have their buttons inside, Settings pages save as you go) | `FormScreen`, `form::leave`, `form::throw_away` |
| **A bottom bar that gains or loses a tab while open** (Shopping once there's a shopping list), keeping you on the same tab; if yours goes, the nearest one before it | `tabs::Tabs` with `BottomBar` (unchanged: it already takes its tabs as a list) |
| **Undo messages** ("2 lists moved to the bin · Undo"): already there, nothing added | `Message.can-undo`, `ActionAndMessage` |

Also 14 Dec, Plenty Weather's pieces (Weather handover §5, §6.1, §6.4, §6.5 and §12 items 1 to 4, 5 and 7, branch
`weather-core`), each off until an app uses it, so Calculator, Plenty Connect, Clock and To Do look as before. All are
on the sample's "Weather pieces" screen (Settings, Sample checks):

| What | Where |
|---|---|
| **A picker as a list**, full screen from the title: a search bar that offers results to add ("Searching…", "Nothing found…"), rows with an icon, name, line, a picture and a value on the right, the one showing outlined in the accent with a tick (spoken "…, showing"), an Add section of rows, a footer link and a note. Calculator's `ModePicker` has tiles; Your places needs rows | `ListPicker`, `ListPickItem`, `ListPickAction`, `list_pick::Item` |
| **Charts that speak**: a line with bars under it, scrolling sideways, a label every 3 steps, a dashed line and the day's name where a new day starts, the highest, lowest and each day's first value written on the line, a legend and "Swipe for 48 hours →"; a screen reader hears one summary ("Temperature: 33° at Now, highest 34° at 2 pm today, lowest 24° at 4 am Tuesday. Chance of rain: highest 60% at 4 pm today.") | `LineBarChart`, `ChartBar`, `ChartMark`, `chart::draw`, `chart::summary` |
| **A low-to-high bar on a shared scale**, **a thin meter**, and **a row of columns** with their labels (the rain in the next hour; a column of nothing is a thin line) | `RangeBar`, `Meter`, `ColumnBars`, `chart::range`, `chart::meter`, `chart::columns`, `chart::columns_spoken` |
| **A zoomable layered picture**: layers drawn together (below, the frame playing, above), a dot at a point, pinch up to 5×, drag while zoomed, double-tap to fit; a screen reader zooms with increase and decrease; `zoom-changed` lets the app stop its sideways swipe while zoomed | `ZoomPicture` |
| **A timeline**: Play / Pause filled in the accent, the handle (a slider a screen reader steps, "Picture 3 of 15, 2:45 pm"), the time, an optional colour key with its ends' words; the newest frame holds 1.5 s, the others 0.5 s | `Timeline`, `frames::Playback`, `frames::spoken` |
| **The map point picker**: OpenStreetMap's own raster tiles (`tile.openstreetmap.org`, through `plenty_sync::tiles`, kept 7 days in the app's cache), drag, pinch, Zoom in and Zoom out buttons (for screen readers and one hand), a tap drops the pin, "© OpenStreetMap contributors" always on the map, a bottom card with the name, "−35.28, 149.10 · tap the map to move the pin" and one action. No Google | `MapPicker`, `MapTile`, `map::MapView`, `map::coords`, `map::pin_line` |
| **The top bar's own lines**: a big figure with a picture beside it, a strong line and a plain line (spoken as one), and dots for pages, each a 24px target naming its page, "showing" for the chosen one | `TopBar.big`, `big-picture`, `strong-line`, `plain-line`, `lines-spoken`, `dots`, `dot`, `dot-chosen` |
| **Warning levels** for the warning card: severe, warning, information, each a tone that passes 3:1 on the cards and pages of every theme with a colour on it at 4.5:1, and a word spoken first | `warning::Level::tone`, `Level::word`, `WarningCard.tone` |
| Icons `minus`, `place`, `play`, `pause` | `ui/icons/` |

Not added, already there: the header card's icon, the warning card, first open with Join Plenty Connect.

Also 14 Dec, Plenty Wallet's pieces (Wallet handover §5.2, §5.5 and §12 items 9 and 10, branch `wallet-core`), each
off until an app uses it, so the other apps look as before. On the sample's "Wallet pieces" screen (Settings, Sample
checks):

| What | Where |
|---|---|
| **A chooser screen** (Add to your wallet): the top bar with back and the title, groups of rows each with its small label, every row an accent icon, a name and a line under it, then a note in the quiet colour at the bottom. A Settings page couldn't be used as it is: it has a search box and a header card the mock-up doesn't | `ChooserScreen`, `settings::make::chooser_row` |
| **Selecting in any list** (Wallet's stacked cards): already there as `SelectBar` (×, "2 selected", actions as icons, ⋮ with `PlentyMenu`) and `arrange::Selection`; added what a screen reader hears for a card, "FreshMart Rewards, selected". The accent ring and the tick on a card are drawn by the card itself | `arrange::Selection::spoken`, `words/core.json` `plenty_core_named_selected` |
| **Pictures read in Rust** (not a screen piece, but for the screen): PNG, JPEG and WebP, upright by EXIF, made smaller to a longest side, as RGBA for Slint | `picture` |

Not added, already there: the share sheet, the colour picker, the form screen with its pinned Save, Undo messages.

### Plenty Recipes' pieces (branch `recipes-core`, 15 December 2026)

| What | Where |
|---|---|
| **The + with a menu above it** (Books: New book · Scan a cookbook · Import a PDF book): the ⋮ menu's card, drawn above the + at the bottom right instead of under the top bar's ⋮; everything else as the ⋮ menu (a tap outside or Back closes it) | `PlentyMenu` `at-action` |
| **Eleven icons** on the 24 grid: `recipes` (a pot), `basket`, `history`, `book`, `plan`, `timer`, `link`, `heart` and `heart-filled`, `edit`, `stop` (Recipes handover §7.1, §12 #8) | `ui/icons/README.md`, `icons.rs` |
| **Reading web pages** (not a screen piece): JSON-LD, meta tags, microdata, a page's words in its own character set, addresses made whole, the safe-hop rule (Standard §4.4 "HTML reading: `scraper`"; Warranty's own copy moves here next) | new crate `plenty-web` |

Not added, already there: the pinned Save and "Save your changes?" (`FormScreen` `ask-saves`), the selection bar, chips in the top bar, Undo messages, the bin explained once, the share sheet and Send once, the Notifications page with a time row.

Also 15 Dec, Plenty Notes' pieces (branch `notes-core`, Notes handover 1.1.0 §5.5, §5.6, §5.7 and §11): **`FormatRow`** (the formatting row: in the app colour above the keyboard with curved top corners, the 13 tools as the design's line icons in its order, 48dp each, spoken by 0.20.4's names, scrolling sideways); **`MarkdownEditor`** (the note's text box: keeps its selection, which the app can move); **`MarkdownView`** (the formatted view with Slint 1.20's `StyledText`: headings, lists, boxes ticked in the accent with the words crossed out, tables, quotes, code, links that open the browser, pictures in place; a web picture shows only its words and is never loaded); **`FindBar`** (Find in note in the top bar: "3 of 7" or "None", Previous match, Next match, Close find); **`GroupedMenu`** (the ⋮ menu in groups with lines between them and an optional label over each, ticks for Sort by / Show as). A note's top bar with no title is `TopBar` with an empty title and the app's own icons as children (the handover's §11 item 8 needed nothing new). The rules are plain Rust in `plenty_ui::markdown` (the tools, the blocks, find, plain words, the PDF's blocks, and `tick` for a box tapped in the formatted view).

- **Branch `recorder-core` (15 Dec, Plenty Voice Recorder's pieces, part 1):** no new screen pieces yet; the sample's **Voice Recorder pieces** screen (screen 27, Settings › Sample checks) tries the sound pieces with plain buttons. Part 2 adds the waveform (live, seekable with markers and trim handles, spoken as a slider), the player card above the bottom bar, the action tab (Record inside the bar, tap and hold, showing the time), Notifications rows for an app's own kinds, and live widgets.
Also 15 Dec, Plenty Plants' pieces (branch `plants-core`, Plants handover §5.5, §5.6, §6.5 and §12.1 items 5 and 6), each off until an app uses it. On the sample's "Plants pieces" screen (Settings, Sample checks): **`LineChart`** (readings over time fitted to the width: a line with a dot on each reading, the highest and lowest readings' words on the left, months along the bottom; a screen reader hears every reading and its day, "Height: 58 cm on 1 June, … 82 cm on 2 December."; the maths is `chart::over_time`); **`ModePicker`'s tiles take a second, quieter line** (`PickerTile.detail`, "Canberra · 5 plants"; "" keeps today's one-line tile) and **a row under the tiles that opens a page** (`footer-title`, `footer-line`, `footer()`: Plants' "Homes and spots · Add, rename or change homes ›"). An app that builds `PickerTile` in Rust adds `detail: "".into()` when it moves up (Calculator). Not added, already there: the pinned Save with Save your changes?, the chooser screen, top-bar chips, selecting, the bin, Make it yours with Widgets; the pencil for Edit comes with `recipes-core` (0.19.0).

Also 16 Dec, Plenty Music's pieces (branch `music-core`, Music handover §12 items 3, 4 and 7), on the sample's "Music pieces" screen (29): **`MiniPlayer`** (cover, title, "artist · source", Play/Pause, Next, the accent progress line, on the card colour so it works in all three themes); **`SeekBar`**, **`PlayerControls`** (shuffle, previous, the big accent Play/Pause, next, repeat with "this song"; accent when on) and **`Pill`** (the output, Lyrics, Up next, the sleep timer's moon) for full-screen players (Now playing, Car mode, Camera later); **`SliderRow`** (an equaliser band, spoken "1 kilohertz, plus 3 decibels"); **`ArrangeRow`** (name, line, Move up, Move down, optional switch, optional remove); **`TilePalette`** (eight colours for mixes and radio tiles, each fine with white words). Icons: next, previous, shuffle, repeat, repeat-one, queue, lyrics, speaker, up, down, download, downloaded, offline. Not added, already there: the bottom bar, chips in the top bar, the ⋮ menu, selecting, the bin. The bottom bar's pill colour (lighter shade of the app colour, family answer 52) is left to the Plenty Core chat.

## For the Standard and the layout sheet

- **(15 Dec, Plenty Notes)** A thing whose name is typed at the top of its page (a note, a recipe, a plant) has no title in its top bar, and its own icons (Find, Show formatted / Edit, Pin) sit before ⋮ (Notes handover §11 items 2 and 5). The formatting row's 13 icons are part of the family's set (`format-*`).

00. **Help and About** (Standard §8, layout sheet page 4): Help · Send feedback · About · **Plenty Software** (opens plentysoftware.org). Declan, 14 December 2026.
0. **Words** (Standard §8): "Sync with another device", "Transfer between devices", "Bring in a copy" (above).
1. **Settings row icons** (Standard §8, layout sheet page 4): every main-page row has an accent icon. Plenty Connect's row uses the one-colour Plenty Connect logo; Make it yours a paintbrush; Format a ruler; Language and region a globe; Send feedback an outline speech bubble with "!".
2. **The Settings gear** (Standard §5.1, "always a gear"): it's now a plain six-tooth gear. The Standard could show it, so no app draws a spiky one.
3. **Widget style** (layout sheet page 5): its choices are Match the app, Light, Dark.
4. **Recycle bin** (layout sheet): the sub-page style above, and the word **Bring it back**.
5. **A GitHub standard** (Declan, 14 December 2026): every app's GitHub page looking the same: the README's layout, the links, the help questions, the screenshots (Pixel 9a, true black, the same screens in the same order) and the wording. Plenty Core will draft a proposal from today's repos for the Standard's next version. Each release's own steps are in `docs/APP-RELEASE.md`.
6a. **To Do's pieces** (above), for the layout sheet: the arrangeable grid (hold, drag, jiggle, Move earlier / Move later shown while one card is selected), choice cards on their own full step, the form screen's pinned Save and its one question on leaving. Screen readers hear the hold as "Expand" (Slint can't yet name an action "Arrange"); To Do's ⋮ "Arrange lists" covers it.
6b. **Weather's pieces** (above), for the layout sheet: the list picker, the charts, the zoomable picture with its timeline, the map point picker (OpenStreetMap's tiles and its attribution), the top bar's own lines and dots, and the three warning levels' tones. The map picker adds Zoom in and Zoom out buttons the Weather mock-up doesn't draw: pinching can't be done with a screen reader or Switch Access.
6c. **Wallet's chooser screen** (above), for the layout sheet: a screen of grouped rows with icons and lines and a
    note at the bottom, no search, no header card (Wallet's Add to your wallet; any app's "add from…").
6d. **Warranty's pieces** (branch `warranty-core`, shared with Budget), for the layout sheet: receipt tiles two
    across (thumbnail or file icon, a kind badge, line 1 bold, line 2 wrapping to two lines; hold selects), the
    viewer (photo, PDF pages, a card for anything else, the card under it), the receipt scanner (the teal outline and
    four round handles, Turn · Whole photo · Add a page · Take again, Keep this receipt pinned), and the form's
    "Save your changes?" (Save in the accent, Cancel outlined, Don't save in red on the left: Standard 3.2.0 §6.4,
    `FormScreen`'s `ask-saves`; To Do and Wallet keep "Throw away your changes?" until they move). Twelve new icons
    in the family style: change, share, camera, scan, calendar, file, copy, turn, whole, add-page, again,
    open-elsewhere. GIF pictures (their first frame) are now read too, so Wallet reads a shared GIF on its next Core
    update.
6e. **Budget's pieces** (branch `budget-core`), for the layout sheet: first open's own steps as full screens
    (`StepScreen`: "Step 1 of 2" small and grey, a big title on the left, its line, the main button pinned) with
    radio cards (`RadioCard`, the round mark on the left, an accent edge on the chosen one) or a tick list
    (`TickList`, ✕ on a row written in) and Write your own (`WriteYourOwn`, a box and an outlined Add); the period
    switcher (`PeriodSwitcher`: ‹ name ›, pinned under the bar); a donut with its total in the middle beside its list
    (`DonutChart`), rows of bars (`BarRows`) and a thin progress bar (`ProgressBar`), each read as one full sentence;
    the chart palette (eight colours a theme, each 3:1 on its cards: `chart::palette`), the "over" colour (lighter
    than Delete's red, always with ⚠ and the word) and the money-in green (`PlentyTheme.over`, `money-in`); colour
    swatches that wrap (`SwatchPicker`, 48dp and more, the chosen one ringed, "Colour 4 of 8, chosen"); a time row in
    Settings (`make::time`, the shared `TimePicker` on a tap); two icons, `account` (a card) and `goal` (a target).
6. The Calculator handover's own list (its §12) still stands: an app's own top-bar icons (like History); Notifications hidden when an app has none, Permissions "hidden when the app needs none"; Calculator's exception in §19.6; Calculator's picker in §18; the listing's new tools at release.

## For the Kotlin apps (before their move)

The Kotlin apps still say "Sync with your other phone", "Move to a new phone" and "Bring in". The Rust apps say "Sync with another device", "Transfer between devices" and "Bring in a copy" (`crates/plenty-ui/words/core.json` has the exact words).

Still saying "phone" in the pairing and Move steps ("Pair a phone", "Waiting for the other phone…", "Scan another phone's code", "Send to a phone nearby"): left as they are for now; a design round could decide whether every one becomes "device" (STATUS, Open questions).

The Kotlin apps still have the filled Send feedback icon, the palette for Make it yours, the globe for Format, and the spiky gear. If they should match the Rust apps before their rewrites, those four icons change in `plenty-apps` (`res/drawable/plenty_ic_feedback.xml`, `plenty_ic_palette.xml`, Format's row, and the gear). Nothing is needed otherwise: each app gets the new look when it's rewritten.

## Voice Recorder's screen pieces (branch `recorder-core`, part 2, 15 Dec)

- `Waveform`: a sound's bars from the middle; live while recording (newest at the right, not read out), then seekable with the played part in the accent, markers as flags, spoken as a slider ("At 12:04 of 42:18", a swipe moves five seconds), or two trim handles with the kept part lit (`cut` lights the outside). `plenty_ui::waveform` does the sums (bars fitted to the width keeping the loudest, the newest while recording, places, clocks, the words).
- `PlayerCard`: the card above the bottom bar: name, "12:04 of 42:18", a progress line, Back 10 seconds, Play or Pause in the accent, the speed (tap to change).
- `RoundButton`: a round button with its word under it (filled in the accent, or outlined; `danger` makes it red): Voice Recorder's big Record and its Discard · Pause · Save.
- `BottomBar`: an action tab can show words in its pill (`action-text`, the time while recording) with `action-line` under it ("● Recording"), its own spoken words, and a hold (`action-holdable`, `held(i)`; the tap that ends a hold doesn't also choose it). Tabs and other apps are unchanged.
- The Notifications page's own rows were already there (`settings::notifications` with each kind's switch and ⓘ); nothing new was needed.
- Icons: `mic`, `lines`, `star`, `star-filled`, `back-10`, `forward-10`, `list`, `flag`.
- The shell's widgets: `live_clock(view, since_ms, running)`, a `Chronometer` that counts by itself, so a widget's time moves every second while recording without the app waking (Android limits widget updates).
