# Plenty Core: changes

Every Plenty Core release, newest first, with what changed and the code changes an app makes when it moves past that release; an app on an older Core reads every section above its own version.

## 0.35.5 (January 2027)

Every store sealed on the phone by default, for everyone, with a key lost for good handled without losing anything; the restore check counts a store the app keeps sealed; the big title folds without flickering.

### Every store sealed by default

- **Lock the data on this phone is on for everyone** (Declan, 2 Jan 2027: "all the Plenty apps, all the data should be encrypted within the app"). `plenty_ui::data_lock::is_on(None, _)` is now true whether or not the phone is joined (until 0.35.5 it was on only when joined). The switch's line reads "On, as it is for everyone"; the person can still turn it off, after the same question.
- **Nothing new to seal with:** at the first open the app's data key is made (32 random bytes, wrapped by an Android Keystore AES-256-GCM key with no passphrase and no user authentication, in the phone's TEE; StrongBox isn't needed). `apply_data_lock` seals the store's records step by step, its kept files and thumbnails, and then the database file whole. An existing plain store is sealed once this way: the new file is swapped in only when it's whole, and a phone that stops part-way keeps the old one (`sealing::settle` at the next open).
- **`plenty_shell::secret::apply_data_lock_checked`** (use it at the app's start, in place of `apply_data_lock`) first asks the Keystore whether the kept key still opens (`data_key_state`, `PlentySecret.dataKeyState`). There are four answers (`plenty_store::datakey::KeyState`), and only a key gone for good ever starts again:
  - **open**: the key is used;
  - **fresh**: the first open, so a key is made;
  - **gone**: the Keystore key is missing or invalidated, as on a new phone, after a restore from a backup or after a factory reset;
  - **failing**: the Keystore isn't answering just now, so nothing changes and the app says to try again later.
- **A key gone for good never loses data:** with nothing sealed, a new key is simply made. With the store sealed (or sealed with no key kept), **`Store::start_again`** moves the database, its `-wal` and `-shm`, any swap left part-way and the kept files, whole, into `unopened-<stamp>` beside the store. Nothing is deleted. The old wrapped key is kept in the preferences beside it (`plenty_data_key_old_<stamp>`), and the store starts empty under a new key. The app shows `plenty_ui::data_lock::started_again`:
  - joined, "This phone's key for your data changed… getting everything again from Plenty Connect", with Got it;
  - not joined, Bring in a backup as the main button.
- **The old copy stays until the person removes it:** Settings › Your data lists each one (`data_lock::kept_aside`, "Old copy from 2 Jan 2027"), and removing it asks first (`remove_question`, then `Store::remove_kept_aside`, which removes nothing but an `unopened-…` folder beside the store).
- **Open-time cost:** Check's new step "How long a store takes to open, plain and sealed" times open and a first whole read for 0, 1,000 and 10,000 made-up records in a release build (`open_cost`). Sealed costs about 40% more than plain: 3 ms against 2 ms for 1,000 records, and 28 ms against 20 ms for 10,000. Sealing 10,000 records once took 140 ms. The table is in SECURITY.md.
- **Checked:**
  - unit tests: a lost key keeps the old copy whole and openable with the old key, a swap stopped part-way moves aside whole and never becomes the new store, only a key gone for good starts again, and the words;
  - the sample's own store opens the way every app's will, through `apply_data_lock_checked` at start with the default on, so Screens walks a store sealed on its first open; a start that had to start again says `started_again` once;
  - the sample's Lock the data check on an emulator: the Keystore's answer, and a made-up store sealed under a made-up key that's then taken as gone (the same `datakey::step`), started again with the words it shows, its copy kept and then removed.

### The restore check: a store the app keeps sealed

- **`"kind": "log"`** in an app's `tools/restore.json`: for a store only the app can read (sealed, so `content query` can't), the check reads the last line the app wrote to the phone's log that matches the store's `line` ("restore: contacts (?P<n>\d+) in Talk, (?P<pinned>\d+) pinned"). Its `n` must be every record sent, and each other group the records sent with its `counts` field set. A short count, or no line at all, is a problem; more than were sent counts as twice. `check_spec` refuses a line without its groups.
- Unit tests on made-up log lines (`tools/test_restore_check.py`): right, short, a lost pin, no line, more.

### Restore and Household wait for the test server

- **`app-restore.yml` and `app-household.yml` wait for Plenty Connect's test server twice before anything starts:**
  - on the runner, for its health page;
  - inside the emulator, for a 200 from 10.0.2.2:18990 through the emulator's own `nc`, before the app is installed.
- Each wait is up to 3 minutes, with the tries logged. Until now the runner waited 25 s and then went on without a word, and nothing waited inside the emulator, so a walk could start against a server the emulator couldn't reach yet (Talk's Household once did).
- A server that doesn't answer fails plainly: "Test server didn't start", naming the address, with the end of the server's log.

### Set-up, rerun: Android's Back leaves it

- **Android's Back now leaves Settings › Set-up, rerun from any step, back to Settings**, the same as the top bar's back arrow (as Plenty Connect 0.36.7). The rerun changes nothing, so leaving is right. The foot's Back button still steps back a step, and leaves on the first. `SetupRerunScreen` and `plenty_ui::setup_steps` say so, and the sample does it.
- **Checked by Screens:** in the sample, Next twice reaches step 3, the foot's Back goes to step 2, and Next goes to step 3 again. Then Android's Back must land on Settings, with the Set-up, rerun row in sight and no step words (`rerun_back_check`, in a shard of its own). The foot's buttons are found as the lowest with their words (`tap_lowest`), since the top bar's own Back has the same words. The list of buttons keeps one of each name, and in round 2 that was the top bar's, so the check left the rerun where it meant to step back. `tools/test_screens_offline.py` tries this on a page with both Backs.

### The big title folds once

- **`TopBar`'s large title folds into the bar at 72 px and unfolds only back at 4 px** (from Talk 0.25.8). Until now it did both at 24 px, and it flickered near the top, because the bar's own change of height moves the list under it. `plenty_ui::topbar::title_folded` does the same in Rust, with Talk's test of a slow drag under bars 0 to 60 px shorter: it folds once and unfolds once.

### For app makers moving to 0.35.5

- Call `apply_data_lock_checked(phone, &store, data_lock::is_on(kept, joined))` after `Store::open`. On `Applied::StartedAgain`, show `data_lock::started_again(app, joined)` once ("bring_in_backup" opens the app's Bring in), and start a full pull when joined. Add `data_lock::kept_aside(&stamps)` to Your data, the stamps coming from `Store::kept_aside(dir)`. An app that didn't seal by default before now seals once at its first open after moving, so run it off the screen's thread, as before.
- Send Android's Back on Settings › Set-up, rerun to the same place as `SetupRerunScreen`'s `go-back`, which leaves for Settings, not to `back`, which steps back a step.
- An app with a `"log"` store in its `tools/restore.json` writes that line to the phone's log once its first pull has brought the records in, and again at each open.

## 0.35.4 (January 2027)

Where's this number from? for Talk (T12), and two pieces Plenty Connect waits on: Settings › Set-up, rerun (A14) and the join-progress hook for Getting your things (A23). Every Settings row is spoken without its empty parts.

### Where's this number from? (T12)

- **`plenty-numbers`**, a crate of its own: `look_up(number, home)` gives a phone number's kind (`Kind`: mobile, landline, landline or mobile, free call, premium rate, shared cost, internet phone, personal, pager, company, voicemail) and where it's from (its region, country and, for a landline at home, its place), with `line()` for a list ("Mobile · Australia", "Landline · London"), `said()` for the number's page ("A mobile number from Australia. Worked out on this phone, from the number alone."), `written()` and `international()` ("0491 570 156", "+61 491 570 156") and `e164()`.
- **Every country libphonenumber has:** its numbering (calling codes, prefixes, each kind's pattern, how numbers are written) and its English places for landline ranges, from libphonenumber 9.0.46 (Apache-2.0; `data/SOURCE`, `data/LICENSE-libphonenumber`). Packed with zlib and unpacked on the phone (the numbering once, one calling code's places at a time): 37 KB and 1.1 MB, inside `NUMBERING_BUDGET` (64 KB) and `PLACES_BUDGET` (1.5 MB), which a test holds. `tools/numbers_data.py` makes the data again from a libphonenumber release; the same release gives the same files.
- **Its licence goes with it:** the crate is GPL-3.0-or-later AND Apache-2.0 (cargo-deny reads both); the data's Apache-2.0 licence and a NOTICE of what was changed are in `data/`, and the crate's README says so. Settings › About credits "libphonenumber data (Google), Apache License 2.0" by itself in every app that uses the crate (`plenty_model::credits`, added when the data is first read or by `plenty_numbers::register_credit()` at start); an app that doesn't depend on `plenty-numbers` carries neither the data nor the credit.
- **Nothing goes out:** no lookup service, no carrier names (a ported number's carrier would be wrong), no crowd-sourced caller names. The README lists what it can't do, with why.
- Unit tests on made-up numbers only (ACMA's and Ofcom's ranges for drama, the US's 555-01xx); every pattern is read and every calling code's places unpack in order.

### Settings › Set-up, rerun (K24, Connect's A14)

- **`SetupRerunScreen`** (`pieces/foundations.slint`; the redesign's page 41): "Walk through every option again. Changes nothing". The step's words over a bar for each step ("Step 4 of 8 · Away from home"), the eye note ("You're looking, not starting again." "Nothing changes unless you change it."), **What you have** and **New since you set up** (`SetupChoice`, each a button that opens the choice, the new ones marked New), and Back and Next at the foot.
- **`plenty_ui::setup_steps`**: `Rerun` over the app's `Step`s and `Choice`s (each with the version it came in), what's new since the version it was set up with (`newer`), Next and Back (leaving at either end; Next says Done on the last step), the words and the Settings row's words (`row_words`). Walking it changes nothing.
- **Checked by Screens:** the sample's Settings › Set-up, rerun walks made-up steps of Connect's set-up.

### Getting your things: the join-progress hook (Connect's A23)

- **Each app keeps how far its first pull after joining has got** (`plenty_sync::state::Getting`: so far, of how many once the server counts them, done), written by the round every 200 things and at its end; a new join starts it again. The family door's `state` answer carries it (`gettingSoFar`, `gettingOf`, `gettingDone`; an older app answers without them, and an older asker ignores them).
- **`plenty_sync::join_progress`**: each app's place (`app_join`: not here yet, not joined, getting, stopped with its words, joined with what came down) and the one card over them all (`joining`: "3 of 4 apps joined", the things so far and in all, the bar's fraction). **`plenty_ui::joining`** has the words for `ProgressCard` ("1,204 of 1,330 things", "About 20 s left") and each app's line ("Joined · 212 contacts", "Installing… joins by itself").
- **Checked by Screens:** the sample's Settings › Getting your things draws the card over made-up apps.

### Spoken without empty parts

- **Settings' Fixed row** read "Running, ." when it had no value (`title + ", " + value + ". " + line`); it now says only the parts it has. The address row no longer says "Server address: " without its value, a What's new change without a line no longer ends in ". ", and the storage meter's parts are spoken the same way.
- **`tools/test_slint_labels.py`** (run by Check) reads every Settings row's and set-up choice's screen-reader words in the pieces, works each out with every part empty or not, and fails on a stray comma, full stop or colon.

### Screens: the clean emulator snapshot can't hang a walk

- **`app-screens.yml`'s clean emulator snapshot step has its own limit** (12 minutes; it takes about 1). Talk's Screens hung in it for the walk's whole 90 minutes on 1 Jan 2027, in the emulator runner's "adb emu kill" after "OK: killing emulator, bye bye". The step's script now closes the emulator itself (90 s for "adb emu kill", 60 s more for it to go); if that hangs, the emulator is stopped, its half-made snapshot thrown away, and it's booted cold and closed once more. Hung twice, the step fails by name ("The clean emulator snapshot step hung"), nothing is cached, and the next run makes it again. The walk's own limit and every check are as they were.
- **`tools/test_snapshot_step.py`** (run by Check) holds the step's limit, its second try and its plain failure in the workflow, and runs the step's own script on a made-up emulator that closes, hangs once and hangs twice.

### Screens: rows seen and not walked are stepped back to

- **At a page's end, rows seen and not walked are gone back to** (`tools/screens.py`: `step_up`): after the end's slow pulls, the list is pulled down about a third of its height at a time, starting on the highest row in sight (never on the page's header), once more in the margin if that moved nothing, with a look after every step. A row that comes wholly clear of the header (`clear_of_header`) is walked, and stepping stops when every seen row is walked or the page's top is reached (at most 60 steps on a page). A row still not walked stays a problem. Weather pieces' last rows had beaten the walk four rounds running, each time a different way. This time (large text on a normal phone) the header reached 410 of the screen's 640, Rough location, once and Through Do Not Disturb were passed under it on the way down, and the end's pulls in the margin moved nothing while the header's words changed, so the pull inside the list never came.
- **A swipe that began on a header tries again from the list:** every swipe from the middle (`swipe`, so `scroll`, `scroll_to_top` and the searches' `scroll_moved`) still begins where it always has. When that is above every list row in sight and the page didn't move, it goes once more from between two of those rows, never on a row, since a drag begun on a row can be taken for a tap: a first try that moved the swipe onto the rows took first open's Read the full privacy policy for a tap (the browser), and, back from another app, tapped the row that had left again and again (Add the widget, Through Do Not Disturb, Open contacts.google.com: "lost its place 40 times"). `step_up` begins between rows, or in the margin when that's off every row. Whether the page moved is judged by `list_moved`: words in new places, rows with new words, or new words anywhere below the header. Words that change where they are in the header (Weather's "updated" time) no longer count, so a swipe that moved nothing reads as the page's end or top. The sweep to Weather pieces' top began on its header at y 320, moved nothing, and counted the top as reached.
- **Checked offline:** `tools/test_screens_offline.py` walks that job's last look with the rows above it, and sweeps it to its top; first open's privacy step at large text reaches the main screen with no swipe begun on its link; and back from another app, the row that left is tapped once. Each fails on the walk before these changes.

### For app makers moving to 0.35.4

- **Nothing to change.** About shows the credits Core crates bring with them (`plenty_model::credits`) after the app's own. Talk adds `plenty-numbers` (and calls `plenty_numbers::register_credit()` at start) to show where an unknown number is from; Connect uses `SetupRerunScreen` with `plenty_ui::setup_steps` for Settings › Set-up, and asks each app's door for `state` to draw Getting your things with `ProgressCard` and `plenty_ui::joining`.

## 0.35.3 (January 2027)

The first of bundle 6's Core pieces (the switching guide), link previews for Talk, face down, pocket mode and reading over a ringing call for Talk, a swipe row that swipes around a row that holds, the review of every exported component (ENG-04's last part), and Screens fairer to the apps and to itself.

### Link previews (T3)

- **`plenty_shell::net::preview(url)`** gives a link's `Preview` (the site's name, the title, one line, the picture, and the host and address it was read from), fetched only when the person taps to load it (Talk's `LoadPreviewCard`; nothing runs by itself). It waits for the network: `preview_in_background(url, done)` runs it on a thread of its own.
- **Only names out on the internet:** https only, every redirect too (at most 3, each next address checked again: `next_address`); an IP address written as the host is refused (`PreviewError::NotAName`, the odd forms such as `0x7f.1` and `2130706433` too: `plenty_sync::net::is_ip_literal`), so is a home or private name, and a name that looks up to anything not out on the internet is refused as it's looked up for the connection itself, at every hop (`plenty_sync::http::fetch_outside_hop`).
- **Nothing kept and little sent:** no cookies, no cache, the plain User-Agent "Plenty", no language and no referrer; the first 256 KB of the page (`PAGE_MOST`), about 5 seconds for the page and its redirects (`PAGE_TIME`), and the picture on its own limits (1 MB, 5 seconds) and only a PNG, JPEG, WebP or GIF whose first bytes say so and match its type (`picture_kind`). Offline mode, the proxy or Tor and What this app sent as for every outside fetch.
- **The page's words, safely:** `og:title`, `og:description`, `og:site_name` and `og:image` (Twitter's names next), falling back to `<title>` and the description (`read_page`); scripts, styles and comments are skipped, and direction-changing and hidden characters are dropped, so a title can't reorder what's around it. The card shows `Preview::host` beside the site's own name.
- Unit tests on made-up pages and addresses; nothing in the checks goes to the network.

### Outside fetches refuse nobody's addresses

- **`plenty_sync::net::is_public_ip`**: an address out on the internet, not a home or private one and none of the addresses that aren't anyone's (`0.0.0.0/8`, which reaches the phone itself, multicast, broadcast, the documentation, benchmarking and reserved ranges; IPv6 forms with an IPv4 address inside judged by it). `fetch_outside`'s look-up now refuses anything that isn't (it refused only home and private ones: `https://0.0.0.0/` would have reached the phone).

### A swipe row around a row that holds

- **Swiping works over a row with a hold** (Talk's conversation list on a Pixel 6a: a fast swipe opened the row, a slow one held it, and the row never moved). Core's swipe handler that lets the press go straight on (0.34.3) now stays asked about the moves after it (`ForwardAndInterceptGrab`, `vendor/slint-swipe-no-delay.patch`): the row's own TouchArea took the grab at once, and the handler was never asked again. A sideways swipe past the threshold is taken as before; swipes up and down are unchanged. `tools/slint.sh`'s mark is `swipe-no-delay-2`, so a Slint folder from before is made again.
- **Checked by Screens:** the sample's Settings › Swipe a row that holds (a `SwipeRow` around a `PeopleRow` with `has-hold`); the walk swipes it left with `input swipe`, fast and slow, and fails unless the row moves and shows its Delete without opening or holding (`swipe_check`, in a shard of its own).

### The switching guide (X14)

- **`GuideScreen`** (`pieces/guide.slint`; the redesign's page 29): "Switching from Google or Microsoft", the heading and its line, the steps (`GuideStep`: a tick once done, else its number; each a button that opens it) and the footnote. **`GuideStepScreen`**: one step's numbered instructions (`GuideInstruction`), its note and its action at the bottom (the main button, and a second). The words are the app's (Talk 0.25.3 first); the sample's Settings › Switching guide shows both with the design's words.

### Exported components, reviewed (ENG-04)

- Every exported component in the shell's manifests and the app template's, with what guards it, is in `SECURITY.md` ("What other apps can reach"). Three fixed:
  - **A widget's button** counted a `WIDGET_TAP` broadcast from any app (the widget receiver is exported, as Android's widget host needs): a tap now counts only with this install's random check, which only the app's own widgets carry (`PlentyWidget.tapCheck`).
  - **Setting up a widget** (`PlentyWidgetSetup`, exported for the widget host) takes only a widget placed for this app.
  - **Instant sync's ping** is acknowledged to the push app only once Rust has taken it as this app's (it was acknowledged first).

### A quicker start for every app's screen

- **The screen's thread no longer reads the APK to find the app's library** (StrictMode in Plenty Connect's debug build: ten disk reads at its start, all from `NativeActivity.onCreate` looking for the Rust library inside the APK, about 270 ms of the screen's start). `PlentyStart`, a provider that serves nothing (not exported, made first), finds the library on a thread of its own as the app's process starts, and the class loader keeps the APK's list of files, so the screen's lookup a moment later reads nothing. The rest of the 1,085 lines in that log were other apps' (the emulator's Google apps). It comes with the shell's manifest: an app adds nothing.

### While a call rings (Plenty Talk's T14 and T15)

- **`telecom::ringing_moves(phone, face_down, pocket)`**: turning the phone face down silences the ring (face up first, then face down for most of a second), and pocket mode rings louder in a pocket or bag (the proximity sensor covered for a second while the phone isn't lying face down raises the ring's volume to the top, only when it rings out loud, never from silent or vibrate, and puts it back when the ringing stops unless the person changed it). Both off until the app turns them on. The sensors are listened to only while a call rings and let go as soon as none does (`PlentyRinging`).
- **`speech::speak_over_ring(phone, reading)`**: reads aloud over the ringing call's ring (who's calling), on the ring's stream, with no notification and no Stop reading button; it asks Android to duck the ringtone and stops by itself when the call is answered, declined, silenced or ends. An error when no call rings. `speech::stop` and `speech::speaking` cover it too.

### A second Quick Settings tile

- **`widget::request_tile_named(phone, tile, label, then)`** asks Android to add one of the app's tiles by its class (the full name, `.NewTextTile` or `NewTextTile`), so an app with two tiles can offer either (Talk's New text tile). Only a `PlentyTile` in the app's own manifest counts; another name answers `TileAnswer::Failed`. `request_tile` is unchanged: the app's first tile.

### Checks

- **Core's own Screens walks at most 40 shards at once** (`max-parallel`, a new input of `app-screens.yml`; 256 for the apps, as before), so the organisation's 60 runners always leave the apps about 20 (0.35.2's 75 walks and the self-test took them all). No walk, shard or time limit changed.
- **Screens' shards dealt by what each row really takes** (`ROW_MINUTES` and `SPECIAL_MINUTES`, measured from 0.35.2's round 5): the old table had put the time after a shard's rows on whichever row came last, so shard 8 of every nine ran 95 to 98 minutes while shard 6 ran 63.
- **A row that leaves the app no longer ends its page's walk early** (Weather pieces' Add the widget to the home screen put the home screen's pin question in front; back on the page, Through Do Not Disturb sat under the page's header with the page's end pulls already used, and was "seen, never walked": Screens 52916499439, small-phone+large-text 4/13). Back on the page from another app, the walk sweeps it again from its top and its end gets its pulls afresh; a row still not walked fails as before. `tools/test_screens_offline.py` walks a page with such a row first and last.
- **Another app's "isn't responding" is waited out, not counted against the app** (Android's Permission controller hung over the join check's camera question after the emulator lost a colour buffer: the join check's twelve looks all went on Wait and the main screen's Settings was looked for behind the question, Screens 52951039782, small-phone+large-text 6/13). When the question names another package, Wait is pressed for up to 2 minutes, each Wait in the log (`WAIT:`) and the report, the app brought back if it went behind, and the check carries on; still asking after that is a problem. The app under test frozen is still a problem at once. `tools/test_screens_offline.py` checks all three.
- **A search for a row isn't ended by a stalled screen** (the swipe check found "Settings has no Swipe a row that holds" just after the emulator's "bad color buffer handle", with the row on the screen in its own picture: Screens 53015177275, sideways 9/13). When a scroll seems to move nothing, `find_row` and `find_named` let the screen settle and scroll up to twice more before taking it as the page's end. A row that isn't there is still not found. `tools/test_screens_offline.py` stalls the screen for a scroll, and looks for a row that isn't there.
- **A search for a row goes to the page's end** (the swipe check said "Settings has no Swipe a row that holds" twice in a row, sideways 9/13, Screens 53015177275 and 53040983420, with the row on screen in its picture: the sample's Settings has 57 rows, one sideways scroll moved about two, and `find_row`'s 20 scrolls ran out with row 45 just brought on screen and never looked at). `find_row` and `find_named` now take up to 80 scrolls (still stopping at the page's end) and look at the screen after the last one. A row that isn't there is still not found. `tools/test_screens_offline.py` looks for row 45 of 57 and for a row that isn't there.
- **The speed check's first open waits out another app, and says what was in front when the tabs aren't found** (round 7's timing, Screens 53063699724, saw nothing of the sample's on the screen for over a minute, though it drew its frames, and failed with "at the bottom: nothing"). `screens.py`'s new `pass_first_open` waits out another app's "isn't responding" (each Wait logged) and gives the app up to 60 s to draw something before first open; the look for the tabs takes up to 30 s (was about 12), waiting out another app's question between looks. The app under test frozen still fails. No measured time includes these waits, and the limits are unchanged: a warm first frame over 1,000 ms or a tab switch over 300 ms fails; the cold start is reported. When the tabs aren't found, the check prints each app's words on the last look and the timing job keeps the look and a picture (`timing-<app>-look`). `tools/test_screens_offline.py` passes first open behind System UI's question, and fails it when the app itself froze.
- **A row slid under a page's header card is held back, not tapped** (small phone at large text, Weather pieces' Through Do Not Disturb hidden under the card, its middle on the header's words: "did nothing twice", Screens 53084433735, picture 077). Not a layout fault: the header's words box fits its words, and the rows scroll under the card by design; the walk's choice of where to tap was wrong. A row as wide as a list's with one of the header's buttons (the place dots) wholly inside its box, drawn before it, now counts as under the header, and the walk pulls it out before tapping it.
- **Back to Settings waits for each Back to show** (the large-text walk's Backs from Weather pieces went past Settings and out of the app: "lost its place", Screens 53084433735, picture 075). After each Back, the walk waits up to 6 s for the page to change before it presses another. `tools/test_screens_offline.py` checks the row under the card (from picture 077's look) and a Back that shows 3 s late.
- **The page's end pulls drag inside the list when the margin moves nothing** (small phone at large text: 12 pulls from the Back button's half-way mark, 4 px in and left of the list, moved nothing, and Weather pieces' Rough location, Through Do Not Disturb and Add the widget, passed under the card on the way down, were seen, never walked: Screens 53103994719, 4/13). Not a layout fault: the list's end scrolls clear of the card, and a person reaches those rows by dragging the list back up. A pull that changes nothing is made once more from just inside the list's rows, and the report says so. The 12-pull limit is unchanged; `pull_down_a_little` is the only drag that starts from that margin. `tools/test_screens_offline.py` checks it with a margin that takes no drag.
- **ammonia 4.2.7 → 4.2.9** in `Cargo.lock` (RUSTSEC-2026-0756, a panic on deeply nested CSS in a `style` attribute, reached through `plenty-privacy`; Check's cargo-deny job flagged it on 1 Jan 2027). Same dependencies; no ignore added.
- **Lint's text report gone from the shell's four Gradle modules** (`textReport` and `textOutput = file("stdout")`, deprecated, wrote a file named "stdout"): Lint still stops the build on any warning, and Check keeps its HTML and XML reports when it fails.

### For app makers moving to 0.35.3

- **Nothing to change** for 0.35.3's pieces (`PlentyStart` comes with the shell's manifest; `ringing_moves`, `speak_over_ring` and `request_tile_named` are new calls, nothing old changed); Talk's preview card calls `plenty_shell::net::preview_in_background` from its Load button, and shows `host` beside `site`.
- **`fetch_outside` refuses more addresses** (`0.0.0.0`, multicast and the other addresses that aren't anyone's); nothing out on the internet is affected.
- **Slint is made again** on the first build (`tools/slint.sh`'s new mark), with the swipe fix.
- **A widget button's tap needs the shell's check:** an app that builds its own `WIDGET_TAP` intents (none does) adds `PlentyWidget.tapCheck`.

## 0.35.2 (December 2026)

Bundle 5's Core pieces, the rest of Lock the data on this phone (C4), the emergency sheet and the letter (pulled in from 0.35.3), and four items from the outside review (DES-03, DOC-04, HEALTH-01, ENG-04).

### Lock the data on this phone, the whole of it (C4, SEC-05)

- **The whole database is encrypted** while the lock is on: SQLite is now SQLCipher (rusqlite's
  `bundled-sqlcipher-vendored-openssl`, rusqlite 0.43: SQLCipher 4.20 on SQLite 3.54.1, and OpenSSL 3.6 built from
  source, as rusqlite has no cipher build without it),
  under the app's own data key, given raw. Record names, ids, dates, sync records and the change history go with
  it; each record's data stays sealed on its own as since 0.35.0. A plain file opens as before.
- **Turning it on or off copies the file** into a new one beside it (`sqlcipher_export`), swapped in only once it's
  whole: a phone that stops part-way keeps the old file and starts again (`plenty_store::sealing::settle`, run by
  every `Store::open`). The old file is overwritten with zeros before it's removed (on flash storage that can't
  promise every old block is gone; Android's own file encryption covers those).
- **Kept files and thumbnails are sealed too** (`plenty_store::sealing`): files in 64 KiB pieces, each AES-256-GCM
  with its number and whether it's the last, so a piece changed, moved, dropped or cut off never opens; thumbnails as
  one sealed blob tied to their name. A file kept while locked is sealed as it's written, with the same hash it
  would have had. What sync sends the server is the file itself (`SyncSource::open_file` reads it opened).
- **The shared folder is emptied** when the lock goes on (`plenty_shell::files::clear_shared`), so no plain copy made
  for another app stays behind; `files::shared_folder` is where `Store::plain_copy` puts one.
- **Not sealed:** map tiles in the cache (the public map's pictures, kept 7 days as OpenStreetMap asks); Android's own
  file encryption covers them.
- A test reads every byte of `store.db`, its write-ahead log and every kept file after locking, and finds no words,
  no collection names, no ids and no SQLite header; another stops a file's sealing part-way and finishes it.

### Send my settings (C14)

- `plenty_backup::send`: an app's settings only, group by group (`Group`, privacy groups unticked to start:
  `ticked_to_start`), as a pack (`pack`) to another of my phones through Plenty Connect (`to_my_phone`, private), to
  someone at home (`to_someone`, view only, they choose) or to a file (`file_name`). Secrets, this phone's own
  settings and anything not in a group never go. The other side reads it (`unpack`, `incoming`) and takes only the
  groups it chooses, each setting through the settings file rules (`take`): a crafted pack can't set a PIN, a server,
  a setting the app doesn't have, or turn a privacy switch off. The main button says how many (`button_words`).
- The pages: `SendSettingsPage` (Copy to, Which settings, "Copy 2 groups") and `TakeSettingsPage` ("Use them",
  "Don't use them").

### Ring a lost phone, and I'm OK (K10, X13)

- `alarm::Ring::found` and `RingLook::Found`: a lost phone rung at full volume straight away on the alarm stream,
  buzzing, its plain ringing screen over the lock screen with the title, the finder's line big ("Found it? Ring Alex
  on 0491 570 006") and one big Stop ringing, which works without unlocking. Never a Snooze; it stops by itself
  after 5 minutes (`FOUND_STOP_AFTER_MIN`).
- `notify::Notice::unlock_first`: every button asks for the phone's own unlock before it does anything (Android 12
  and later; before that the button opens the app, which Android shows only once unlocked). For I'm OK: never
  answered from over the lock screen, never in the way of unlocking.
- `ImOkScreen`: the full-screen I'm OK the notice opens (large text, the huge I'm OK, I'd like a call, when it asks
  again, and what happened once tapped). Once answered, its buttons say so and can't be tapped again.

### One My card across the apps (CODE-S-01)

- The family door answers `my-card` (`family::MY_CARD`, `MyCard`, `my_card_from`): the person's own My card, kept by
  Contacts (Talk answers it through `SyncApp::my_card`), for the other Plenty apps on the phone, which read it instead
  of keeping their own. Only apps signed with the family's key can ask.

### Checks

- **Android Lint fails Check** (ENG-04): the shell's four libraries, on any error or warning; only the checks that ask
  what's newest upstream are off. Every fault Core had is fixed, none baselined.
- **What Lint found, fixed:** the shell checks each permission before the call that needs it and gives its usual "can't"
  answer without it (location, the microphone, Bluetooth names, the phone's state, vibration, the full-screen ring
  and call screens, exact alarms and more), holds the camera's and the map's views weakly, guards the Plenty account's
  service with Android's ACCOUNT_MANAGER permission, and draws a widget tap off the main thread. What stays
  suppressed carries its reason in a comment beside it.
- **StrictMode in debug builds** (ENG-04): `PlentyActivity` logs disk and network work on the screen's thread and
  leaks; release builds are untouched.
- **Screens walks in nine shards, thirteen for the long screens** (was seven and ten; 0.35.2's pages took shards to
  108 minutes): round 5's longest ran 98 minutes, under the unchanged limits.
- **Screens' prep caches Core's own crates** with the Rust cache instead of sccache, whose thousands of small
  entries filled GitHub's 10 GB cache for the repo and pushed out Sample APK's (app-screens.yml).
- **STATUS at most 40 lines** (DOC-04): Check fails Core's longer one, and `tools/app-lint.py` every app's; the
  history goes in `docs/HISTORY.md` (Core's moved there).

### Pieces

- **Widgets in the new look (N2, T29; `plenty_ui::widget_look`, `pieces/widgets.slint`):** each widget can be
  Solid, Tinted, Glass or Clear, in the app's colours, the theme's, matched to the wallpaper, or one colour, with
  round, soft or square corners. Its own settings page has a live preview on a wallpaper and Add to home screen.
  Words always read at 4.5:1: a widget that's too see-through is made less so (`draw`). Glass is see-through with a
  faint edge: neither Slint nor Android's widget views can blur what's behind.
- **Widgets, tiles and shortcuts (C6; `plenty_ui::reach`):** one page in Make it yours lists the app's widgets, its
  Quick Settings tiles (Added or Not added; on Android 13 and later a tap asks first) and its long-press shortcuts,
  with how to add each. Pinning a widget and adding a tile are the app's callbacks.
- **Statistics (T26; `plenty_ui::stats`, `StatNumbers`, `WeekBars`, `StatBars`):** big numbers, a week strip and
  bars for the top few, counted on the phone.
- **The scanner frame (T18; `plenty_ui::viewfinder`, `Viewfinder`, `FoundOutline`):** the camera app's photo in the
  frame, each line the text reader found outlined and tappable, what was found in words, and "Read on this phone.
  Nothing is sent anywhere." `plenty_ocr::find_rgba` and `find_grey` say where each line is (`read_grey` uses them).
  A live camera preview is left for Plenty Scan. Each outline is a ring only, and what was found is also a row of
  chips under the picture, each one choosing its line, so every line can be reached without the picture.
- **Forms and people rows:** a value on a form has a round × to remove it, and a ring when it was read from a picture
  (`FormValueRow`, `XButton`). A people row's action is a round filled button (`TrailButton`).
- **Lists (DES-03):** every `CardList` leaves room under its last row (`has-main-action` is now true to start), and
  `ArrangeGrid`'s room under it allows for Android's bottom bar, so the round + never covers a row.
- **The safety page (HEALTH-01; `plenty_ui::safety`, `SafetyCards`):** one shared page in Settings › About for apps
  that give health, child-care or safety information: the app's warnings, where its facts come from with dates, and
  the family statement.
- **The emergency sheet and the admin's letter (K15, K18; `plenty_ui::printed`, `pieces/printed.slint`):** shown as
  they print, and made into A4 PDFs (`plenty_pdf::sheet`) for Print or save as PDF.

### For app makers moving to 0.35.2

- **Open the store, then apply the lock, before reading anything.** An encrypted `store.db` reads nothing
  (`StoreError::Locked`) until `secret::apply_data_lock` (or `Store::set_data_key`) has run; a key it doesn't open
  with is refused (`StoreError::Damaged`). The first start on 0.35.2 with the lock on encrypts the file.
- **`Store::open_kept` gives a `KeptFile`** (it reads like a file); `kept_path` is the file as kept, sealed while the
  lock is on: hand another app or the PDF reader `Store::plain_copy(hash, &files::shared_folder(phone)?)`.
- **`notify::Notice` has `unlock_first`**: a `Notice { … }` written out in full needs it (`..Notice::default()` is
  enough).
- **`alarm::Ring` has `look`**: the same.
- **The app's `docs/STATUS.md` must be 40 lines or fewer** (app-lint), its history in `docs/HISTORY.md`.
- **cargo deny**: copy the template's `deny.toml` exception for `sqlcipher-src` (SQLite's blessing and LibTomCrypt's
  WTFPL).
- **Lists, people rows and grids look different** without a change: `CardList` leaves room under its last row (set
  `has-main-action: false` only where nothing could ever sit over it), a `PeopleRow`'s action is a round button,
  and `ArrangeGrid` leaves more room at the bottom.
- **Two `Found` types:** `plenty_ocr`'s and `plenty_ui::viewfinder`'s; copy the fields across for now.
- **rusqlite 0.43**: an app that names rusqlite itself moves to 0.43 with the same features (one SQLite in the build).
- **Bigger builds**: OpenSSL is built for each phone type; the APK grows and Build takes longer (the numbers are in
  STATUS).

## 0.35.1 (December 2026)

What Talk was waiting on (C-T1 to C-T9), then the pieces the Messages bundle needs.

### For Talk

- **A voice message** (C-T1; `plenty_shell::voice_message`): `Plan::for_limit(carrier_limit, Kind::Amr)` gives the
  format (AMR-WB in a 3GPP file, or AAC in an MP4 file) and the longest message that fits under the carrier's
  picture-message limit, its headers kept back; `VoiceRecorder::start` records into the phone's own encoder, stops
  writing by itself at that length (`full()`), and `finish` says how long it is and its size.
- **The SIM's subscription** (C-T2): `telecom::Sim::sub`, what `texting::Outgoing::sub` sends with; -1 when Android
  doesn't say (before Android 11), the phone's choice.
- **Chat bubbles** (C-T3): `conversation::Message::bubble`, off unless the app sets it, offers the conversation as a
  bubble (Android 11 and later, with its shortcut). The app's activity must be resizeable and allowed embedded.
- **Long batches** (C-T4): `rows::Op::yield_allowed` lets Android pause before an op, and `rows::yield_at_records`
  sets it on each record's first op, so a batch can be longer than Android's 500 ops between pauses.
- **Every batch failure has its reason** (C-T5): `PlentyRows` catches every failure, Errors too, and the new
  `rows::batch_done` gives each op's new address and rows changed. `batch_why` uses it: an update that changed no
  rows is not saved, and says which op it was.
- **A question sideways** (C-T6): held sideways, the question dialog's words show in full with the buttons under
  them, all of it under the title scrolling when it's taller than the room (it showed two and a half lines); a long
  list scrolls between the title and the buttons, as upright. Every dialog's icon and title stay at its top, in view,
  and with the keyboard up the card keeps less of a gap round it.
- **A question from inside an answer** (C-T7): `open_confirm` inside another question's `then` opens the next
  question; it stopped the app ("Callback Handler set while called").
- **Hide from screenshots switched off lasts** (C-T8): it came back on at the next start in every app.
- **Each window's own first frame** (C-T9): `first_frame::new_window` (called by `wire_first_frame`): on a warm
  start, work given to `after_first_frame` waits for the new window's first frame, with its own time limit.
- **A row's value under its title when they don't fit** (C-T10; `Row`, so every Settings row): at large text on a
  small phone, Accessibility's "What moves to Settings" ("Scheduled texts, Name this group") ran past the page's
  margin. The value now goes under the title, as the Answers card's rows do, and neither arrangement can make the
  page wider than the phone.
- **Checking the PIN alone** (C-T11; `lock::check`, `lock::Checked`): Simple mode's lock asks for App lock's PIN or
  pattern before a change without locking the app. Wrong tries count towards the lock screen's waits; a right one
  clears them without counting as opening the app; a fingerprint lock says to use the phone's own unlock.

### The Messages bundle's pieces

Drawn from the Talk design handover 2.1.0, exported from `plenty.slint` (`pieces/messages.slint`), each on the
sample's new page (Settings › Core 0.35.1 pieces) with made-up data.

- **The media grid** (T2; `MediaGrid`, `MediaItem`): a month's photos and videos in a rounded grid, three across on a
  phone, four or five on wider screens; videos show their length; hold to choose several, with tick circles.
- **Link previews** (T3; `PreviewCard`, `LoadPreviewCard`): a loaded preview (the site, the title, one line, a
  picture), and, for one not loaded, "Tap to load preview" with why it's off and the blue ⓘ. Nothing is fetched
  until it's tapped.
- **The swipe row** (T5; `SwipeRow`): right past halfway does its action (Archive), left only reveals its button
  (Delete, red words, never filled); a swipe back or a tap on the row closes it. No swiping (Accessibility) turns it
  off; every swipe is also in the hold bar and ⋮.
- **The voice message** (T11; `VoiceMessage`): play or pause, the waveform to tap or drag (spoken as a slider),
  "0:18 / 0:42", and the words made on this phone under a fainter line, or "Tap to turn into words".
- **Text size by pinch** (T27; `PinchTextSize`, `plenty_ui::pinch`): two fingers resize the words, the pill "Text
  size 115%" shows while pinching, snapping to the app's Text sizes, and letting go keeps it as the app's Text size
  (`pinch::font_size_for`). The first update only sets where the fingers start.
- **Reactions** (T30; `ReactionStrip`, `Reactions`, `ReactionCount`, `EmojiSheet`, `plenty_ui::emoji`): the strip of
  six quick reactions and +, the reactions under a bubble with their counts, and the any-emoji sheet (search, the
  groups as line icons, "Used lately" first, about 440 emoji, each with its spoken name). `emoji::Recent` keeps Used
  lately as one line; `emoji::for_sheet` gives what the sheet shows.
- **Suggestion chips** (X11; `SuggestionChips`, `plenty_ui::suggest`): a day or time gives Add to Calendar, an
  address Open in Maps, a thing to do Add to To Do, a one-time code Copy and Save to Notes, a long message Save to
  Notes. Found on the phone, never sent anywhere; each found piece says where it is in the words. Side by side
  when they fit, one under another when they don't.
- **A look for one person** (N1, off; `plenty_ui::person_look`, `PersonGlow`, `Bubble` and `TimelineList`'s
  `own-look`): their bubbles and yours in chosen colours, words on them dark or light by themselves (4.5:1), a soft
  glow of their colour behind; kept per person as JSON. The top bar and the call buttons keep their own colours.
- **A question from inside an answer** is on the sample's page too (C-T7).

### Also

- **Casting finds TVs on Android** (`plenty_shell::nearby::Multicast`): the Wi-Fi's multicast lock, held while
  `plenty_cast::Caster::find` looks (Android drops mDNS answers otherwise). The app declares
  `CHANGE_WIFI_MULTICAST_STATE`.
- **The find bar at large text** (`FindBar`): the hint is cut short with "…" and what's typed stays inside its box,
  so neither runs over the count and the arrows (seen in Notes).
- **A sync clash side by side** in the sample (`ClashCompare`, Settings › Core 0.35.1 pieces › A sync clash, side
  by side), so Screens pictures it in every look.

### What each app must do

- An app that builds `rows::Op` with every field written out adds `yield_allowed` (or ends with `..Op::default()`).
- Talk: drop its own `crate::frame` for `first_frame` (C-T9), and its own "ask after the answer" for Leave (C-T7).
- Talk: use the pieces above for T2, T3, T5, T11, T27, T30, X11 and N1 instead of drawing its own; give
  `ReactionStrip` the names from `emoji::name`, and keep `emoji::Recent::to_line` in its settings.

## 0.35.0 (December 2026)

The foundations (bundle 3 of the work plan): instant sync, sync settings, the delete brake, sync clashes, change
history and Undo, What's new, Accessibility with Simple mode, Plenty Connect's privacy pages, household defaults and
Use device default, the join's certificate pin, App lock's growing waits, the data on the phone sealed, readable
hints and bar words, emergency numbers never blocked, and casting (not yet proven).

### Sync and Plenty Connect

- **Instant sync** (C1, K1; on by default): `PlentyPush` speaks UnifiedPush's connector side directly (no library,
  no Google). It registers with the phone's push app (ntfy, the Plenty Connect app, any distributor) with the app's
  instance token and the `pi` PendingIntent; its receiver takes `NEW_ENDPOINT`, `MESSAGE`, `UNREGISTERED` and
  `REGISTRATION_FAILED`, and Rust drops anything without the app's own token. `plenty_sync::push` keeps the state
  (`plenty-push.json`) and tells Plenty Connect (`PUT /api/v1/push {endpoint}`, `DELETE` when it stops), only when
  the server's hello lists `push`. A ping starts a round at once as a one-off job (`plenty.sync.push`); the
  15-minute repeat stays as the fallback. `sync_job::ensure` does it all.
- **Sync settings** (C13): Settings › Plenty Connect gains Instant sync (on, with a line saying what it's doing),
  Only on Wi-Fi (off) and Only while charging (off), and "Sync now always works, whatever these say"
  (`plenty_ui::sync_needs`). Core answers the switches through `toggled_shared`. The repeat's constraints follow
  them (`plenty_sync::schedule::SyncNeeds`, `may_run`, `plenty-sync-needs.json`); a ping's round too; any round but
  Sync now and Resync waits for them (`sync_job::run_now` gives `Started::Queued`).
- **The join's certificate pin** (SEC-09, with Plenty Connect 0.36.0): a join link's `t` (the home server's
  certificate SHA-256) is kept and pinned. The pinned address is reached only when its certificate matches exactly;
  the CA chain isn't checked for it (`plenty_sync::pin`). When a hello says `home-cert`, the pin follows the
  server's `addresses.homeCert`. Tested against a real TLS server (`tests/pin_tls.rs`).
- **The delete brake** (ENG-10, with Plenty Connect 0.36.0): the phone brakes mass deletes itself (50 or more, and
  more than half of a kind) and asks first; the server's `held` deletes wait without being counted as failed, and
  `kept` ones come back (`plenty_sync::brake`: `waiting`, `go_ahead`, `keep_them`; `plenty_ui::brake::question`,
  "This phone wants to delete 2,400 of 2,500 contacts. Go ahead?", Go ahead / Keep them). `SyncSource` gains
  `count` and `keep_back`, which plenty-store implements.
- **Sync clashes** (K8): Things are now sent without lastWins. When the server has a newer copy, both versions are
  kept as a clash and this phone's version stays on top (`plenty_sync::clash`: `all`, `settle` with Keep mine,
  Keep theirs or Keep both; `SyncSource::write_back`). The side-by-side piece is `ClashCompare`, its words
  `plenty_ui::clash`. A delete against an edit isn't a clash: the edit wins, as before.
- **Change history and Undo** (C2, T17): plenty-store keeps the version before every change, from this phone or
  from sync (`plenty_store::history`: `history`, `changes_since`, `bring_back`, `begin_batch`/`end_batch`,
  `big_changes`, `undo_batch`, `put_back_to`, `tidy_history`), 7 days by default, 24 hours to 30 days
  (`plenty_model::limits::HISTORY_*`); words in `plenty_ui::history`. Sealed with the records when the data lock is
  on.
- **Plenty Connect's privacy pages** (F1 to F10; `plenty_ui::privacy_pages`, `plenty_sync::privacy`): every syncing
  app's Privacy and security gets a Plenty Connect card (once joined, before Our promise): Your role, Who can see my
  things, Who saw what (admin downloads by day, Ask why, and what the server can't see), Keep for… (Forever by
  default), Emergency access (nobody by default), Sharing asks first (built, dormant until Plenty 1.0, greyed with
  the reason: `CONSENT_ON = false`), Where my data lives ("Anywhere else: Nowhere"), Download everything, and Safety
  reset last ("This doesn't stop an admin. To be safe from an admin, leave this server." with Leave and take my
  things beside it). The admin's role picker (the presets, Adult by default; Guest is hidden until the server lists guests:
  `roles_page_for(person, chosen, guests)`) and a child's limits for the Plenty
  Connect app. `plenty_sync::privacy` matches Plenty Connect 0.36.0's routes (`/api/v1/mine/seen`,
  `/mine/safety-reset`, `/mine/phones`, `/mine/emergency…`, `/emergency/<person>/ask`).
- **Household defaults** (`plenty_ui::household`): the admin's defaults from hello (time and date format, units,
  currency, first day, theme) apply once at joining, to rows still at Use device default.
- **Nothing fetched from a home address** (WALLET-02): `plenty_sync::http::fetch_outside` is the one door for
  passes, feeds, subscribed calendars and link checks; it refuses a home or private address by name, by number,
  through a name that resolves to one, or at a redirect hop (`FetchError::Local`).
- **Connect's pieces:** `SetupSteps` ("Step 1 of 4" with names), `HealthCard` (with the instant-sync light, still),
  `StorageMeter` (a split bar with its legend); words in `plenty_ui::foundations`.

### Look, accessibility and What's new

- **Readable hints and bar words** (DES-05, DES-06): `PlentyTheme.quiet` is `Theme::hint()`, 4.5:1 on every surface
  it sits on: `#9A9C9F` on True black (was `#87898C`, 3.7:1 on the field), `#A0A2A5` on Dark, `#5D687C` on Light,
  7:1 in high contrast, measured for any other look (`theme::softest_readable`). A hint on a tinted warning card
  takes the card's text colour. Words on an app-colour bar are plain white (`Theme::on_bar`); a bar white doesn't
  reach 4.5:1 on is darkened (`theme::bar_for_white`; every family colour already passes and is kept). The top bar's
  subtitle, plain line and find hint lost their see-through tints. Tests over every family colour in every theme.
- **Use device default:** Theme offers it first and new installs start on it (a light phone now starts light; it
  was True black always). Every Format row's default reads "Use device default (…)". Existing installs keep theirs.
- **Large text fits the phone:** an Answers card puts a value under its label when the two don't fit side by side
  (Pay's "Weekly $1,235.00" made the whole page wider than the phone); a sticky note or Planner card puts its pin
  on a line of its own over a title too long to sit beside it (the pin was pushed past the card's edge, over the
  next card or off the screen), and a very long title breaks inside the card; a choice card's preview is cut to
  the card and never widens the screen. A `Stepper`'s label goes over −, the number and + when its longest word
  doesn't fit beside them ("People sharing" widened Pay's page). A `Button` grows to fit its words when they wrap
  ("Read a made-up recipe page" was cut top and bottom in a one-line button). A form's Save and Send feedback's buttons stay pinned above the keyboard
  only while there's room (`PlentyTheme.room-for-pinned`, 360px); sideways with the keyboard up they scroll at the
  end of the page instead, which ends above the keyboard (they had left the fields no height, and the text box
  was drawn over Email it). `PlentyTheme.room-under-action` is the room a page leaves under its last row for the
  main action (the round +), Android's bottom bar included, so nothing stays under it once scrolled to the end.
  An Answers card's row is as tall as its words need, side by side or one under the other, and the card grows with
  its rows (at a large text size Weekly's "$1,235.00" was drawn over Fortnightly's row and "Each person, weekly
  $617.50" ran out past the card). A min-height of a piece's own replaced its words' height, so pieces with one
  now take the larger: Help's questions (a question's second line was drawn over the next), a dialog's choice and
  its tick line, a radio card, a segmented choice, number tiles, a Settings arrange row and a list's link all grow
  to fit their wrapped words. Nothing else for apps to change.
- **A top-bar filter that's on is easy to see:** a `TopAction` with `on` is drawn as a chosen chip is, a circle in
  the bar's words' colour with its icon in the bar's colour (each 4.5:1 on the other in every theme), not a faint
  pill (1.9:1 on a teal bar, too faint to tell the filter was on). Nothing for apps to change.
- **Accessibility and Simple mode** (C3, C9; `plenty_ui::accessibility`): Simple mode, off by default, makes things
  bigger and calmer (text at least Large, touch 56, calm motion), says what moves to Settings (the app names its
  extras) and can be locked behind the PIN. `PlentyTheme.simple` is set by `apply_theme`.
- **What's new** (C11; `plenty_ui::whats_new`, `WhatsNewScreen`): after an update, before the first screen: up to
  four changes on icon tiles, "You skipped 2 updates", Got it; nothing on a new install; the full list from About ›
  What's new.

### App lock and the data on the phone

- **App lock's waits grow** (SEC-04): three wrong tries wait 30 seconds, then each wrong try after a wait waits 5
  minutes, then 30 minutes, then only the phone's own unlock opens the app (`Outcome::PhoneUnlock`), or 30 minutes
  again on a phone without a screen lock. The waits are kept with the lock (`Lock::level`, `password_wait_level`),
  so closing the app doesn't reset them and a clock turned back never lengthens one (`lock::WAITS`, `wait_words`,
  `Lock::needs_phone`).
- **New PINs are six digits** (`lock::NEW_PIN`); a PIN of four or more set before keeps working.
- **The phone's own unlock is preferred** where the phone has a screen lock ("Use your phone's unlock",
  `BIOMETRIC_WEAK | DEVICE_CREDENTIAL`), wired by `Phone::kept`. App lock's ⓘ says it keeps a borrowed phone out and
  isn't encryption.
- **Lock the data on this phone** (C4, SEC-05; this round's part): `plenty_store::Store` seals every record's data
  (AES-256-GCM, `plenty_crypto::atrest`, tied to `<collection>/<id>`) under the app's own data key
  (`open_with_key`, `set_data_key`, `lock_data`, `unlock_data`, `data_locked`). Locking seals 400 records per
  transaction, so a phone that stops part-way loses nothing and carries on next time; the write-ahead log is then
  emptied and the file made again, with `secure_delete` on. The key (`plenty_shell::secret::data_key`) is 32 random
  bytes wrapped by the Keystore key `plenty_data_lock`, never in a backup, export or Send my settings;
  `secret::apply_data_lock` turns it on or off. The switch is `plenty_ui::data_lock` (on by default when joined).
  The key opens at the first unlock after a restart and stays open until the next restart, so reminders and sync
  work while the phone is locked; the switch's own words say so.
  A test reads the raw `store.db` and `store.db-wal` after locking 900 records and finds none of their words. Not
  yet sealed: record names, dates and sync records (the whole database needs an encrypted SQLite), and files and
  caches.
- **Passwords that seal data are at least 8 characters** when chosen (`plenty_ui::protect::long_enough`,
  `open_new_password`, the backup and sync-files passwords, `notelock::MIN_LENGTH`); older ones still open.

### Calls, texts and the shell

- **A permission's row always does something:** tapped once it's allowed, or once Android won't ask any more, it
  opens Android's page for the app: the notification settings for notifications, a special switch's own page, else
  App info (`permission::row_route`, `open_or_ask`, `open_page`; `PlentyPermissionWatch.openPage`). Android shows
  nothing when an allowed permission is asked for again, so the tap did nothing (the sample's Notifications row,
  once allowed). The older `permission::ask` by name does the same (`page_instead`) and now notes each question as
  asked, so a refusal for good is known. Tested over every need, Android 8 to 16 and every state.
- **Texts' raw result codes:** `PlentySmsIn` puts Android's raw `code` on every sending answer and a picture
  message's download, and the carrier's HTTP status (`http`) on MMS sent and downloaded. `ok` stays true only for
  `RESULT_OK`: 0 is never sent (a phone with no SIM gives it for a text that never went). `telecom::Sent` gains
  `http`; `telecom::MmsDownloaded` is new; `why_not_sent(code, http, picture)` and `failure_key` give the plain
  reason (`plenty_core_text_error_*`, `plenty_core_mms_error_*`).
- **Emergency numbers are never blocked** (TALK-08): `PlentyEmergency` counts 000, 112 and 106 always, then
  Android's list for the SIM and country (`getEmergencyNumberList` from Android 10, `isEmergencyNumber` before).
  Call screening lets an emergency number ring, and any call in the 24 hours after a call out to one; a rejected call
  always goes in the call log (`ScreenAnswer::skip_log` is ignored). Rust: `telecom::emergency_numbers`,
  `is_emergency`, `last_emergency_call`, `blocking_paused`, `in_emergency_list`. Android's own block list is applied
  before any app and lifted only for the carrier's callback window (docs/SHELL.md).
- **Comeback hooks after the first frame:** `lock::on_comeback` hooks run about a frame after the app comes back;
  App lock's own hook still runs first and at once.
- **Shortcuts into another app fall back to Android's chooser:** `apps::hand_to(phone, prefer, action, uri, mime,
  title)` (`PlentyHandTo`, `apps::Handed`).
- **plenty-cast** (new crate, not yet proven): casting on the home Wi-Fi without Google on FUTO's MIT
  `fcast-sender-sdk` 0.3.0 (`Caster`, `find`, `connect`, `Remote`). `plenty_cast::PROVEN` is false: no app shows
  casting until it's tried on a real Chromecast and an FCast receiver.
- **Transcripts:** each `Segment` carries `confidence` (thousandths, whisper.cpp's mean token probability) with
  `SHOW_FLOOR` 500, and `Whisper::language()` gives "English only" or "Many languages".
- plenty-backup's old `KEEP = 8` is gone.

### Checks and tools

- **The walk tested offline:** `tools/test_screens_offline.py` (Check) drives `screens.py`'s `explore()` with a
  made-up phone over looks saved from 0.34.9's emulators (`tools/test-screens/`): a page end with rows under a
  sideways header, Your places, App lock up, the contrast check and the five-shard dealing. `screens.py`'s walk is in
  `main()`. pyflakes 3.4.0 (pinned by hash) runs on `tools/*.py`.
- **Contrast in Screens** (DES-05): every pictured page is measured per variant from the screen's own pixels and the
  look's boxes: 4.5:1 for words, 3:1 for a small icon button; unusable controls and boxes with no one background (a
  photo, a map, a blurred panel) aren't measured. A failure names the page, the words and both colours. Every app's
  Screens gets it.
- **The self-test in five shards** (was three), with the same planted problems, judge and 330-minute limit.
- **The sample's speed check:** Screens times the sample's first frame and three tab switches (`timing`).
- **No real towns in public text:** `tools/public_text.py` (Check) fails on a real town that isn't a capital; the
  protocol vectors use Hobart. Check also says when the workspace's `Cargo.lock` is out of date.
- The sample gains Sample checks rows for every piece above (and Settings › Core 0.35.0 pages).
- **The walk's own steadiness** (from the checks' rounds): adb's own failures are tried again after waiting for the
  phone, each said as an ADB line with the phone's uptime, free memory and the app's process; more than five on one
  walk is a problem, and the app gone after a retry still fails its row. Every "the app went away" also says the
  phone's state. A keyboard that comes up after a page opens is closed at the page's end, and a row under the
  page's header says so. The screen's pixels come squeezed (a tenth of the bytes over adb). A scroll that moves nothing is
  tried once more before the walk believes it, Settings' rows end only after two unchanged scrolls, and every new row
  (another shard's too) starts the page's scroll count again. The contrast check reads only the app's own words: not
  Android's windows, the keyboard, pictures, rows under the top bar, a progress bar's value, a tab's pill or an
  avatar's rim, a sliver cut off at the screen's side, words or round buttons mostly under the top bar's lower part (its
  chips, its curve; what shows below it is measured against what's behind it there; the bar found from its first
  piece when its title is a button, Pay's "Pay. Change"), a round button's corners (measured inside its
  circle) or a chosen swatch's fill (its ring is judged against the page, and a faint ring fails), a box cut off at one side of the screen, or the soft edge of words beside a filled shape; small words'
  shades count on a small screen (59 real looks in the offline test, faint words still failing). Words drawn past
  the bottom of their own box, over what's under it, are a problem: Android's boxes sat side by side while Pay's
  Weekly value was drawn over Fortnightly's row at a large text size, so it's read from the pixels (strokes crossing
  the box's edge; a pill's round corners don't count). The rows' minutes,
  the look's, the relock's and the big bin's come from the seven screens' timings, and a shard past its time fails rather than run
  into GitHub's limit. Screens walks in seven shards, ten for the long screens (round 6's ran up to 115 minutes),
  with the longest rows weighed by the long screens. A page that scrolls its own title away (Pick your look at a
  large text size) is still taken for itself.
  The speed check passes the sample's first open again before it looks for the tabs.
- The sample's `Cargo.lock` moves to field-offset 0.3.8 (0.3.6 was yanked).

### What each app must do

`Stepper` is a Rectangle now (it was a HorizontalLayout): an app that set `spacing` or `alignment` on one drops
them. No app in the family does.

A Permissions page that asks with `permission::fix` from its rows uses `permission::open_or_ask` instead (the same
answer, and Android's page once it's allowed); rows that ask with `permission::ask` need nothing.

A page with the main action (`MainAction`, the round +) leaves `PlentyTheme.room-under-action` under its last row
in place of its own fixed room.

1. **Talk:** read `telecom::Sent::code` (and `http` for MMS) and `MmsDownloaded`; show `why_not_sent`'s words;
   keep 0 as not sent. Stop setting `ScreenAnswer::skip_log`. Replace `sim_emergency()` with
   `telecom::emergency_numbers` and `is_emergency`, and the app's own last-emergency-call time with
   `telecom::last_emergency_call`; rules refuse an emergency number with `telecom::in_emergency_list`.
2. **Every syncing app:** instant sync and the sync settings need no calls (`sync_job::ensure`); hand switch rows to
   `toggled_shared` before the app's own. An app on its own `SyncSource` (not plenty-store) implements `count`,
   `keep_back` and `write_back`.
3. **Every syncing app:** show `brake::waiting(client)` and `Report.held` under Waiting for you and ask with
   `plenty_ui::brake::question` and `open_confirm(danger = true)` (Go ahead: `brake::go_ahead`; Keep them:
   `brake::keep_them`). Show `clash::all(client)` under Waiting for you (`clash::waiting_line`), open `ClashCompare`
   with `clash::sides` and the app's field labels, then `clash::settle`.
4. **Undo and history:** wrap bulk changes in `store.begin_batch(what, now)`/`end_batch()` and offer Undo with
   `undo_batch`; add Change history (`history`, `bring_back`), Restore (`big_changes`, `put_back_to`) and Keep
   changes for (`plenty_ui::history::keep_choices`); call `tidy_history` where the bin is emptied.
5. **Privacy pages:** answer `privacy_pages::ids::*` in Settings' `own` pages from `plenty_sync::privacy` calls on
   a background thread, and the actions in `privacy_pages::actions`. After the first hello following Join, call
   `plenty_ui::household::at_join(&mut shared, &hello)` and save what it returns. Tests counting Privacy and
   security's sections see one more card once joined.
6. **Accessibility:** call `accessibility::set_simple_moves(&[…])` once with the app's less-used extras, hide them
   while `PlentyTheme.simple` is on, and ask App lock's PIN when `accessibility::needs_pin` says so.
7. **What's new:** carry a What's new JSON (`[{version,date,items:[{icon,title,line}]}]`), call
   `whats_new::show(&notes, seen, current)` at start: `After` shows `WhatsNewScreen` before the first screen; save
   `save` under `whats_new::SEEN_KEY` either way. About's What's new opens the full list.
8. **App lock:** a `match` on `lock::Outcome` gains `Outcome::PhoneUnlock(words)`; words of the app's own saying
   "4 digits" go.
9. **Lock the data on this phone:** after opening the store and before reading, call
   `plenty_shell::secret::apply_data_lock(phone, &store, data_lock::is_on(kept, joined))` off the screen's thread;
   add `data_lock::row(…)` to Privacy and security with `data_lock::add_to_privacy`; ask
   `data_lock::turn_off_question` before turning it off; keep the choice under `data_lock::KEY` (this phone's own).
10. **Colours:** use `PlentyTheme.on-bar` (always white) at full strength for words on the bar and `Theme::hint()`
    for an app's own hints; the contrast rule now fails words under 4.5:1 in every app's Screens. Tests that assume
    True black on a fresh light phone change (Use device default).
11. **Passwords and fetches:** `open_new_password` for any new password that seals data; any outside fetch the
    person didn't type as a home address goes through `fetch_outside`. `Segment { .. }` literals gain `confidence`.
12. **Shortcuts:** `apps::hand_to` with the Plenty package in `prefer`; hide a feature that needs one Plenty app
    when it isn't there.
13. **Plenty Connect app:** `SetupSteps` in set-up, `HealthCard` on Home, `StorageMeter` in Storage, the role picker
    (`roles_page`, or `roles_page_for(…, guests)` with the server's `guests` feature) and a child's limits (`child_page`); it may act as the UnifiedPush distributor for every Plenty
    app on the phone.
14. Joining pins the certificate by itself, and comeback hooks move after the first frame: nothing to do.

## 0.34.9 (December 2026)

App lock covers everything, locks on Android's Start, and is checked from a notification; one sync with deletes
everywhere; and a server's home and away addresses, either one enough.

- **Nothing under App lock is read** (Talk's Pixel 3a check, 26 Dec 2026: contact names and call rows were in
  Android's accessibility tree behind the PIN pad): `PlentyWindow` now draws App lock itself, over everything (the
  `PlentyLockHost` global), and hides the app's screens and every menu, dialog, Choose, Join and QR page while it's
  up, so nothing under it is drawn, tapped or read by a screen reader. `lock_glue!` fills the global; the app's own
  `LockScreen` and its `lock-*` window properties and callbacks go. `lock_showing(&w)` says whether it's up. Back on
  it cancels when it can be cancelled (turning App lock on or off) and otherwise leaves the app, never past the lock.
- **Lock again after locks on Android's Start** (was a 400 ms look): the shell's `PlentyAway` tells Rust as the app
  comes back (`lock::came_back_now`, through `lock::on_return`, which `wire_lock` sets), before the screen is drawn
  again. The rule is `lock::locks_on_return` (on, not up already, away longer than the choice), which `came_back`
  uses too. `lock::hold(true)` holds App lock off while a screen that must never be covered is up (Talk's call screen
  over the phone's lock screen), `hold(false)` lets it go. `PlentyRust.load` falls back to the activity's
  `android.app.lib_name` for an app without the `org.plentysoftware.rust_lib` meta-data.
- **The sample uses Core's own App lock** (`lock_glue!`, a made-up PIN 2580 kept only while it runs): Settings ›
  Sample checks › Core 0.34.8 pieces › The app lock, Lock again after 2 seconds, and a new A reminder while locked,
  which posts a reminder-style notification carrying data (a place to open) with Lock again after armed. The lock is
  kept for the whole process and opens at the start while it's on, as every app's does: Back on App lock leaves the
  app, and Android's screen made again came back unlocked when the sample kept it per thread.
- **Screens checks** that none of the words of the page under App lock are in Android's tree while it's up (the app
  lock, Lock again after, and opened from a notification); that a notification tapped after Lock again after opens on
  App lock, and Back on it never shows the app unlocked; and unlocks each with 2580 (Core's title, "Enter PIN", is
  accepted with the old "Enter your PIN"). Only what the app draws is looked at (Android's own title bar, hidden
  behind the app with its name, isn't the page under the lock), and the walk opens App lock with 2580 where it would
  press Back, since Back never passes it.
- **Tools: the walk tells App lock's set-up from the lock** (Talk 0.25.0's Screens, 27 Dec 2026): the set-up page
  (turning App lock on or off) has the lock's title and keys, so the walk took it for the lock over the app, typed
  2580 and left the app, and the rows after App lock were "seen, never walked". `app_lock_up` now passes any page
  with Cancel or the Pattern or Fingerprint chips, and Back cancels it as on any page. Tools only; no app changes.
- **Screens' shards stay short:** the sample's own checks (the look and App lock, the bulk delete, Lock again after
  with the reminder, the big bin) each run in a shard of their own from the last back, counted in the dealing (all in
  the last shard ran it 110 to 119 minutes of 120). A shard past `PLENTY_SCREENS_BUDGET_MIN` (set by
  `app-screens.yml` 20 minutes inside the job's `walk-timeout`, so 100 for 120 and 310 for the self-test's 330; 100
  if unset) stops before its next top-level row and names it, so the report and pictures are kept instead of GitHub
  ending the job. An app whose Screens shard runs within 20 minutes of its limit now fails there, by name.
- **`ModePicker`'s Recent chips scroll sideways in a strip of their own** and never widen the page: a Recent row
  wider than the screen stretched every heading past the right edge and pushed the tiles off it, so they couldn't be
  tapped (the sample's Switch to after a walk filled Recent). Chips scrolled out of sight aren't read
  (`plenty-clip`). Nothing for apps to change.
- **The big bin check scrolls to Empty bin:** sideways, it sits below the screen under the bin's card.
- **The sample's Switch to goes back where it was opened** (Pay's switcher, or Settings), by Back and by a pick: from
  Pay, Back went to Settings, so the walk couldn't carry on Switch to's rows. The reminder-while-locked check waits up
  to 12 seconds for App lock after the app's screen is made again (a slow emulator drew it after 2.5); every look
  before the PIN pad must show nothing the app draws, so a lock that lets the app show first fails by name.
- **The walk's coverage matches its own dedupe:** a row of a page already walked by another way (the same page
  opened from elsewhere in the same shard: Switch to from Mode picker, then from Pay's switcher) is left with that
  reason, never "seen, never walked". At a page's end, rows seen and not walked get up to 12 slow pulls from inside
  the list's lower part before the page is given up (sideways Weather's header reaches 61% down the screen, so the
  sweep from the top left Open Alerts and three rows out of sight). The slow pull is made in the page's side margin,
  never on a control that takes the drag for itself (from the middle, sideways Weather's pull landed on the radar's
  timeline, which took it as a seek).
- **One sync, deletes everywhere** (Declan, 26 Dec 2026; the Standard 5.0.0 §6.7 and §6.7b; the Carry list's row
  91): a delete always reaches the household, through the store (`delete`, to the bin, sent with the next round).
  The "Deletes reach Plenty Connect" switch is gone, and with it `removed_here::remove_here`: an app can no longer
  remove something on one phone only. Ids an older version kept off this phone stay off (the person chose that then),
  `removed_here::bring_back` still brings them back, and a delete from Plenty Connect only (`kept_here`) is unchanged.
  An app that isn't joined keeps its data on the device as before. A sync test: a delete on one device is gone on the
  other.
- **Home and away addresses** (Declan; the Standard §7 and §9.6; the Carry list's row 90): `plenty_sync::addresses`.
  Two addresses, either one enough. On Wi-Fi (or Ethernet) the home address is tried first and the away one within
  2 s if home doesn't answer (`HOME_TIMEOUT`); on mobile data only the away one. The choice is made again on every
  call, so a network change or a failed call is followed at once (`addresses::Choice` keeps a choice for something
  that checks less often: on a network change, a failed call, or every 15 minutes). The shell reads the connection
  (`PlentyNetwork`, needs `ACCESS_NETWORK_STATE`, which the shell's WorkManager already brings) and `Phone::kept`
  registers it (`addresses::set_network_source`); off the phone the old order stays (home, away, the last that
  worked first). Join keeps both addresses from the link, as before. Settings › Plenty Connect's address rows say
  "Server address (at home, optional)" and "Server address (away from home)", with a quiet line under them: "Using
  the home address now" or "Using the away-from-home address now" (`settings::Connect`'s new `in_use`). Unit tests:
  home only, away only, both, home failing, Wi-Fi to mobile data.
- **A big recycle bin no longer freezes, and can be selected and emptied** (Declan's phone through Talk, 26 Dec
  2026): `RecycleBin` draws its things in a `ListView`, so only the rows on screen are made. Selecting: a hold on a
  row or ⋮ › Select (`select-start(i)`, -1 from the menu), the app sets `selecting` and `picked` (one per item) and
  `count-label`, and the bar's Select all, Select none, Bring back and Delete for good come back as `select-all`,
  `select-none`, `restore-chosen`, `delete-chosen`; Back while selecting is `select-close`. Empty bin sits at the top
  (red, under Export the bin) while the bin has anything. `bin::empty_sure(n)` gives the family confirm with its count
  ("Delete 3,000 items for good? You can't bring them back."), `bin::restoring` and `bin::restored` the progress
  words. The sample's Settings › Sample checks › Core 0.34.8 pieces › Empty a big recycle bin fills it with 3,000;
  Screens selects all, deletes them (asked with the count, off the screen's thread through `run_bulk`, "Deleting 400
  of 3,000…"), fills it again and empties it, with the app answering throughout.
- **A failed write says why** (Talk's contact writes blamed the permission): `PlentyRows.batch`, `insert`, `update`
  and `delete` keep the failure's kind and Android's words (digits hidden), as `query` does, and
  `plenty_shell::rows::batch_why` gives them (`Result<Vec<String>, String>`).
- **What's waiting is checked again, not remembered** (Declan's Pixel 9a: Talk's Plenty Connect page asked to allow
  contacts that were allowed): `sync_status::fill_connect_live(&mut c, &state, now, &app)` asks the app's
  `SyncApp::waiting` now and keeps it without telling the watchers (`round::keep_waiting`), so drawing the page
  never makes it draw again (Talk's page redrew without end when it did). `round::refresh_waiting` tells the watchers
  only when the words changed, and `state::changed` never tells them from inside a watcher. `lock::on_comeback(hook)`
  runs each time the app comes back from the background, so the page is built again after the person changed a
  permission in Android's settings.
- **New contacts go where Android 16 wants them** (Talk): `contacts::default_account` reads Android 16's public
  `RawContacts.DefaultAccount.getDefaultAccountForNewContacts` (the hidden `Settings.getDefaultAccount`, still used
  on Android 14 and 15, is blocked there, so the default came back empty and Talk's writes into the phone itself
  were refused), and logs why when it can't.
- **The Plenty account** (Talk): the shell declares an account authenticator (`PlentyAuthService`,
  `PlentyAuthenticator`, type `org.plentysoftware.account`), and `plenty_shell::accounts::ensure_plenty_account`
  makes the one local "Plenty" account (or gives Android's reason). An app may keep its copy of contacts under it:
  the cloud rule doesn't touch it, and the person removes it, with everything under it, in Settings › Accounts.
  `accounts::plenty()` gives it as a `contacts::Account`.
- Not in this round: Screens' Household check stays one job (`app-household.yml` runs one app script on one
  emulator; splitting it needs each app's script split first).

### What each app must do

1. **App lock:** export `PlentyLockHost` from the app's main `.slint` (beside `PlentyAskHost`), delete the app's own
   `LockScreen` and its `lock-*` window properties and callbacks, and replace `get_lock_shown()` with
   `lock_showing(&w)`. Keep calling `open_lock` at start when `Lock::locks`; drop any timer or lifecycle code of the
   app's own for Lock again after.
2. **A screen that must never be covered** (Talk's call screen): `plenty_ui::lock::hold(true)` as it opens and
   `hold(false)` as it closes, in place of the app's own check.
3. **Deletes:** delete through the store (`delete`); remove any call to `removed_here::remove_here` and the app's
   "Deletes reach Plenty Connect" switch, its setting and its words. Nothing to move: what an older version kept off
   the phone stays off.
4. **Addresses:** set `settings::Connect`'s new `in_use` from `client.last_worked()` (or `None`). An app that built
   its own address labels takes Core's (`plenty_core_server_home`, `plenty_core_server_away`).
5. **Recycle bin:** wire the new callbacks (`select-start`, `toggled`, `select-all`, `select-none`, `select-close`,
   `restore-chosen`, `delete-chosen`), set `selecting`, `picked` and `count-label` (`select::Selection::words`), count
   selecting in the app's Back depth, ask Empty bin and Delete for good with `bin::empty_sure(n)` through
   `open_confirm`, and run anything over a few hundred through `run_bulk` in chunks of 400. The app's own Empty bin
   at the foot goes (Core's is at the top).
6. **Contact and other row writes:** use `rows::batch_why` and show or log its words, never a permission guess; name
   the permission only when it's really missing.
7. **What's waiting:** `SyncApp::waiting` checks the permission or role it names as it's asked; build Settings ›
   Plenty Connect with `fill_connect_live`, and build it again from `lock::on_comeback` while it's open. It tells no
   watcher, so a watcher that draws the page may call it; drop any guard of the app's own against the loop.
8. **Contacts (Talk, Contacts):** take `contacts::default_account` as before (it now works on Android 16); an app
   that keeps its own copy of contacts calls `accounts::ensure_plenty_account` and writes them under that account.
   An app that never touches contacts can leave the authenticator out (`tools:node="remove"` on
   `org.plentysoftware.shell.PlentyAuthService`).
9. An app whose manifest removes `ACCESS_NETWORK_STATE` (an app that never syncs) needs nothing: it has no server.

## 0.34.8 (December 2026)

The new look (the approved redesign, the Standard 5.0.0 §0b and §0c; Declan's feedback 1 to 23): Edition 5's
surfaces and corners, one width for every dialog and menu, the roomier share menu, Allow screenshot once, the QR
code's logo, icons in soft tiles, fainter row lines, no word alone on a line, and the redesign's new pieces. Nothing in
an app's sync, data or words changes.

- **Edition 5's tokens** (§0c A3 to A5): `PlentyTheme` gains `raised` (dialogs, menus, sheets: `#26272A` True black,
  `#232E40` Dark, white Light), `field` (text boxes, second buttons, dial keys: `#303135`, `#2D394D`, `#E9EDF2`),
  `field-accent` (the accent's words readable on `field`), `line` (white or navy at 5%), `accent-tint`, and the
  corners `card-corner` 24, `bar-corner` 28, `popup-corner` 28, `sheet-corner` 32, `bubble-corner` 22,
  `field-corner` 16, `message-corner` 20; `search-height` 52, `tab-pill-width` 64 by `tab-pill-height` 32,
  `popup-most` 400, `popup-sides` 24. The glue sets them all (`theme::raised_on`, `field_on`, `line_on`). The switch
  is 52 by 32.
- **One width for every dialog and menu** (feedback 1 and 15, §0c B8): the screen less 24 each side, at most 400
  (312 on a 360 phone), centred, on the raised colour with a 28 corner over a 10 px blur; Cancel bottom right. A menu
  is no longer only as wide as its longest choice (look-book answer 12, reversed): `menu::width_for` now gives
  `menu::width`, and `MOST_WIDE` is 400.
- **The share menu is roomier** (feedback 3, §0c B9): 72 px rows, each with its icon and a line saying what it does,
  a faint line between them (`PlentyMenuHost.roomy`, `MenuRow.roomy`; `share_menu::Way::line`, `Way::icon`).
- **Allow screenshot once** (feedback 2, §0c C14): the screenshot notice has three stacked choices, Keep screenshots
  blocked, Allow screenshot once, Turn screenshots on, with the screenshot icon above its title.
  `screenshots::Answer` has `once` (`Answer::once()`): the notice closes, `plenty_shell::files::screenshot_once`
  takes the one screenshot by itself and saves it with the phone's screenshots (`screenshot_once_saved` says how it
  went), nothing else changes, the tick is ignored, and the notice shows again next time. Dialogs take a third choice
  (`PlentyAskHost.middle-label`, `chose-middle`, `close-middle()`) and an icon (`icon`, `has-icon`).
- **The QR code carries the sharing app's logo** (feedback 4, §0c C15): `share_menu_glue!`'s `set_qr_logo(&w, svg,
  app)`; `QrCode` takes `logo`, `has-logo`, `logo-label` ("Contacts logo" for screen readers). The code mends a quarter
  of itself where the text allows (error correction Q), so the logo never stops a phone reading it.
- **Icons in soft tiles** (§0c B10): `IconTile` (40 px, or 48 with `big`, the accent's soft tint), and `Row { tile:
  true }` puts a row's icon in one. The old pill icons go.
- **Fainter row lines** (feedback 20, §0c B11): `RowLine`, `AnswersCard` and `TickList` draw `PlentyTheme.line`.
- **No word alone on a line** (feedback 23, §0c B12): `words::no_lone_word` keeps the last two words together with a
  no-break space; Core's dialogs, menus and share menu use it. `Button`, a dialog's and a menu's title, `Message` and
  `EmptyScreen`'s line give `plenty-wrap:<needed>:<given>` as their accessible id, the vendored AccessKit passes it
  on, and `tools/layout_rules.py` flags a lone last word on every look the screens walk pictures.
- **Notices line up** (feedback 21, §0c point 13): the shell has a one-colour 24dp `plenty_notification` drawable on
  Android's grid, used when an app has none of its own (it was the launcher picture, which sat off the grid).
- **A dialog replaced by another takes its safe choice** (the Standard 5.0.0 §8.12; found in the Plenty Connect
  app's round): `ask_glue!` answered the open one as Cancel, which on the screenshot notice is Turn screenshots on, so
  a second screenshot while the notice was open turned screenshots on. Now `ask::replaced_answer`: Cancel for a
  question, Keep screenshots blocked for the notice. Screens checks it (Settings › Sample checks › The screenshot
  notice, twice).
- **The app lock's PIN pad works sideways and speaks** (found in Plenty Connect's sideways Screens): the typed
  digits are read as how many ("2 digits entered", live; from the words files through `PlentyTheme`, which the
  glue sets, so apps need no new window properties), so TalkBack and the walk hear each key; the keys shrink to
  the room there is (76px at most, 44px at least) and sideways the pad sits beside the title, so 7 8 9 and C 0 ✓ are
  always reachable. The title and the digit line keep the page's 16px side margins and wrap or elide at large text
  (Connect's large-text Screens found them touching the right edge). Screens enters a PIN sideways in the sample (Core 0.34.8 pieces › The app lock) and checks it
  unlocks.
- **QR codes with the logo read back** (a unit test): `plenty_ui::qr` codes (error correction Q, else M) drawn as
  the QrCode piece draws them, logo over the middle, at 120, 160, 260 and 440 px, for a join link, a vCard and a long
  link, are read back with Core's own reader (plenty-codes, rxing; a dev-dependency only) and must match.
- **Lock again after works in every app** (found on Connect's phone check): Core's shell counts the app going to the
  background and back (`PlentyAway`, every screen of the app whatever activity the manifest names;
  `plenty_shell::screen::away`, set up by `Phone::kept`) and `lock_glue!` locks the app when it
  comes back after longer than Lock again after (`lock::came_back`). The sample's Lock again after 2 seconds row and a
  Screens step check it.
- **Lock again after shows what's kept:** a new "After 30 seconds" choice (App lock's default, which showed as
  Straight away through a nearest match); the page shows the stored value exactly (`settings::lock_after_choices`),
  and a test checks every default is one of its page's choices.
- **App lock's words are plain:** "App lock is on. You'll need your PIN or pattern to open the app.", "Draw your
  pattern", "Touch the fingerprint sensor", "Too many wrong tries" and the rest.
- **Going online says where a synced app goes:** `settings::Reach` (`privacy_reaching`): "Goes online only to your
  household's Plenty Connect server." when it syncs and is joined, "Doesn't go online until you join Plenty Connect."
  when it isn't, "This app doesn't go online." only when it never syncs. **`shared::Ctx` has a new `joined` field:**
  every app building it sets it (Plenty Connect: true).
- **No lone word, wider:** `words::MOST_KEPT` is 20 (was 16), so "Keep screenshots blocked" keeps its last two words
  together; Join Plenty Connect's title and buttons, its camera question and Send once's title go through
  `no_lone_word` too (Screens found "Scan the QR / code", "Use the / camera?" and "Send Pumpkin / soup" at large
  text).
- **Every ⓘ is blue** (Declan, 26 Dec): `PlentyTheme.info` (`theme::info_on`: `#4DA3FF` dark, `#1F6FD1` Light,
  4.5:1 on every page, card and pop-up), used for Settings rows' ⓘ and the share sheet's information card, which is
  now the plain card colour (the accent's tint took the blue under 4.5:1 with some accents); an app's own ⓘ and
  information cards do the same, never the accent.
- **Buttons** (§0c A6): a second button is filled with `field` and the accent's words, never outlined; danger is red
  words.
- **New pieces** (`ui/pieces/look.slint`, `people.slint`): `HistoryList`, `HistoryRow` (`HistoryDay`, `HistoryItem`:
  in, out, missed, blocked), `TimelineList`, `Bubble`, `DayPill` (`TimelineItem`), `Sheet` (from the bottom, as tall
  as its rows up to two thirds, swipe down or ✕ to close), `ProgressCard`, `DialPad` (`DialMatch`: the T9 matches,
  the number field, the compact keys, Call at the foot). `DialKeys` and `DialKey` take `key-size`: 72 on the pad, 26
  apart (268 wide), 64 on a call; on `field` with no edge. `HeaderCard` takes up to four shortcuts and a
  `danger-line`. `EmptyScreen` takes a `second-button` (`second()`) and an icon. `WarningCard` is the soft tone with
  no edge. `TopBar` takes `large` and `scrolled` (the 32 px title on a main screen). `SearchBar` is 52 high.
- **`plenty_ui::format`**: `duration` ("2 h 18 min", "4 min 5 s"), `duration_spoken`, `day_month` ("29 August"),
  `date` (with or without the year), `time` (12 or 24 hours), `count` ("2,500"), `plural` ("1 person"), and
  `looks_raw`, the check an app's tests run on what it shows.
- **36 icons** (the redesign's 31 and 8 more; `ui/icons/README.md`), among them `incoming-call`, `outgoing-call`,
  `missed-call`, `screenshot`, `qr-code`, `eye`, `eye-off`, `warning`, `family`, `sparkle`.
- **The screens walk** checks in the sample (Settings › Sample checks): the share menu's rows 72 high and one width,
  the QR code's logo, the screenshot notice's three choices one width wide, and Allow screenshot once closing it and
  saving the screenshot; Settings › Sample checks › Core 0.34.8 pieces shows the new pieces for every mode's walk.
  Screens walks in six shards, eight for the long variants (0.34.7's longest ran 93 to 98 of their 120 minutes).

### What each app must do

1. Anywhere the app builds a `screenshots::Answer` itself, add `once: false` (or use `Answer::chosen`). Where it
   answers the screenshot notice, handle `a.once` first: call `plenty_shell::files::screenshot_once(phone,
   "<the app's name>")` and change nothing else.
2. Call `set_qr_logo(&w, <the app's launcher picture as SVG>, "<the app's name>")` once at start (an app with several
   faces sets the one showing before each QR code).
3. Lines the app draws itself between rows (`PlentyTheme.quiet.with-alpha(…)`) become `PlentyTheme.line`; cards it
   draws itself take `PlentyTheme.card-corner`, and its own pop-ups `PlentyTheme.raised` and `popup-corner`.
4. An app using `DialKeys` on a call passes `key-size: 64px` (Core's `CallScreen` does); a dial pad page moves to
   `DialPad`.
5. Titles, buttons and short lines set from Rust go through `words::no_lone_word`; Screens' lone-word problems on the
   app's own `Button` words are fixed by rewording or the same function.
6. Its own icons with the names Core now has (`incoming-call.svg` and the rest) go, using Core's.
7. Give the app its own `plenty_notification` drawable (one colour, 24dp) if the shared bell isn't right for it.
8. Set `shared::Ctx`'s new `joined` field (whether the app is joined to Plenty Connect; the Connect app: true), and
   drop any lifecycle code of the app's own for App lock: `Phone::kept` and `lock_glue!` now do Lock again after.
9. Its own ⓘ icons and information cards use `PlentyTheme.info` (blue), never the accent; its own App lock words
   go (Core's plain ones come with the glue).
10. Nothing else: the new tokens, widths, share menu, pieces, "After 30 seconds" and Lock again after come with the
    glue.

## 0.34.7 (December 2026)

Checks and shared pieces from Talk and Plenty Connect's round: the layout dump, the date and time pickers walked to OK,
pages under a menu or dialog out of the accessibility tree, "N of M" and deletes from Plenty Connect only, a "remind me
every N" piece, the shared Restore and Household checks, the release note's check, and one exact Rust. One change in
each app's `.slint` (below).

- **The layout dump** (plan D.8; the Carry list's row 19): Android's bounds are a piece's box, not what's drawn (Talk's
  Select all was given 48 px and its words ran over the next icon; the box looked right). `BarAction` now gives its
  drawn size as its accessible id, `plenty-text:<needed>:<given>:<align>` in the screen's pixels, and Plenty Core's
  AccessKit for Android passes it on as the view id (`resource-id`). `tools/layout_rules.py` (unit tests:
  `tools/test_layout_rules.py`, in Check) reads it, and the screens walk applies it to every look it pictures: words
  cut short (they need more than they're given), and words running over another piece (the next icon, the count), each
  a problem. Each pictured look's drawn sizes go in `layout.txt` beside `report.md`.
- **Android's date and time pickers walked to OK** (the Carry list's row 28): where a row opens Android's own picker,
  the walk presses OK on it and on the one after it (a date, then its time), as a person would. The app must still be
  running, the log must have no `UnsatisfiedLinkError` (a shell class with a native answer that didn't load the Rust
  library first: Talk's Pick a date and time did nothing on the Pixel 3a), and no picker may be left open. In the
  sample the answer must also show ("Picked 2026-12-25 at 09:30", Settings › Sample checks › Pick a date). It closed
  the picker without choosing before.
- **The page under the menu or Rust's dialog is out of the accessibility tree** (the Standard §6.7b point 12; the
  Carry list's row 21): the page stays drawn, dimmed, on purpose, so it can't be hidden; `PlentyWindow` gives the
  app's screens, the choose page, the join page and the menu an accessible id, `plenty-covered` while something is
  over them, and Plenty Core's AccessKit for Android leaves a covered part out with everything inside it
  (`vendor/accesskit_android-0.9.1/src/filters.rs`; `plenty-screens`, the id when nothing is over them, is left out
  itself with its insides kept, so the tree is as before). TalkBack and the screens walk read only what's on top. The
  walk takes a look that holds only a panel with a dialog's words for a panel over the same page, as before.
- **Join Plenty Connect is drawn by `PlentyWindow`**, over everything while it's open, with the app's screens hidden
  under it (as the choose page is): before, each app drew `if PlentyJoin.open: JoinStart {}` over its own screens,
  which stayed in the accessibility tree. An app's own copy is hidden with its screens, so it does no harm, but it
  goes (below).
- **"N of M" and deletes from Plenty Connect only** (Plenty Connect 0.35.5's `sync-totals` and `delete-kept`; the
  Carry list's rows 4 and 4a): every pull, and the restore's fetch, asks with `totals=1` and `kept=1`; an older server
  ignores both.
  - The server's `total` gives the whole pull's size (M = what came so far + `total`; `engine::page_path`,
    `engine::page_total`, `engine::whole`, `Engine::so_far`). The round tells the app through
    `SyncApp::progress_of(n, of)` (default: `progress(n)`), and `join_start::getting_of(house, n, of)` says "Getting
    your things from Home… 1,240 of 5,120 brought in", or "1,240 brought in so far" from an older server.
  - A delete made on the web page "From Plenty Connect only" comes down as `gone: "kept"`: the phone keeps its copy as
    it is, never takes the delete's rev, and never sends it again (`plenty_sync::kept_here`: `ids`, `has`,
    `is_kept_delete`). A send the server answers with `dropped: true` goes on the same list. A thing put back on the
    server comes down as an ordinary change, goes off the list, and syncs as before.
  - `Engine` keeps its counts in `Cell`s, so it can be sent to another thread but not shared between threads (no
    Core use shares one; build one per round, as the round does).
- **"Remind me every N, restarting on activity"** (`plenty_shell::nudge`, from Talk 0.24.7's "It's been a while"; the
  Carry list's row 24): `Every` (every so many days or months, by an id that travels: `d7`, `d14`, `m1`, `m3`, or a
  custom `d10`; `name()` for the usual four, `count()`) and `Nudge` (`due(last_touch, hour, offset)`: one period after
  the newest of when it was set, the last activity and the last reminder, at the app's hour on that day, or when a Later's
  wait is over; `is_due` is checked again as the reminder shows; `reminded` restarts the clock; `later`), with
  `last_touches`, `moment` and `parts`. For Contacts, To Do, Plants (watering) and Health.
  - **Later moves it by the wait alone** (the Talk helper on the Pixel 3a: a weekly nudge reminded on 8 Jan and put
    off a day came on 15 Jan, a period after the reminder, not on 9 Jan): `Nudge` keeps when Later was pressed
    (`later_at`), and while there's been no activity since then it's due when the wait is over (`snooze`); activity
    after Later restarts the clock from it as ever. Tested for Later, activity after Later, and daily and weekly
    periods.
- **Each reminder is delivered once for each time it's due** (the Pixel 3a: after a clock change Talk heard "late" and
  then the same reminder again about 150 ms later): when the phone's clock or zone changes, `PlentyReminder` now
  takes away the alarms of the reminders it shows late or hands over as missed (their time had passed, so Android
  fired them at once), and it keeps the last 200 (id, due time) it has shown (`PlentyOnce`,
  `plenty_reminders_shown.txt` in the app's files): a second delivery of the same one is dropped, and an alarm going
  off for one already shown is too, never handed to Rust as an older app's. A reminder planned again for a new time
  comes as before. `tools/PlentyOnceTest.java` tests it in Check's shell-java job. An app's own guard against the
  double (Talk's "reminded less than a minute ago") can go.
- **One kind of reminder no longer wipes another** (the Carry list's row 23): `remind::Plan::with_kind(prefix,
  reminders)` and, on Android, `remind::plan_kind(phone, prefix, reminders)` replace only the reminders whose id
  starts with `prefix` (Talk's `checkin:` beside its scheduled texts) and keep every other kind's. `remind::plan` still
  replaces the whole plan.
- **The fresh-install restore check for every synced app** (`.github/workflows/app-restore.yml`,
  `tools/restore_check.py`, from Plenty Talk 0.24.6; the Carry list's rows 27 and 30):
  - the app's seed script (`tools/restore-seed.mjs`) puts another phone's made-up records on a test household on
    plenty-connect's Node server;
  - the app, installed fresh with no roles or permissions, joins with the link, says what's waiting on the joined
    screen and on Settings › Plenty Connect, and writes nothing;
  - once given its roles and permissions, it has everything in Android's stores once within one round, with its pins
    and stars, and still once after another round;
  - first open asks for each role in turn;
  - the app's `tools/restore.json` says what to look for: roles, permissions, the waiting words, each store's
    `content` URI, how a record is matched, its flags, and first open. The template's is Talk's, and
    `tools/test_restore_check.py` tests the matching in Check;
  - the report goes to ci-results as `restore` (`ci-result.sh --tidy` now keeps those folders), the pictures to the
    run's downloads.
- **The shared Household check** (`.github/workflows/app-household.yml`, plan D.11's first part): the template's
  Household (the app joined to a test household and walked, then uninstalled, installed again, joined again with a
  new code for the same person, `tools/household-code-again.mjs`, and walked again), as one shared workflow with the
  Rust cache and sccache, the report through `ci-result.sh`, the pictures in the run's downloads. The template's
  `household.yml` calls it, with `tools/screens-household.mjs`. **Held for a later Core:** the Rust Plenty Connect app
  installed and joined first (the app joining through "Use Plenty Connect?"), and the stale-app leg (a removed app
  that still thinks it's joined hears "removed" and asks to join again), which needs plenty-connect's Rust test
  server (`rejoin-signed`; the Node server answers before the signature). Neither can run in Core's own CI (the
  sample isn't in the family list), so they're made with the first family app that runs them.
- **A release stops if its note names another version** (the Carry list's row 31): `app-release.yml`'s build starts
  with "The release note names this version". It fails before anything is built when `.github/release-note.md` is
  there and doesn't name the version being published (Talk 0.24.5 went out with 0.24.2's note).
  `tools/release_check.py` keeps the step in place.
- **One exact Rust** (`rust-toolchain.toml`: 1.101.0, the version 0.34.6's green round used): a new stable's lints can
  no longer fail clippy in the middle of a round (they did on 0f6b647). Core's own workflows install the version it
  names (`rustup toolchain install` with no name), and the shared ones do too when the app has a `rust-toolchain.toml`
  (the newest stable when it doesn't). Raised on purpose, in a round of its own. The template has the same file.

- **Thousands removed at once, off the screen's thread** (Declan, 25 Dec 2026: deleting 2,500 selected contacts closed
  Talk; it deleted them one by one on the screen's thread):
  - `plenty_shell::bulk`: `remove_contacts`, `remove_calls`, `remove_texts` (`mms:<id>` for a picture message). They
    go in chunks of 400, each one `applyBatch`, well under the binder's limit and SQLite's 999 arguments. Each takes
    `progress(done, of)` after every chunk and gives back `Removed { done, failed }`. A chunk that fails is noted and
    the rest carry on. `in_chunks` is the plain rule, with unit tests.
  - `plenty_ui::bulk_glue!`'s `run_bulk(&window, work, progress, finished)` runs the work on a thread of its own. The
    page's message changes at most every 150 ms ("Deleting 1,240 of 2,500…", `bulk::deleting`) and ends with the count
    ("2,500 deleted", or "2,480 deleted. 20 couldn't be: try them again", `bulk::deleted`). Selection's bulk actions
    (Delete, Move to the bin) go through it.
  - The sample's Settings › Delete 3,000 made-up rows does the same. The screens walk's first shard taps it and fails
    on a crash, an "isn't responding" or no "3,000 deleted" within 30 seconds.
- **The screenshot notice** (Declan, 25 Dec 2026): screenshots stay blocked by default (Hide from screenshots,
  FLAG_SECURE). When someone takes one anyway, the app says why.
  - The notice reads "Screenshot blocked. This screenshot was blocked by default for your privacy." It has **Keep
    screenshots blocked** (the main button, and what Back does) and **Turn screenshots on**, not highlighted, with a
    **Do not show again** tick under them, unticked.
  - The pieces: `ask_glue!`'s `open_screenshot_notice(&window, then)` and `watch_for_screenshots(&window, tried,
    then)`, which asks `plenty_shell::files::screenshot_tried` every second. `plenty_ui::screenshots` holds the rules:
    `show_notice`, `answer`, `Answer`, and the shared setting `plenty_screenshot_notice_off`
    (`Shared::screenshot_notice_off`).
  - Rust's dialog has a tick under its buttons (`PlentyAskHost.tick-label`, `ticked`), and Back on it can be the main
    button (`back-is-main`). `Dialog` has `foot-tick-label`, `foot-ticked` and `foot-tapped`,
    and `stacked`: the buttons one above the other at full width, with the main one on top. The notice uses it, because
    its labels wrapped to three lines side by side on the Pixel 3a.
  - Android 14 and newer tell the app of a screenshot after saving the (blank) picture. Android 14's SystemUI
    notifies every visible activity that registered (`ScreenshotDetectionController`, then
    `WindowManagerService.notifyScreenshotListeners`), with no FLAG_SECURE check. Android 13 and older don't say.
    Checked on the Pixel 3a (CalyxOS, Android 14) on 25 Dec: with FLAG_SECURE set, a power-button screenshot opened the
    notice.
  - In the sample, Hide from screenshots (Settings › Privacy and security) now sets FLAG_SECURE and watches. Settings
    › Sample checks › The screenshot notice opens it by hand, for the walk.
- **The Back rule** (Talk's loop on the Pixel 9a, 25 Dec 2026): Back only ever goes up a page, and opening a page
  already open below goes back to it instead of stacking a copy.
  - `plenty_ui::pages::Stack` (`open`, `back`, `top`, `pages`, `depth`, `to_first`) and `pages::open` for an app's own
    list. Settings' `shared::Nav::open` keeps the rule.
  - The screens walk presses Back from the deepest page each walk reached until the app closes. It fails when a page
    comes twice, or when Back never leaves within the depth and six more.
- **The share menu** (`plenty_ui::share_menu`, `share_menu_glue!`; Declan, 25 Dec 2026): the one centred menu over
  the blurred page.
  - Its rows: **Share with a family member (Plenty Connect)**, only when joined (the app opens its share sheet,
    `share::Sheet`); **Share with a QR code**, the thing over everything as a QR code (`open_qr`, `PlentyQrHost`,
    drawn by PlentyWindow with the screens hidden; Back or Done closes it); and **Share somewhere else**, Android's
    share sheet with a file (a contact as `share_menu::vcard`, a vCard 3.0, named by `file_name`, through
    `plenty_shell::files::shared_file` and `share_file`).
  - `ContactActions` is a contact card's row of round buttons: Call, Text, Email (a new envelope, `mail.svg`) and
    Share, the Standard's four header shortcuts.
  - The sample's Settings › Sample checks › Share a contact uses all three ways.
- **Words at the screen's edge** (D.8's margin rule; Talk's call details: "Tap a call to add or change its note"
  started at x 0): the layout rules fail plain words (a TextView, not a button or a row) whose box touches the
  screen's left or right edge, outside the page's margins.
  - Its first full run (round 3, 92 problems in 27 shards) found real faults, each fixed where it starts. On every
    page one too-wide piece made the whole page wider than the phone, so every right-hand edge was cut off:
    - `LineBarChart`: its key and the "Swipe for 48 hours →" hint shared one row, wider than a 320-wide phone.
      Weather was cut off at normal text. The names wrap now, and the hint has its own line.
    - `DonutChart` (Budget at large text): the donut shrinks to a third of its size and the values wrap.
    - Settings' Make it yours preview: "Cards, lists and text" wraps.
    - `TextBox`: its label wraps, and its hint is elided inside the box (the server form at large text).
    - `DatePicker`: its three parts shrink together to fit the dialog ("15 December 2026" at large text).
    - `Row`: the label keeps 6rem beside a value, and a long value breaks (the number left "Number" one letter a line).
    - `ActionCard`: the big line breaks a long word ("plentysoftware.org").
    - The sample's New to-do: its When chips sit in a strip that scrolls sideways, like the top bar's.
  - The rule also found two boxes running to the edge with the words inside them: the chooser's group label
    ("December": it now has a right margin), and `TopBar`'s big lines (the margins were inside the spoken box; they're
    outside it now).
  - The rule itself is unchanged. It still fails words at x 0, like Talk's call details.
  - The bulk delete check reads the app's log ("bulk: 3,000 deleted") by the clock, not the message, which is gone
    before a slow emulator's next look. It runs in the walk's last shard, as the first is already the longest.
  - Settings' rows are dealt by how long each took to walk (`shard_of` and `ROW_MINUTES`, the median minutes over the
    seven screens): the longest first, each to the shard with the least so far, with shard 1 (the tabs, the held rows,
    the keyboard check, the join) and the last (the bulk check, Back from the deepest page) starting a little behind. Dealt by count, one shard got
    "Core 0.34.0 pieces" (52 minutes at large text) and more, and ran 119 of its 120 minutes. Sideways now walks in six
    shards, like large text. The time limit is unchanged.
  - `Row`'s label keeps 6rem only beside a value, so the recycle bin's rows still narrow beside Bring it back.
- **A row scrolled out of a list is out of sight for TalkBack too** (Screens 51788736902, sideways): the sound
  chooser has room for three of its four choices, and Slint gave the fourth ("Wired headset") its whole box, over
  the menu's Cancel row. TalkBack and the walk took it for one they could tap, and the tap did nothing.
  - The lists inside `Menu`, `QuickPanel` and `Dialog` (so `ChoiceDialog`, `ShareSheet` and Rust's dialogs) are
    marked `accessible-id: "plenty-clip"`. Core's AccessKit (`vendor/accesskit_android-0.9.1`, its fifth change)
    gives each node inside one only the part of its box that shows. When nothing of it shows, it isn't visible to
    the user, so TalkBack skips it and the walk scrolls the list to reach it.
  - The trimming is plain numbers in `src/clip.rs`, tested by Check's new "AccessKit's box trimming" step: fully in
    sight, partly scrolled out (trimmed), right out (not shown), nested scrollers, and none.
- **Booked for 0.34.8** (the Talk look audit, `4-Apps/Talk/20261225 Talk look audit 1.0.0.md`): the history list,
  the timeline and Bubble, `plenty_ui::format`, DialPad, the grouped detail list, the row-actions rule, EmptyScreen and
  the warning card.

**What each app must do** (moving to 0.34.7):
- **The join page, in the main `.slint`:** take out `if PlentyJoin.open: JoinStart { }` (PlentyWindow draws it now;
  left in, it's a second, hidden copy). Keep exporting `PlentyJoin`, keep `(PlentyJoin.open ? 1 : 0)` in `depth` and
  `PlentyJoin.tapped("back")` in the window's Back. `JoinStart` may go from the import line.
- **Nothing else is needed to compile.** The menu and the dialog leave the tree by themselves (Core's AccessKit, through
  the app's `[patch.crates-io]` line for `vendor/accesskit_android-0.9.1`, which every app already has).
- **`rust-toolchain.toml`:** copy the template's to the repo's top (1.101.0), and fix whatever clippy 1.101 says in the
  same round.
- **Every synced app:** "N of M" on the Getting page (an app with `SyncApp::progress` adds `progress_of(n, of)` and
  calls `join_start::getting_of(house, n, of)` in place of `getting_count`); deletes from Plenty Connect only need
  nothing (the round keeps the copy).
- **Every synced app's Restore:** copy `templates/app/.github/workflows/restore.yml` (pinned to the app's plenty-core
  commit, with its debug package and work branches), write `tools/restore-seed.mjs` (it prints the join link and
  writes `{"<list>": [{"id", "data"}]}` to `PLENTY_RESTORE_SENT`) and `tools/restore.json`, and have Restore green on
  a release's commit. An app with whisper.cpp also passes `extra-apt: cmake libclang-dev`, `rust-env: GGML_NATIVE=OFF`
  and a `build-lib` with `--link-libcxx-shared`.
- **Every app's pages, at large text on a small phone:** no row of chips in a plain `HorizontalLayout` (use a sideways
  strip, like the top bar's), and no long single words in a text that can't break (add `overflow: elide` to a
  word-wrapped text, as `Row` does). The walk's margin rule fails what's left.
- **An app's own scrolling popup** (a list in a card over the page, not one of Core's): give its scroller
  `accessible-role: groupbox; accessible-id: "plenty-clip";` so rows scrolled out of it leave the tree.
- **Every app's Household:** replace its own `household.yml` with the template's (the shared `app-household.yml`),
  passing its package and the build inputs its own had; `tools/screens-household.mjs` stays.
- **Every app that releases:** each release commit writes a new `.github/release-note.md` naming the version
  ("Plenty Notes 0.23.1: …"), or the release stops.
- **Every app with selection:** its bulk actions go through `run_bulk`, with `plenty_shell::bulk`'s removes (Talk:
  Contacts, Calls and Messages' Delete in place of one delete each).
- **Every app:**
  - `watch_for_screenshots` and `open_screenshot_notice` once its screen starts: `plenty_shell::files::watch_screenshots`,
    and the notice when `screenshots::show_notice` says so. Keep the answer with `screenshots::answer`, then
    `secure_screen(!hide_screens)`.
  - Its own pages keep their stack in `pages::Stack` (Back pops and never pushes; a page already open is gone back to).
  - Text inside the page's margins.
  - An app that exports `PlentyAskHost` gets the tick with no change; an app that shares exports `PlentyQrHost`.
- **Plenty Talk:**
  - The contact card's header: `ContactActions` (Call, Text, Email, Share) with `share_menu_glue!`'s `open_share`.
    Family goes to its share sheet, QR to `open_qr` with the vCard, and Elsewhere to the `.vcf` through `share_file`.
  - The loop on conversation details: open its pages through `pages::Stack`.
  - Restore: its own `restore.yml` becomes a call to `app-restore.yml` with `package: org.plentysoftware.talk.debug`,
    `before: bash tools/screens_seed.sh "$PKG"`, `extra-apt: cmake libclang-dev`, `rust-env: GGML_NATIVE=OFF`,
    `build-lib: cd crates/app && cargo ndk --platform 26 -t x86_64 --link-libcxx-shared -o jniLibs build --release
    --locked` and a `build-apk` that copies `android/app/build/outputs/apk/talk/debug/*x86_64*.apk` to `restore.apk`;
    `templates/app/tools/restore.json` becomes its `tools/restore.json`; its own `tools/restore_check.py` goes (keep
    `restore-seed.mjs`). Its own release-note step goes once its `release.yml` uses the shared one.
  - It's been a while (0.24.7): `checkin::Every` becomes `plenty_shell::nudge::Every` (its words `talk_checkin_<name>`,
    or `talk_checkin_every_days` / `_months` with `count()`; `Every::CHOICES` is the four usual ones, the custom choice
    stays Talk's); `CheckIn::due` and `is_due` call a `Nudge { every, since, snooze, later_at }` with hour 10; `reminded` and
    `later` use `Nudge::reminded` and `Nudge::later(now, DAY)` (a stored nudge keeps `later_at` beside `snooze`;
    one stored before this has `later_at` 0, so a call since its Later restarts it); check-ins are set with `remind::plan_kind(phone,
    checkin::REMINDER, …)` and scheduled texts with their own prefix, in place of one shared `remind::plan` (Talk's own
    fix for row 23 can then go). Its guard that leaves a notice alone when reminded less than a minute ago can go
    once it's on 0.34.7 (Core delivers each reminder once).
- **Plenty Connect's app:** the join page as above; its own full-page overlays (if any are drawn over its screens) hide
  what's under them the same way (the Standard §6.7b point 12).

## 0.34.6 (December 2026)

Choose exactly what to export or import, choosing several things in a list, deletes that stay on the phone, and a new phone's things brought down once. For Declan's move to a new phone (24 Dec 2026). One small change for Plenty Connect (below).

- **Choose what to export or import** (`plenty_ui::choose`, `plenty_ui::choose_glue!`; the `PlentyChooseHost` page, drawn by `PlentyWindow` over every screen): the kinds, each with a tick (all, some or none), and a tap on a kind opens its single items to leave some out. Ticking or opening a kind ticks all of it. The app gives a `choose::Source` (its kinds, and each kind's items a page of 100 at a time, so twenty thousand calls cost nothing) or `choose::Lists` over lists in memory; `Kind::settings()` and `Kind::connect()` are the shared ones. `open_choose(&window, For::Export | For::Import, source, then)` hands back a `choose::Choice` (`includes(kind, id)`, `has(kind)`, `is_everything()`, `to_json()` and `from_json()`), or `None` for Back. Choose what to import works the same way over what the file holds.
- **Choosing several things in a list** (`plenty_ui::select::Selection`, `Chosen`): a hold starts it with that row, taps add or take off, Select all and Select none, and the app's actions for all of them (`Chosen::Only` or `Chosen::AllBut`, so Select all costs nothing). `SelectBar` gains `can-select-all`, `all-chosen`, `select-all()`, `select-none()`, `actions` (icons, as `TopBar`'s) and `more` (behind ⋮), with `action(id)`. `PeopleRow` gains `selected` (a tick in place of the picture, and a tinted row) and `selected-word`. Back ends it (`Selection::end`).
- **Deletes stay on the phone by default** (`plenty_sync::removed_here`; the Standard 4.9.0 §6.7b): an app takes a thing off the phone without telling the server and calls `removed_here::remove_here(client, collection, ids)`; the round never brings it down again, a delete from the server still goes through, and `removed_here::bring_back(app, collection, ids)` brings it back on the next round.
- **A new phone's things come down once:** the first pull after a restore starts from what the restore already brought down (it came down twice before), and the restore finds each record's newest copy with a map (it looked through the whole list for each one).
- **What's waiting:** `SyncApp::waiting()` (default `None`) says, in the app's words, what came down but can't go into the phone yet ("120 texts are waiting. Make Talk your texting app to bring them in."). The round keeps it (`SyncState::waiting`, `Outcome::waiting`, `Joined::waiting`); Got it and the Plenty Connect page show it; `round::refresh_waiting(app)` reads it again once the app has written them. `SyncApp::progress(n)` hears how many have come down, every `round::PROGRESS_EVERY` (200).
- **Calls and texts in bulk:** `telecom::add_calls(phone, &calls_json(&[NewCall]))` and `texting::add_texts(phone, &texts_json(&[StoredText]))`, in batches of 500, give each one's row id in the list's order: the new row's, or the row already there for one already in (the same number, type and second; texts also the words), so the same file twice doubles nothing and a sync links each to its shared id (`None` for an entry that wasn't one; `None` overall when the app may not write).
- **`telecom::roles_changed(phone)`**: whether the phone or texting role changed since last asked (Android doesn't tell an app); ask on every resume.
- **Where new contacts go:** `contacts::default_account(phone)` is the phone's default account for new contacts (Android 14 and later), or `None` for the phone itself; a contact put in with no account where the default is a Google account may be refused or hidden on Android 16.
- **The Getting line counts:** `join_start::getting_count(house, n)` says "Getting your things from Home… 1,240 brought in so far" from `SyncApp::progress`, so a long first sync visibly moves (the server gives no total yet: "N of M" is booked for Plenty Connect 0.35.5 and a later Core).
- **The screens walk taps a row again where it can be tapped:** when a row did nothing and the list moved up for its second tap, the row could go out of sight under the page's own header and never come back (large text's Weather pieces › Rough location, once, seen and never walked twice); the list is now pulled down a little until the row is in sight. Before that second tap it also waits up to 4 s for a late Android screen, so one is never blamed on the next row. A row that really does nothing still fails as doing nothing twice.
- **The selection bar keeps to its limits** (Talk on the Pixel 3a): a text-only `BarAction` is as wide as its words (Select all was given 48 px and ran over the next icon, and the count was cut to "…"); `SelectBar` shows at most 2 of `actions` (the rest go in `more`), never cuts the count short (two lines before that), and turns Select all and Select none into one icon, still spoken with their words, when the words don't fit.
- **Android's date and time pickers and the fingerprint prompt answer Rust again:** `PlentyPickers` and `PlentyBiometric` load the app's Rust library before asking, as every other shell class with a native answer does (NativeActivity opens the library outside the class loader's list, so the answer failed with UnsatisfiedLinkError; Talk on the Pixel 3a).
- **The choose page's buttons say when they'd do nothing** (Talk's screens check): Select all can't be pressed while all of a kind is ticked, nor Select none while none is (`Chooser::all_enabled`, `none_enabled`); a kind with no items reads "None to choose" and can't be ticked or opened (`Kind::is_empty`). The sample's page has such a kind (Texts).
- **The app's screens are hidden while the choose page covers them**, so a screen reader and the screens walk read only the page on top (Talk's walk read Your data's title and rows under it, and tapped them).
- **Waiting is not a problem:** what came down and waits on the person (`SyncState::waiting`) is no longer in `sync_status::problems`; it fills `Connect::waiting_for`, and the Plenty Connect card shows it under its own heading, "Waiting for you", in the card's normal tone (Talk's restore read "Problem"). An app's own `waiting_for` shows the same way.
- **The sample** walks the new pages: Choose what to export, and choosing several messages on People and calls (hold a message, Select all, Archive, Remove, ⋮, Back).

**For an app moving to 0.34.6:**
- Plenty Connect builds `join_runner::Joined` itself: add `waiting: None` when it moves to 0.34.6 (it stays on 0.34.4 for now).
- To use the new pages, export `PlentyChooseHost`, `PlentyChooseKind` and `PlentyChooseRow` from the app's `.slint` beside `PlentyAskHost`, and add `plenty_ui::choose_glue!(Window)`.
- Plenty Talk: Choose what to export and import with a `choose::Source` (contacts by lookup, conversations by thread, calls by id grouped by month); texts back with `add_texts`; calls with `add_calls`; `SyncApp::waiting`; deletes on the phone through `removed_here` unless the person turned "Deletes reach Plenty Connect" on.

## 0.34.5 (December 2026)

Calls and texts the way Fossify's Phone and Messages do them, the Format page's description, and the self-test in shards. Two small changes for Plenty Talk (below); every other app compiles unchanged.

- **Message notices** (`plenty_shell::notify::show_message(phone, &Notice, &Message, Option<&Reply>)`, `plenty_shell::conversation::{Message, Person, Line}`): a text's notification as Android's `MessagingStyle`, with `CATEGORY_MESSAGE`, the sender as a `Person` (the contact's lookup address, else `tel:` and the number, and whether they're starred), everyone in it added to the notice, and a long-lived conversation shortcut per thread (`Message::shortcut`: pushed, reported as used and set on the notice on Android 11 and later). Do Not Disturb's and Bedtime's "messages from contacts" and "from starred contacts" then match the sender, and Android lists the notice with the conversations (priority conversations and bubbles too). With `Message::keep_earlier` the lines already showing are read back, so a second text adds to the notice; after a reply, show it again with the reply as a line from this phone (`from: None`) and the notice `silent`. A sender whose address has letters gets no Reply (`Message::can_reply`). Private notifications show only the plain words, the sender's address kept for Do Not Disturb. If Android refuses the style, the notice is shown the usual way. `show_notice` and `show_with_reply` are unchanged: an app chooses the message kind per notice.
- **Texts are handled off Android's main thread:** `PlentySmsIn` (and `PlentyMmsIn` and `PlentySmsReport`, which extend it) hands every text, picture message notice, report and download to one worker thread, in the order they came, and finishes the broadcast in a `finally`, whatever the app's Rust does. A cold start's library load, the store, the name lookup and the notice no longer hold the main thread. Each is logged with how long it took (never a number or words).
- **Delivery reports say what happened:** `sms_delivered` now carries the report's own `status`, `format` and `pdu`; read it as `plenty_shell::telecom::Delivery` and ask `delivered()` (`Yes`, `Pending`, `Failed`, GSM and CDMA statuses both). The result code alone was nearly always OK.
- **A picture message is never lost:** `plenty_shell::telecom::keep_mms_notice(phone, &MmsNotice)` keeps its notice in Android's store (an m-notification-ind row, `m_type` 130, unread in the sender's thread) before it's fetched, so a failed download leaves an item to fetch again; the app deletes it or puts the fetched message in its place.
- **Calls:**
  - When the full-screen call notice can't show (notifications off, or no full-screen permission on Android 14 and later), the shell opens the call screen itself for a ringing call, once a call; if that fails, the notice is posted again. `telecom::full_screen_allowed` and `telecom::open_full_screen_page` (the same as `ring::`'s) are there for a Settings row.
  - The call notice carries the caller as a person (`CallAnswer::person`, the contact's lookup address; "" uses the call's own `tel:`), as AOSP's dialer does, so Do Not Disturb lets a starred caller's call screen through.
  - Answer on the call notice opens the call screen and answers there (an activity, not a broadcast that starts one, which Android 12 and later stop).
  - A call waiting for its SIM ("ask every time" on a phone with two SIMs) is `choose_sim`, not `dialling`; answer with `telecom::act(phone, id, "sim", sim_id)` (the id from `telecom::sims`). It waited at "Calling…" for ever before.
  - Call screening logs how long it took (Android allows about 5 seconds), and `ScreenAnswer::skip_log` leaves a blocked call out of the call log.
- **`rows::query_why`** reads rows or says why it couldn't ("not there", or the failure's kind and Android's words with every digit as `#`); `PlentyRows` logs the same.
- **Format's description names only the groups the page shows** (`settings::hide_unused`, `settings::format_description`): Talk's Format, with only date and time, says "How dates and times are written. Each starts from your region."
- **The screens check's self-test walks in three shards** with the same coverage (`selftest-shards` in `app-screens.yml`; `screens-merge.py --selftest` and `tools/screens_selftest.py` judge every planted problem over all the shards together). Its time limit is unchanged. At 0.34.4 it took 4 h 42 m of 330 minutes as one walk.

**For an app moving to 0.34.5 (Plenty Talk):**
- `telecom::CallAnswer` has `person` and `telecom::ScreenAnswer` has `skip_log`: an app that builds them field by field adds them (or `..Default::default()`).
- A call's `state` can be `choose_sim`: show the SIM picker and answer with `act(…, "sim", id)`.
- Texts: `notify::show_message` in place of `show_notice`/`show_with_reply`, one `note.id` and `Message::shortcut` per thread, `keep_earlier: true`.

## 0.34.4 (December 2026)

Faster starts, Back's focus back, and more checks. Additive: an app on 0.34.3 compiles unchanged.

- **Start work after the first frame:** `plenty_ui::first_frame::after_first_frame(job)` runs `job` once the app's first frame is drawn (at most 3 seconds after it was asked for, if nothing is drawn). `plenty_ui::first_frame_glue!(Window)` gives `wire_first_frame(&w)`, which an app calls once after making its window. Start work the first screen doesn't need (checks, shortcuts, the family door) goes in `after_first_frame`. Measured on a Pixel 3a with the sample's release build, from process start to the first frame on screen: 363 ms before, 285 ms with this.
- **The GL and Skia contexts made while the app starts** (`vendor/slint-gl-context-warm.patch`, applied by `tools/slint.sh`): on Android, Core's Slint makes the EGL context and Skia's GPU context on a thread of their own as the window is set up, and the first surface uses them. No app change. With the item above, the first frame comes at about 225 ms.
- **Back's focus comes back on every page change, again** (`PlentyWindow.page`, and the top bar's back arrow; 0.34.3 had taken it out). The tap it was blamed for, sideways Settings › Backups doing nothing, was the sample having no Backups page: it still did nothing with the focus taken out, and it was fixed in 0.34.3. An app binds `page` to anything that changes with its page (the sample: `"" + root.screen + "/" + root.settings-title`).
- **Checks** (`tools/screens.py`):
  - After each tap, Back and scroll, the walk waits for a still screen (at most 4 seconds) and reuses its last look (D.9).
  - On the first shard, each tab's first list row is held and its ⋮ pressed, and text boxes are checked to stay in sight with the keyboard up (D.7).
  - A message or a toast that came and went while the screen settled counts as a tap's answer: the walk keeps its first look after the tap. Copy's 4-second "Copied", sideways where Android shows no clipboard chip, had gone by the settled look.
  - Each page opened from Settings' main page gets a Back straight away, with no tap first: it must come back to Settings, not close the app. Then the page is opened again and walked.
- **The sample's release APK** (`.github/workflows/sample-apk.yml`): an arm64 release build of the sample on a push to the start-speed branch, for timing on a phone (with `vendor/slint-start-times.patch` and `slint-warm-marks.patch`, used only there).

## 0.34.3 (December 2026)

Everything held for Talk and Plenty Connect. Additive: an app on 0.34.2 compiles unchanged.

- **No window-level Back focus** (as 0.34.2, core-0342 6043883; back in 0.34.4, see above): with it, a tap on sideways Settings › Backups did nothing (the row was in sight and still: the app ignored it). The window, the top bar and the theme are 0.34.1's again, and 0.34.3's `PlentyWindow.page` is gone with it (no app had bound it). `take-back-focus()` stays for a page changed some other way. Back's focus by the window waits for a later Core that finds why it swallowed the tap.
- **The sample's Backups page**: Your data › Backups opens Core's shared Backups page (it reopened Settings' main page), with Back up now and the backup password answered by Core (`toggled_shared` for the password switch).
- **The screens walk and a page's own header**: a list row's middle under the page's header (drawn before the list; sideways Weather's place dots and temperature) counts as covered (`under_header`): a button inside the row's box that isn't part of it, or words as wide as the row that begin above it. At a page's end the list is pulled down a little for rows left under it (twice at most). Taps there had landed on the place dots.
- **Back after Rust's dialog**: when the dialog `ask_glue!` opens closes, the window takes the focus back from its password box. Back then reaches the app instead of closing it (the sample's Backups after the backup password).
- **The screens walk and a dialog that brings the keyboard up**: if the dialog is still there after Back, a second Back closes it. The first Back only closed the keyboard, and rows under the dialog were tapped. A switch that opens a dialog (the backup password) is now treated as a dialog: it's closed without choosing, not "switched back" with a tap under it.
- **`ZoomPicture.fit-height`** (the Standard 4.7.2 §5.5): the picture square, at most 70% of the list's visible height (`list-height`), so the page can always be dragged past it. An app with a ZoomPicture in a scrolling page writes `height: self.fit-height; list-height: scroll.visible-height;` in place of `height: self.width` (Plenty Weather's radar, in its next round).
- **The family store** (Talk's TALK-05): an app's own extras (Talk's colours and call notes) by collection and key, each a JSON value with when it last changed; the newest change wins, a `null` value is a removal that travels.
  - `plenty_model::extras::{Extra, FamilyStore}` (`get`, `put`, `all`).
  - `plenty_store::extras::Extras::new(&store).with_person(client.person_id().as_deref())` keeps them in a `…-extras` collection (Talk's `talk-extras`), one record per key under the person's id (`here.<key>` before joining, on this phone only; `rekey` moves them, in `before_push`). `OwnedExtras` keeps its store for a door.
  - `Store::apply` keeps the newest change in every `…-extras` collection, both ways: an older copy from the server never replaces a newer one here, which goes up again.
  - `plenty_sync::extras::collection(&client, "talk-extras")` gives the round's collection once the server's last hello listed it (`Client::heard_collection`, and `client::collections(&hello)`); until then the extras wait on the phone.
  - Across the family's packages on one phone: the home's `SyncApp::family_store()` gives `family_store::Shared { store, members }`. Core's door answers `store_hello`, `store_get`, `store_put` and `store_all` (200 a page) to members only, for `…-extras` collections only. The others use `plenty_shell::family::family_store(phone, package)`, a `family_store::Remote` (None: no store there).
- **A top-bar action on `SettingsPage`:** `actions: [TopAction]` and `action(id)`, drawn in the family order before ⋮ (Plenty Connect's Rename on your own person page; a menu of one isn't a menu). `has-menu` stays.
- **Core answers the shared Settings rows:**
  - `ask_glue!(Window)` gives `open_confirm`, `open_password` and `close_ask`: the one dialog drawn by `PlentyWindow` over everything (`PlentyAskHost`; Back closes it).
  - `shared_rows_glue!(Window)` gives `answer_shared_row(&w, id, phone, said)` for Lock the sync files (`folder_lock`: the pick-one menu, then the password or "Leave the sync files unlocked?") and Back up now (`backup_now`), and `toggled_shared` for the backup password switch. The app gives a `plenty_ui::shared_rows::SharedRowsPhone`.
  - An app that answers these rows itself keeps working.
- **OK off while nothing is typed:** `Button.enabled` (faded, taps ignored, Android told it can't be used now) and `Dialog.main-enabled`. The password dialog's OK uses it.
- **Maven Central's 429s:** every Gradle build in the shared Build, Screens and Release, the template's Household and Check's shell job goes through `tools/gradle-retry.sh`. It tries again after 60 s and then 120 s only when a download failed, with Gradle's own retries raised; any other failure stops at once (`tools/test_gradle_retry.sh` in Check). The shared Screens also installs the arm64 Rust target.
- **Core's Screens keeps an arm64 sample** (plan D.12): the pass's `screens-apk` holds the phones' arm64 library beside the emulator's, for phone trials.
- **Shared rows an app has no use for are hidden** (Declan; the Standard 4.7.1): `family.toml`'s `format_rows` (the Format rows an app shows: units, temperature, currency, thousands, energy, date, time, first_day) and `hide_rows` (any other shared row, by its key), read into `plenty_model::family::rows(package)`. Every shared page `Nav` builds goes through `plenty_ui::settings::hide_unused`, Search settings too, and a section left empty goes. The shell gives plenty-ui the app's package as it opens (`settings::set_package`), so no app changes. Talk, Phone, Messages, Contacts and Plenty Connect show only date format and 12 or 24-hour on Format.
- `HeaderCard.icon-own-colours`: with `has-icon`, the icon is an app's own icon, drawn 72px in its own colours with no tile behind it (Plenty Connect's app pages).
- **The ci-results report is Core's** (plan D.10): `tools/ci-result.sh` replaces `plenty-apps`' `publish_ci_result.sh` in the shared Screens and the template's Household.
  - Pictures are never committed (the run's downloads hold them).
  - Each publish tidies away folders no workflow writes now, and those of branches that are gone (`--tidy`, `--dry-run`; tested in Check on a made-up tree).
- `nearby_devices` in Talk's and Phone's first-use needs (Bluetooth device names in the sound chooser).

**What an app changes** (none of it needed to compile):

- Talk: TALK-05 through the family store (above).
- Plenty Connect's server: `talk-extras` in its collections.
- Plenty Connect's app: your own person page's Rename as a `SettingsPage` action; app pages' HeaderCard with `icon-own-colours`; the icon cache keyed on `plenty_shell::family::app_version` (there since 0.34.1).
- Any app: hand `folder_lock`, `backup_now` and the backup password switch to `answer_shared_row` and `toggled_shared` (its `.slint` exports `PlentyAskHost`).

## 0.34.2 (December 2026)

Security and the app template (track E, with step 0.3 of the 0.34.0 plan). Nothing a person sees changes.

- **Libraries raised for RustSec advisories:** `p256` 0.14 in `plenty-crypto` and `plenty-sync` (`crypto-bigint` 0.5.5 leaves the lock: RUSTSEC-2026-0387), `rusqlite` 0.41 in `plenty-store` and `plenty-nutrition` (`libsqlite3-sys` 0.39, its bundled SQLite past RUSTSEC-2026-0459; the store's file is the same SQLite file), `quick-xml` 0.41 in `plenty-links` (RUSTSEC-2026-0194 and -0195). Every vector in `vectors/` passes unchanged.
- **Seal functions return errors:** `boxv1::seal`, `atrest::seal` and `atrest::seal_text` give a `Result`, never empty bytes or a bare `"s1:"`. A request that can't be sealed isn't sent (`SyncError` "box"); a phone-to-phone send that can't be sealed stops.
- **Android's own backup and device transfer off** in every app: the shell's manifest sets `allowBackup="false"`, `fullBackupContent="false"` and `dataExtractionRules="@xml/plenty_data_extraction"` (every domain left out of cloud backup and device transfer). Plenty's own Transfer between devices and Bring in are unaffected.
- **`deny.toml` and `cargo deny`** (advisories, licences, duplicates, sources) on the workspace and the sample in Check, and every week (`advisories.yml`, which opens an issue when it fails); an ignore needs a reason and a review date (`tools/deny_dates.py`), and a made-up lock with the old `crypto-bigint` must be refused (`tools/test-locks/`).
- **Every action pinned to a full commit id** (`tools/pins.sh`, in Check and every app's Build); Dependabot offers newer pins monthly.
- **The app template** (`templates/app/`, with its guide): Build, Screens, Household and Release workflows, `deny.toml`, 4 GB for Gradle, the permission list and the manifest lines. **The shared release** (`app-release.yml`): built unsigned with no secrets, signed in a job of its own (the `plenty-release` environment, nothing but `zipalign` and `apksigner`, the Plenty Apps fingerprint checked), then published and F-Droid told. Its shape is held by `tools/release_check.py`, and `release-dry-run.yml` runs it on the sample with a throwaway key.
- **The shared Build** (`app-build.yml`) also runs `cargo deny check advisories licenses`, `tools/pins.sh` on the app's workflows, the app lint, and `tools/apk_check.py` on the debug APKs: every permission in `android/permissions.txt`, backup and transfer off.
- The app lint (`tools/app-lint.py`) skips `docs`: screenshots there aren't icons.
- **A fast flick scrolls a page inside a sideways swipe** (Weather's main screen, swiping between places; found by the screens walk sideways and on a Pixel 3a, also on Weather's Today tab): Slint's `SwipeGestureHandler` held each press back, and the page's scroller inside only had it replayed, so a fast swipe up or down never scrolled. Core's Slint now lets the press go straight on when the handler takes only sideways swipes (Weather's places, or tabs), so the scroller inside holds it itself (`vendor/slint-swipe-no-delay.patch`, applied by `tools/slint.sh`); a sideways swipe past the threshold is still taken. A handler that takes swipes up or down holds the press back as before: pull to refresh needs it, and the text boxes' `TapToType`, so a drag that starts on a box never brings the keyboard up (checked on the Pixel 3a with pull to refresh, the text boxes and the hold menu). No app change.
- **ammonia 4.2.7** (plenty-links): RUSTSEC-2026-0716, published 23 Dec, is fixed in it. Plenty Links never allows `math` or `set`, so it was never open to the fault, but cargo deny refuses 4.2.6.
- **The screens walk** waits for the screen to stop moving before a page's first tap and before a retry (a tap on a list still settling only stopped it: "did nothing twice" on the first row sideways), and 15 scrolls without a new row count as the page's end, with its last passes (Weather's moving radar never let the page end, so rows under Android's navigation bar were never tried).
- **The screens walk's sweep from a page's top** swipes inside the list's own box when a swipe from the screen's middle moves nothing (it began on a tall top bar: sideways Weather, whose Open Alerts, scrolled out of sight by a retry, never came back).
- **The screens walk sees a gliding list** by where the words are, not only which (a list gliding with the same rows in sight looked still, and the next tap only stopped it: sideways Backups "did nothing twice"), and a scroll that moves nothing from the list's middle is tried once more at the list's edge (sideways Weather's radar picture and chart keep a drag to themselves). Beside each problem's picture, and at a page's end with rows not walked, the emulator's look at the screen is kept as `.xml` with the pictures.
- `SECURITY.md`: what Core holds and how it's kept. Plenty Connect over https needs a certificate from a public authority (or plain http at home, with Plenty's own encryption); the phone's own certificate store is for a later Core.

**What an app changes** when it moves to 0.34.2 (the template's guide, `templates/app/README.md`):

- A call to `boxv1::seal`, `atrest::seal` or `atrest::seal_text` handles the `Result` (a compile error shows each).
- An app that uses `p256`, `rusqlite` or `quick-xml` itself raises them to the same versions (two `rusqlite` versions can't share one app: both link SQLite). `SecretKey::random` is gone with rand_core 0.10: use `plenty_crypto::keys::new_secret()`.
- `android/permissions.txt` from the template, with the app's own permissions and why; the ones it doesn't use removed from its manifest. Its own `allowBackup` and `fullBackupContent` lines go (or stay identical).
- Every `uses:` in its workflows pinned to a commit id; `deny.toml` with the template's `[advisories]`; the advisories it names raised in its own lock.
- `release.yml` from the template (two names), the Gradle signing block removed, and the `plenty-release` environment made by the coordinator.

## 0.34.1 (December 2026)

The look's second half and the checks that hold it: Talk's pieces, the family look decided in the look book (Declan's answers, Standard 4.7.0), stricter screens checks, and two camera and family pieces. Additive: an app on 0.34.0 compiles unchanged; what each app changes to match is in `docs/UI-CHANGES.md`.

**Track E comes as 0.34.2:** p256 0.14 and the other library upgrades, `deny.toml` and the advisory check, seal functions returning errors, Android backup and transfer off with minimal permissions, the app template with pinned actions and its signing job, SECURITY.md (its branch, `core-0342-e`, is on GitHub).

Fixes from the seven-variant check (Screens 50995218233):

- Plenty Connect's "Encrypted link" is a shown value (`Row::Fixed`), not an action row with no action: it was a dead tap in every joined app (Talk's Household check).
- A shown value's ⓘ (`Row::Fixed`) shows its words under the row itself, and hides them on a second tap; it no longer calls `tapped()` for the app to show them (Plenty Connect's Encrypted link ⓘ was a dead tap in an app that didn't).
- The shared screens workflow's report job may take 60 minutes (Talk's 28 screens ran past 20).
- Apps answer Core's Settings rows themselves; Talk's check found three it didn't: `folder_lock` (Lock the sync files: `Keep::set_lock`), `backup_now` (Back up now), and the backup password dialog's OK with an empty box (say why, or keep OK off until something is typed). The sample answers rows it doesn't do with "Not in the sample", so its check can't catch an app's missing answer.
- `PinnedItems`: a pinned line is as tall as its words; at a large text size a wrapped line was drawn under the label after it.
- Apps: when a page changes with Back's depth unchanged (a pieces page's own page, a form back to its list), call `take-back-focus()`: a page that closed holding the focus left the next Back nowhere to go, and it closed the app (Two columns on the tablet; Talk's Back bug). Taking the focus back in the window itself, on every Back or on a top bar's back arrow, was taken out while the checks were derailed (the cause turned out to be the walk's own swipe), so it waits for 0.34.2.

The look, part 1 (Talk's pieces):

- **One centred menu** for everything, the ⋮ included (`MenuPlace.anchored` and `menu::open_anchored` keep their names and open centred); rows may carry an icon (a parallel `icons` list) and a second line; a menu with a ticked row is a pick-one list with the **choice circle** on every row (`ChoiceCircle`, also in the Choice dialog, `ChooserScreen` and `RadioCard`, whose card gets a 3px accent outline). `menu::open_hold` titles a hold menu with the row's name; `menu::open_quick` is the quick chooser (a tap switches at once and closes).
- **Unread** on `PeopleRow` and `ListRow`: `strong` with `count` and `count-spoken`, the time in the accent and the count as an accent badge under it.
- **The top bar's picture button** (a 32px photo or initial in a 48px button, before ⋮), **`HeaderCard`** centred with up to three 48px round shortcuts, a header that scrolls away as a list's first item.
- **The call bar as a band at the very top** in green (`#17A35B`), or the accent a person chose, and orange (`#F2994A`) while muted, the top bar under it dropping its status-bar room (`PlentyTheme.call-band`). **The sound chooser** in the shell (Phone, Speaker, Bluetooth by the device's name while connected, Wired headset while plugged in). `CallScreen`'s Silence works on a waiting call ("Ringing silenced").
- Round keys keep one size (64px) at every text size; the small gap is 8px; new `speaker.svg`, `earpiece.svg`, `bluetooth.svg`, `headset.svg` and `photos.svg`.
- **`PeopleRow.held`** with `has-hold` (a 550ms hold, or a screen reader's expand), for hold menus on call, conversation and contact rows.

The look, part 2 (the family):

- **The app's Text size on top of the phone's:** `PlentyWindow` reads the phone's size itself and multiplies it by `PlentyTheme.text-size`, which `apply_theme` sets (phone large · app large is 1.5×). No app change.
- **Centred tiles** (`TileGrid`); **a thin line between the rows of a card** (`SettingsList`, and `RowLine` for an app's own cards) with each group its own card; › on Help and Send feedback; one "Nothing matches".
- **JoinScreen** keeps the name box, what happened and Join in a fixed footer under the scrolling words, above the keyboard too.
- Format opens only from Settings (Look and feel), as the Standard places it; Language and region no longer has its own Format row.
- **From Plenty Connect** on Transfer between devices, once the app answers it: `transfer::offer_from_connect(true)`, then `Tapped::Action(transfer::FROM_CONNECT_ID)` (not a new `Move`, so apps compile).
- **`MarkdownView` read only to Android too:** with `can-tick` false its boxes are shown ticked or not, with nothing to tap (a screen reader offered a tap that did nothing). No app change.
- **`RoundKey`** (the call keys) tells Android when a key can't be used now (`accessible-enabled`), so a screen reader doesn't offer a tap that does nothing. No app change.
- **`DayCircles` and `DonutChart` fit a small phone at a large text size** (the circles share the width; the donut gives way to its legend, down to half its size). No app change.
- **`markdown::tick` ticks the box the formatted view shows** (the same parser as `markdown::blocks`). Same signature.
- **A switch is Android's `Switch`** to TalkBack and the checks (the vendored AccessKit's second change). An app picks it up with its `[patch.crates-io]` as before.
- `tools/app-lint.py`: an app ships no Settings icon of its own (the template's Check runs it once track E lands).

Checks:

- The faster checks (`ci-speed`): the shared `app-build.yml` and `app-screens.yml`, Screens walked in shards side by side and joined by `tools/screens-merge.py`.
- **Coverage on every page:** a row seen and neither walked nor left for a stated reason fails ("seen, never walked"); a row that does nothing on screen is tapped once more after the list moves, and doing nothing twice fails as a dead button unless the app lists it, one row at a time with its reason, in its `PLENTY_SCREENS_INERT` file (the shared workflow's `inert` input). Cut-off rows wait for a scroll (`on_screen`); rows under Android's own bars are tried at a page's end; a page that closed along with one it opened is opened again to walk the rest; a list of choices is pictured once.
- **A page is known by more than its first words:** never a text box's own words or a pager's "N of M"; a tap that leaves most of the page's buttons in place, nothing newly covered, changed that page and opened nothing. A tap that changes nothing still fails, whatever stays in place: and so does a switch that changes nothing (only one whose on or off can't be read is kept as a finding with that reason); the self-test plants both, and they must be listed. A choice already chosen and tapped again is listed as that; a button Android is told can't be used is listed, not tapped. Screens takes `only` (one variant) by hand to find faults quickly; the pass is all seven and the self-test.
- Join is scrolled to before it's tapped; `scroll_to_top()` works sideways; Back closes an open menu after a swipe.
- The emulator's system image is kept in the Actions cache. The speed check is shared (`tools/screens-timing.sh`, app-screens.yml's `timing`), with `plenty_ui::timing` and `timing_glue!` for an app's "time: …" lines: a warm start over 1 s or a tab switch over 300 ms fails.
- Check fails when the sample's `Cargo.lock` is out of date. Screens keeps the sample's APK 7 days as `screens-apk`.

The shell:

- `camera::take_exposed`: one photo with its own exposure time and ISO, then the camera goes back to what it was set to, so the live picture stays quick; `camera::long_exposure` says how a long exposure is taken (one real shutter time where the sensor allows, a stack only beyond that; CAM-03).
- `family::app_version`: another installed app's version code (Plenty Connect keeps an app's drawn icon until it changes).

What an app changes (none of it needed to compile): add `has-hold` and `held` to rows with a hold menu; call `transfer::offer_from_connect(true)` if it answers From Plenty Connect; add `plenty_ui::timing` and the shared workflow's `timing` to be timed; give the shared Screens workflow an `inert` file if some rows rightly do nothing; take its one-colour launcher icon from the drafts at its next release.

## 0.34.0 (December 2026)

The trust and look release behind the UI round: one way to sync, join and show sync's state for every app; one permission at a time; and the family look's shared pieces. It breaks on purpose, so no app keeps the old way by accident. Every app moves to it together and is released as 0.23.0. Plan: Plenty Software's `20261220 Plenty Core 0.34.0 plan 1.0.0`, parts 0 to 3 and 6. Release note: `.github/release-note.md`.

**Coming in 0.34.1, not in 0.34.0:** the library upgrades (p256 0.14 and the rest), `deny.toml` and the advisory check (`cargo deny check advisories`), the checks track (the walker's layout check, the cut-off rows fix, Household in Core with its restore seed, pictures as workflow artifacts), the security and template track (seal functions returning errors, Android backup flags and per-app permission lists, the signing workflow template and `pins.sh`, the certificate store) and the faster checks (sharded and cached Screens). Apps take the shared workflows, `deny.toml` and the lint when they move to 0.34.1; it slots in under them without redoing their 0.34.0 work.

The ground work (Day 0):

- `talk-core-0331` taken in: voicemail through the phone's own number (`telecom`), and the screens walk going wide when Android turns a sideways screen back upright.
- `plenty.slint` split into piece files under `crates/plenty-ui/ui/pieces/` (theme, basics, bars, menus, feedback, forms, lists, join, settings, media, charts); `plenty.slint` re-exports every piece by name, so no app's import changes.
- One family list, `crates/plenty-model/family.toml` (32 apps): `plenty_model::family::FAMILY`, `SYNCING` and `NEEDS` are built from it, and `tools/family.py` writes the shell manifest's `<queries>` and `tools/family.json` (`--check` in Check fails on a hand edit; `--count` gives the README's app count).

Trust (sync, join and status):

- **One round** (`plenty_sync::round`): an app describes its data once as a `SyncApp` (collections, each with a kind; its source; its restore; its client; its folder) and every round (after joining, on the schedule, Sync now, Resync, on open) is `round::run`. It takes your things back first, sends, fetches, and applies each record by its kind: `Things` (one record per thing), `Single` (one record for the person; the server's copy wins on the first pull unless the app merges), `Merged` (a whole-list record merged by item id, never replaced whole: the bridge while Weather's places and Recipes' meal plan move to `Things`) and `Local` (never sent). A failed restore holds that collection's sends but never the pull.
- **One kept state** (`plenty_sync::state::SyncState`, `plenty-sync-state.json` in the app's folder) that the screen, the background job and the family door all read; "Syncing…" is believed only while a round really runs.
- `Client::call` refuses `/api/v1/sync`; `Engine::sync`, `sync_restoring` and `ready_to_push` are for tests only (the `testkit` feature). An in-memory server, `plenty_sync::fake`, for tests.
- **One schedule:** every 15 minutes by default, run by Core (`plenty_sync::schedule`, `plenty_shell::sync_job`, one repeat job `plenty.sync`). `sync_job::adopt` keeps a person's own choice and treats an old default (60 in Notes and Voice Recorder) as the new 15.
- **Honest status** (`plenty_ui::sync_status`: `line`, `problems`, `ok`, `fill_connect`): the last good sync, what's waiting and one problem at a time, in words. Sync now runs on its own thread.
- **Core's own door** (`plenty_sync::door::CoreDoor`, `plenty_shell::family::core_door`): every syncing app answers the family door the same way, with the door's `state`. Status keys are only ever added (`door-0.33.0.json` fixtures prove 0.22.0 apps still understand it). `client::app_reports` reads the server's `sync-report`.
- **One join runner** (`plenty_sync::join_runner`, `ShellJoin::new(phone, name, sync_app)`): the Getting, Got it and Join again? pages with the loading bar, then the first round. Join on an app that's already joined opens its Plenty Connect page.
- **Joining through another app** (donors): the Plenty Connect app first, then the freshest joined app, a bare `removed` answered plainly, and one tap to join again after being removed. `PlentyFamilyDoor` and `family::installed` find the family's apps on the phone.
- **Bring in a backup from Plenty Connect:** `Client::backups` and `fetch_backup`, with Bring in's lines and the admin sentence in the join words; `restore_checked` in `family.toml` decides when "everything of yours comes straight down" is promised.
- Leaving always works on the phone (`Client::leave_server` returns `Left { told }`); "can't reach" names the address tried, and says when it's the phone itself.

The look (`plenty-ui`):

- **Busy:** `PlentyBusy`, `LoadingBar`, `Spinner`, `Button.busy`, `TopBar.busy`, `plenty_ui::busy` and `busy_glue!` with `while_busy(work, then)`.
- **One menu:** `Menu`, centred with a blurred backdrop (or a dim) or anchored to the ⋮ tapped; `Backdrop`; `PlentyMenuHost` drawn by `PlentyWindow`; `plenty_ui::menu` and `menu_glue!` with `open_centred`, `open_sort`, `open_anchored` and `set_blur`. Cancel bottom right; a tap outside cancels. `PlentyMenu` and `GroupedMenu` now wrap `Menu` and are marked old (they go in 0.35.0).
- **The top bar by kind:** `TopBar.actions` of `TopAction` with a `BarKind` (search, refresh, filter, sort, own, ⋮, Settings), always drawn in that order; refresh shows a spinner while it checks; a filter that's on has a pill; `TopBar.more` opens an anchored menu (`action("more:<i>")`); `plenty_ui::topbar::arrange` folds a ⋮ holding one item. Icons put in as children still show for one release, marked old.
- **Spacing, tiles and lists:** `PlentyTheme`'s scale (`gap-small`, `gap-large`, `page-pad`, `icon`, `icon-box`, `foot`); `Icon`, `TileGrid` of `Tile`, `CardList`, `ListRow`; `Row`'s fixed icon column; ArrangeGrid's cards no longer touch; `plenty_ui::tiles`.
- **Search:** a 3px cursor in every Core text box; `SearchBar` on a darker pill with a 2px outline while focused and a × that clears and keeps the keyboard; `TopBar` keeps the search bar while it holds words, whatever `searchable` says; `Field`; `EmptyScreen.matches-nothing` with Clear search.
- **Pull to refresh:** `PullToRefresh`, a band in the bar's colour with its corners filled; off with No swiping (`PlentyTheme.no-swiping`); `CardList.at-top`.
- **Holding the page still:** `PlentyDrag`, `DragArea`, `PlentyScroll`; lists, forms, sliders, the colour wheel, a waveform's scrub and the maps hold the page while a drag holds. `Wheel` and `plenty_ui::wheel`. `PlentySlider` is fixed at the touch size.
- **Pictures:** `ZoomPicture.image-fit` (contain by default), `double-tap-zoom`, words on a picture (`WordBox`, `word-tapped`), a steadier pinch (`plenty_ui::picture::pinch_step`, `contained`).
- **Settings and setup:** the footer's logo in line; `share.svg` redrawn, `tools.svg` and `flash-photo.svg` centred, with an `icons_fit` test; `Button` never stretched past the touch size plus 16px unless its words need it; `FirstOpenButtons` from the top.
- **The server form:** `ServerForm` and `plenty_ui::server::check` and `tidy`, with the Standard's words (either address alone is enough).
- **People and calls** (plan 2.10; TALK-09 to TALK-11): `CallScreen` (one layout for ringing and on a call), `DialKey` (round, one size), `CallGrid` showing every key, and `PeopleRow` (a person's row with ListRow's spacing); the theme's `hang-up`, `on-hang-up` and `shadow` colours, so no piece types a red. `CallBar` sits under the top bar.

Permissions and the shell:

- **One permission at a time** (`plenty_shell::permission`): `Need`, `State`, a `route` for every need on every Android, `fix(phone, need, then)` at the point of use, `Needs::next`, plain words and the App info guide. `PlentyPick` asks for one, opens a switch's own page or a role; `PlentyPermissionWatch` brings the app back when it's allowed, or posts "Allowed. Back to <App>".
- `NeedCard` and `NeedsPage`; `NeedsYou` and `WarningCard` show one problem at a time.
- **Needed at setup, or at first use:** `setup_needs` and `first_use_needs` for every app in `family.toml` (`plenty_model::family::NEEDS`, `SetupNeeds` with Not now).
- Open with, and remember (`apps::choose`); Add to calendar (`plenty_ui::add_to_calendar`, `AddToCalendarSheet`, `calstore::add`); `location::fix_now`; map colours (`map::recolour`); lenses by camera id (`camera::lenses`, `open_lens`); `media::can_manage` and Android's trash, restore and delete requests.
- For Camera: `camera::white_balance` (Kelvin), `exposure_lock`, and `used` (the exposure, ISO and white balance a photo really used).

Docs and checks:

- README names all 21 crates and the family's app count; Check's `tools/docs_check.py` fails when the crate table, the app count or this file's top section disagree with the workspace.
- `docs/STATUS.md` rewritten for 0.34.0. The old copies of the Standard and the layout sheet are pointers to the current ones. `trial/` (the screen toolkit trial of Phase 0) is kept as the tag `archive/trial` and gone from the tree. Licence: GPL-3.0-or-later.

### Fixes before the release
- The screen reader reads each top-bar chip once, and reads Help's opened answer.
- `Phone::with` runs every call in its own JNI local frame, so long-running screens no longer leak local references.
- `androidx.media:media` is an `api` dependency of the shell, so apps that use media sessions build without adding it themselves.
- The sample app's licence is GPL-3.0-or-later.
- A sync round with nothing to restore no longer asks the server to restore an empty list; a first join says "Nothing to bring back yet".
- Spoken labels made of a title and a line join them with ". " only when both have words (FirstOpen's points and nine other pieces).
- The incoming-call notification no longer drops down over the app's own ringing screen (`telecom::call_screen_shown`).
- The screens walk turns the screen back and waits after returning from another app, before the next picture.

### What each app must do

Every app:

- Point the `plenty-core` submodule at `v0.34.0`, by exact commit id.
- **The top bar:** put the screen's icons in `TopBar.actions` by kind (`TopAction { kind: BarKind.sort, … }`); Core draws them in the family order. Answer `action(id)`; move ⋮ items into `more`.
- **Menus** (sweep C1): sort opens with `menu::open_sort` (centred, with ticks, in place of a `GroupedMenu` or a corner `PlentyMenu`); +, Share, add and filter menus with `open_centred`; only the top bar's ⋮ and a row's own ⋮ with `open_anchored`. Add `plenty_ui::menu_glue!(AppWindow);`. `PlentyMenu` and `GroupedMenu` still compile in 0.34.0, marked old.
- **Search** (sweep C4): drop the app's own rule that hides the search bar when its list looks empty (`searchable: !root.empty` and the like). Core keeps the bar while it holds words. A search that finds nothing shows `EmptyScreen { matches-nothing: true }` with Clear search. Raw `TextInput`s become `Field` or `TextBox`.
- **Lists and sizes:** `CardList`, `ListRow` and `TileGrid` where the app has lists or tiles; typed sizes move to `PlentyTheme`'s scale.
- **Busy:** long jobs go through `while_busy` (with `busy_glue!`), so the loading bar shows; pull to refresh is `PullToRefresh`.
- **Sliders:** `PlentySlider` now has a fixed height, and Slint can't take both `height` and `min-height` on one element: delete any `height` or `min-height` the app sets on a `PlentySlider`.
- **Permissions:** ask through `permission::fix(phone, need, then)` where the feature is used, show `NeedCard` for one that's missing, and delete the app's own permission strips. What's asked at setup and at first use is the app's row in Core's `family.toml`; a change goes to Core.

Every app that syncs:

- Implement `plenty_sync::round::SyncApp` (collections with their kinds, source, restore, client, folder; `before_push` and `after_pull` for app-only steps) and call `plenty_shell::sync_job::register` at start.
- In `plenty_shell::app_hooks!`, add `sync: <the function that makes the app's SyncApp from the phone>` and pass `door: plenty_shell::family::core_door`. The background job and the family door then reach the app's data without its screen.
- Delete the app's own round, sync job handler, direct `client.restore()`, own door, join thread, `hello`, first-sync job and "Got it" switching. `Engine::sync` and `sync_restoring` no longer exist outside tests (the `testkit` feature); the round does both.
- Join with `ShellJoin::new(phone, &w("app_name"), sync_app)`.
- Drop the app's own sync interval: the schedule is Core's (15 minutes by default). Move a kept choice across once with `sync_job::adopt(phone, old, old_default)`.
- Show the status with `plenty_ui::sync_status::line` (and `fill_connect` for Settings › Plenty Connect).

Talk: use `CallScreen`, `DialKey`, `CallGrid` and `PeopleRow`, and move `CallBar` below its `TopBar`. Other apps' own parts are listed per app in the 0.34.0 plan's part 9 and in the UI round's sweeps plan.

Phone apps (Talk, Phone, Messages):
- Call `plenty_shell::telecom::call_screen_shown(phone, true)` when your own call screen shows, and `false` when it closes, so the call notification stays quiet over it.
- `CallBar` no longer pads for the status bar: put it below your `TopBar`.

## 0.33.0 (18 December 2026)

One release for 0.32.0's alignment Core, Join Plenty Connect, and every piece the apps need for their 0.22.0 features (0.32.0 was never released on its own; its section below still says what it brought). Release note: the `v0.33.0` GitHub release (and `.github/release-note-0.33.0.md`, the apps' list).

The pieces for 0.22.0 (Declan, 18 Dec: "you want to add all features straight away"); each app's part is in the release note's "What each app must do":

- `plenty_shell::files::Pick::Images(most)`: several photos at once through Android's photo picker.
- Pick-for-result between Plenty apps (`Pick::Family`, `apps::answer`, `apps::can_answer`); a ring's sound handed to another app (`alarm::Ring::hand_over`, `HandOver::plenty_music`, `from_sound`, `ring::hand_over`), the alarm sound after 15 seconds if it hasn't started, a snooze pausing it: Plenty Clock waking you to Plenty Music.
- `camera::Mic`, `Mic::offered`, `camera::record_with`, `Event::VideoMicMissing`: the camera's microphone.
- `plenty_shell::smb` (and the shell's new `android-smb` library, smbj 0.13.0): one SMB 2 and 3 client for Files and Music.
- `widget::request_tile`, `TileAnswer`: asking Android to add the Quick Settings tile.
- `plenty_codes::draw::words_under`: a barcode picture's number printed under it.
- `apps::open`: another app by its package, its F-Droid or plentysoftware.org page when it isn't installed; every Plenty app and F-Droid in the shell's `<queries>`.
- `FormScreen` keeps the field being typed in and Save above the keyboard (`PlentyFieldFocus`).
- `ListDetail`, `ListPane`, `DetailPane` and `plenty_ui::list_detail`: two columns on a tablet or sideways.
- `plenty_sync::download`: a download that carries on where it stopped (country maps).
- `plenty_sync::people_photos`: the household's people photos from Plenty Connect.
- `nearby::send_text`, `nearby::receive_text`: words to a phone nearby, no server.
- `plenty_shell::privacy_round`: the privacy round in one call; `files::share_files` and `share_file` do Share privately and plain names themselves; `plenty_ui::shared::with_privacy` public.
- Your data's export lock in the age format (`privacy::with_export_lock`, `privacy_round::lock_exports`, `lock_file`).
- Dialogs: `SendOnceDialog` with one button, `TextBox` `takes-focus`, `ChoiceDialog` (one tap), `TagPicker`'s Enter, `SettingsPage` `tab`, the switcher's "<mode>. Change".
- `HelpScreen`, `plenty_ui::help`, `FeedbackScreen`, `feedback::Form`, `Do::Help`, `Do::Feedback`: the app's own Help page and Send feedback's form.
- `lockscreen::LockScreen`, `set_lock_screen`: lock-screen words for notifications.
- Talk's `talk-core`: the phone and texting roles from RoleManager, `notify::show_with_reply`, `telecom::act("silence")`, `telecom::fetch_voicemail`, `widget::opened_stream`.
- `SettingsPage` keeps each page's scroll place for Back; Back to the app's own colours answered by Core (`Tapped::Set(RESET_COLOURS)`).
- `PlentyPlaying` is androidx's `MediaBrowserServiceCompat`: Android Auto's typed search reaches the app (`Event::Find`).
- The sample's Settings › Sample checks › Core 0.33.0 pieces tries each one.
- **Apps change:** the compiler asks for `Do::Help` and `Do::Feedback` where an app matches `actions::Do`.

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

The screens check finds every problem in one run (Declan, 18 December 2026: each two-hour run found one fault, the walk ended there, and the next run found the next).

- `tools/screens.py` carries on after every problem and fails at the end with the full list (the exit is still non-zero for any problem; no check or skip changed). Each problem is printed to the job log as it's found (`PROBLEM: <screen>: <page> › <row>: what happened (picture NNN.png)`), and report.md's Problems lists them all, in the order found, written again after each one.
- When the walk loses its place (the app closed, went away, or came back somewhere else), the app is brought back (Back, its launcher activity, then stopped and opened again), the page being walked is opened again the way the walk went (Settings, then each row), that one row is skipped and the walk carries on (`RECOVERED:` in the log). Only an app that can't be brought back ends the walk, with that problem. A tab that closes the app no longer ends the tabs; no Settings button on the main screen is a problem, then the app is opened once more before the walk is given up; a mistake in the check itself is a problem, and the walk carries on from Settings. Every row opened is printed (`walk:`), so the log shows how far it got.
- Its self-test: Screens run by hand with `selftest` builds the sample with its `selftest` feature (two rows that open Android's settings and close the sample, one on Settings and one on a Recovery self-test page with a button with no words; never in a release) and runs `PLENTY_SCREENS_SELFTEST=1`, green only when the three planted problems are listed, the walk came back after both and walked every later row.
- **Apps change:** a household walk (Household: a walk, then a reinstall walk) runs the reinstall walk even when the first found problems, and fails at the end: the first walk's line ends `|| touch first-walk-problems` (the emulator runner runs each script line on its own, so a file, not a variable), the reinstall walk runs as before, and a last line `test ! -f first-walk-problems` fails the job. Each walk already carries on by itself.

## 0.32.0 (18 December 2026; never released on its own: it came out in 0.33.0)

The alignment Core: what the alignment round found broken or rough in more than one app. Every app moves to it from whichever Core it's on and is released as 0.22.0. Scope: the inbox's `20261218 Plenty Core 0.32.0 scope 1.1.0`.

- Other ways to sync: Sync with another device and Sync through a folder open their pages in Core itself (`Nav::tap`, `Tapped::Opened`); in seven apps they did nothing.
- Transfer between devices' buttons and What's stored come as one tap kind, `Tapped::Move(Move)` (Save, Share, Nearby, FromFile, Scan, WhatsStored), which the compiler asks every app to answer; `plenty_ui::transfer` says what each does and writes What's stored's words.
- `plenty_sync::Engine::sync_restoring` runs Plenty Connect's restore before every sync (your own things back after a reinstall); `plenty_store::StoreRestore::new(store, prefix, collections)` builds it for an app whose things are in `plenty-store`.
- `plenty_store::rekey` (records made before joining, the seven new apps' `rekey.rs` with its tests) and `Engine::ready_to_push`, which pulls first when the rekey is due, so nothing is sent before.
- `bin.json` keeps a thing's household share and puts it back (older files still read); `binfile::restore_items(&[Binned])` brings back an app's own bin list by the same rules.
- About ends with Privacy, after Credits. At large text: first open's buttons scroll with the words; bottom-bar labels keep a gap and fit their tab; a search box's hint stays inside the box.
- Going online says "Switch off any you don't want" only when a row has a switch; outlined pieces use `text-accent` (readable in dark); "N settings brought back." (no restart); `TextBox` has `accepted`.
- The screens check walks and pictures every bottom-bar tab, reports a walk that ends before Settings' last row or never opens Privacy and security or About, really turns sideways (checked from the pictures, falling back to a wide screen), runs in en-AU (`PLENTY_SCREENS_LOCALE`), and takes made-up content (`PLENTY_SCREENS_BEFORE`, opt-in; `PLENTY_SCREENS_FILES`); it closes an open keyboard before Back, carries on down a page after each page it opens (one more sweep from the top at the end), scrolls to a first open's button below the page's end before tapping it, taps a row again when the first tap only stopped the page's scroll, brings the app back to the front when a row opened another app or Android's own screen (a problem only when it can't), never walks the main screen's bottom-bar tabs as rows of a page (an app whose Settings is a tab), knows Plenty Core's own dialogs (No password, Protect it) and answers a password question with No password, and marks Android's one-time Viewing full screen notice as seen. Core's own Screens job has 180 minutes for the sample's whole walk (about two hours).
- `tools/slint.sh` fetches the pinned Slint (checked by SHA-256), adds the private keyboard and puts it in `slint/` beside the repository; Cargo files name it by a relative path.
- This file, `CHANGES.md`.
- **Apps change:** point the submodule at `v0.32.0`.
- **Apps change:** add `Tapped::Move(m)` to the Settings tap's `match` and make each of the six do something (Price Tracker's `crates/app/src/more.rs` does all six); the app's own `"open_phone"` and `"open_folder"` cases can go; an app with folder sync gives its page from `own(settings::FOLDER)`.
- **Apps change:** sync with `.sync_restoring(&plenty_store::StoreRestore::new(&store, &prefix, &COLLECTIONS))` in place of `.sync()`, and send `group` and `install` (`plenty_shell::phone`) in the app's info, so leaving and joining again keeps the same device.
- **Apps change:** Little Joey, Bookmarks, News, Code Scanner, Health, Find and Refuel delete `crates/logic/src/rekey.rs` and use `plenty_store::rekey` with `engine.ready_to_push(..)`.
- **Apps change:** Find drops the code that set a restored thing's share again.
- **Apps change:** in Build, Release and Screens, the Slint step becomes `bash plenty-core/tools/slint.sh`; `crates/app/Cargo.toml` names `path = "../../../slint/api/rs/slint"` and `slint-build = { path = "../../../slint/api/rs/build" }`; no `sed` on `Cargo.toml`.
- **Apps change:** the workspace's `license = "GPL-3.0-only"`.
- **Apps change:** the Screens check may report new problems (a walk that stops early, sideways pictures upright); fix them in the app, never by narrowing the check; give the job the time a whole walk needs. The emulator needs API 33 or later for the app's language.
- **Apps change:** photos only through `files::Pick::Image` (Budget, Camera, Notes, Plants, Recipes, Wallet, Files).

## 0.31.2 (17 December 2026)

Three fixes to the screens check (`tools/screens.py`).

- A choice of one (Petrol · Diesel · Electric) is put back as it was after the walk taps it, so a form's Save no longer keeps the walk's last choice (Refuel's Hatchback became a plug-in hybrid).
- After a Save changes a row's words, the walk finds the row again by its name (its words up to the first comma or full stop).
- Buttons that send a thing out of its list (Stop watching, Stop sharing, Stop following, Unsubscribe) are never tapped, like Delete and Remove (Price Tracker).
- "Save your changes?" is answered with Don't save (or an older app's Throw away), so the walk carries on (Health's About you).
- **Apps change:** nothing in their code; point the `plenty-core` submodule at `v0.31.2`.

## 0.31.1 (17 December 2026)

- A text box takes the focus and brings up the keyboard only on a real tap, never after a drag or scroll that started on it (`TapToType` around `TextBox`, the password boxes, `SearchBar`, `WriteYourOwn`, `FindBar`, `MarkdownEditor`). Found in Little Joey's Add a child.
- **Apps change:** nothing in their code; point the submodule at `v0.31.1`. Little Joey can drop its own workaround on Add a child's step 1 (the `SwipeGestureHandler` around that page's `ScrollView`, rust 6a3251c).

## 0.31.0 (17 December 2026)

The new apps' own Core branches come home, so every app builds on a released Core.

- Plenty Health's pieces: Health Connect (`hconnect`, Jetpack client, Android 9+), the phone's step counter (`steps`, `PlentySteps`), a tile that acts without opening the app, `plenty-nutrition` (the Australian food list, Open Food Facts), Format's Energy row (kJ or Cal).
- Plenty Code Scanner's pieces (`plenty-codes`: content, GS1, designed codes, label sheets, link checks, NDEF), `handoff` (Wi-Fi, contact, event screens), `files::beep`, NFC and Wi-Fi settings pages, the `code-scan` icon. Plenty Refuel's: the shared map (MapLibre, `PinMap`), `ChipsWithMore`, `NumbersUnitsRow`, `BandChart`, `plenty_sync::budget` (a call budget). Plenty Find's: `tracking`, `presence`, `maptiles` from Plenty Connect, `tel:`/`sms:` links that open the dial and messages screens only.
- Plenty News' pieces (`plenty_ui::things`, `fetch_answer`, `background::schedule_needing`, `plenty_links::pixels`, `ref_src`). Plenty Talk's: calls, screening and texts through the telecom service, the dialpad, picture messages, `PlentyMissed`, `remind::QUIET`, channels with their own sound, `emergency_info`, `plenty_sync::shared_contacts`. Plenty Price Tracker's: the shell's `webpage` (a page read out of sight or shown with one button, the connection), and `SwitchRow`'s spoken label.
- The recycle bin in backups, one shared way: `plenty_store::binfile` writes `bin.json` and restores into the bin with each thing's deletion day (never live; 30 days or older left out); `plenty_backup::everything` reads it (`BIN_FILE`, `bin_part`, `Opened::bin`).
- The screens check opens a form again after its Save closes it and walks the rest; if it can't, that's a problem in the report.
- **Apps change:** point the submodule at `v0.31.0`; a Screens workflow that fetches `tools/screens.py` from a fixed commit (`CORE_SCREENS`) points at `v0.31.0` too, or uses the submodule's copy.
- **Apps change:** apps on 0.29.0 or older, or on their own branch from it, also make 0.30.0's changes (below).
- **Apps change:** an app that kept the bin inside its own data file writes it with `plenty_backup::everything::bin_part(|| plenty_store::binfile::write(&store, COLLECTIONS, now).map_err(|e| e.to_string()))` and restores with `plenty_store::binfile::restore(&store, bytes, COLLECTIONS, now)` when `opened.bin()` has one; it keeps reading its own data file's bin for older backups.
- **Apps change:** Code Scanner uses Core's `plenty_crypto::container` instead of its own copy of the format. An app that builds `plenty_ui::region::Choices` field by field adds `energy` (or ends with `..Default::default()`); none does today.

## 0.30.1 (17 December 2026)

Two fixes for small phones at large text, found by Plenty Wallet's Looks check.

- The shared scrolling screens (Settings pages, `ChooserScreen`, the recycle bin, `ModePicker`, `ListPicker`) take the gesture bar's inset once, outside the `ScrollView`; the join screen and `ReceiptViewer` now leave room for it.
- Rows with a colour or an ⓘ in Settings, `NeedsYou`'s rows and `TickList`'s rows grow with their words instead of overlapping the next row.
- The screens check finishes the new apps' first opens (a last step named for the app, a form with Save, "Use … on this phone only"), never presses "Scan the QR code" on the emulator, joins variants with "+" (`small-phone+large-text`) and opens extra pages from `PLENTY_SCREENS_ALSO`.
- **Apps change:** nothing required. An app that draws its own scrolling screen takes the inset the same way: `padding-bottom: PlentyTheme.inset-bottom` on the screen's own layout, outside the `ScrollView`, never inside the scrolled content.

## 0.30.0 (17 December 2026)

The privacy round's shared pieces, the housekeeping fixes, and two fixes from Plenty Refuel's phone check.

- New crate `plenty-privacy`: Share privately (JPEG, PNG, WebP, PDF and office files cleaned before they leave), plain names, rough location, the age file lock, the clipboard timer, Keep for, What this app sent, Is this app genuine?. Plan: `docs/PRIVACY-ROUND.md`. Not yet checked on a phone.
- `plenty_sync::outside` (offline mode, a proxy or Tor for outside fetches, the sent recorder) and `plenty_sync::ways`; `privacy_guard` so a settings file can only turn privacy on. The shell: private notifications, hiding while recorded, tap protection, the private keyboard (`vendor/slint-private-keyboard.patch`), the app's signature, sensitive copies, the private Wi-Fi link and Bluetooth sending.
- Help's Plenty Software row now works in every app: Settings answers it with `Tapped::Open("https://plentysoftware.org")`.
- Music: a headphone or car button after Android has closed the app plays. The shell carries the R8 rule for zxing's ScanContract.
- A search box's keyboard closes on a tap elsewhere (the tap still acts); Your data and Transfer between devices mention a password or Plenty Connect details only when the app's file offers them (`settings::App.export`). The two-phones sync test no longer fails at random; the sample's Screens build builds as the apps do.
- **Apps change:** in the Settings tap match add `Tapped::Open(url) => phone.open_link(&url)` (the compiler asks); an app's own `"plenty_software"` case can go.
- **Apps change:** add `privacy: Default::default()` (or the app's privacy pieces) to each `plenty_ui::shared::Ctx { … }`; add `export: Default::default()` to any `settings::App { … }` built without `..Default::default()` (an app whose file has no password or no Plenty Connect details sets `export: Export { password, connect }`).
- **Apps change:** in each build workflow (Build, Release, Screens), after Slint is downloaded, run `plenty-core/tools/slint-private-keyboard.sh "$RUNNER_TEMP/slint"`.
- **Apps change:** only apps that turn on offline mode, a proxy or What this app sent call `plenty_sync::outside::set` and `set_recorder` at start. Optional: remove the app's own R8 `-dontwarn` for ScanContract.

## 0.29.0 (17 December 2026)

Plenty Bookmarks 0.1.0's pieces.

- New crate `plenty-links`: tracking keys taken out of addresses, match keys, page details, readable copies (`libreadability` with `ammonia`) and their Markdown, link checks with every hop checked, browser bookmarks (Netscape HTML and XBEL) both ways.
- Tags (`plenty_ui::tags`, `TagChips`, `TagPicker`), the reader (`ReaderView`, `ReaderPanel`), `ProgressRow`, folder icons and colours (`plenty_ui::folders`), `widget::opened_component`.
- Locked containers (`plenty_crypto::container`, `plenty_ui::locked`): folders sealed end to end with a password typed once per phone, then fingerprint, face or PIN.
- `bookmarks` in Core's collections; Plenty Bookmarks among the family's packages.
- Region: Australia's week starts on Monday in every app (a first day chosen in Format, or the phone's own, still wins).

## 0.28.0 (16 December 2026)

Little Joey 0.1.0's pieces.

- Log only sharing (`plenty_model::share::log_people`, `with_log`, `<person>=log`), without a new `Right`, so apps matching on `Right` are unchanged; the share sheet shows a Log only chip when the app gives it words.
- The family live channel (`plenty_sync::live`, a long poll on `/api/v1/live` with backoff; needs a server listing `live`).
- The shell's `listen` (`PlentyListen`, a quiet foreground service restarted after a reboot) and `nfc` (`PlentyNfc`, the app's own `plenty-<app>:` sticker links).
- `plenty_ui::theme::Overlay` and `apply_theme_over` (an app's look over the person's theme, 4.5:1 kept), `settings::make_it_yours_with`, `screen::dark_since`, `files::Pick::Image` (Android's photo picker).

## 0.27.0 (16 December 2026)

Plenty Camera 0.21.1's pieces.

- The live camera picture sits in a `SurfaceView` of its own, sized to the camera's real shape (fixes 0.24.0's squashed picture); sizes logged as `PlentyCamLayout`.
- Faster photos: the flash mode is set only when it changes (`camera::flash`), about 0.3 s a photo; Photo and Scan hold 24 to 30 frames a second in dim light; timings logged as `PlentyCamTime`.
- Four flash icons, and `files::click` for a photo just taken.
- Working notes taken out of the public repo; docs in neutral words.

## 0.26.0 (16 December 2026)

Plenty Calendar's pieces.

- plenty-ui's `calendar`: the month grid, week and day time grid with the line for now, the year of small months, the event card, the action bar with a raised +.
- The shell's `calstore` (Android's calendar store both ways, and an app's own read-only account), `contacts` (birthdays and anniversaries, read only), `calnotify` (each calendar's reminders on the chosen stream, Keep ringing, old channels tidied).
- Fixed: the time grid scrolls with `content-height` and `content-y` (the `viewport-*` names are deprecated). Print starts on A4 (Letter in the US and Canada).

## 0.25.0 (16 December 2026)

Plenty Files' pieces.

- The shell's `storage` (`PlentyStorage`): All files access, the storage places, telling the media index, Android's storage, default-app and clear-cache pages, opening, installing or sharing any file.
- plenty-pdf's `pages` feature (on lopdf): arrange, turn, extract and merge pages, each page's words, find, page ranges.
- WebDAV: plenty-sync lets ureq send PROPFIND, MKCOL, MOVE and COPY (Nextcloud, ownCloud).
- The shell's `reply` (`PlentyReply`), shared with Gallery (also in 0.22.0).

## 0.24.0 (16 December 2026)

Plenty Camera's pieces.

- The shell's own camera library (`android-camera`, CameraX 1.5.1): the live picture under a see-through Rust screen (`PlentyWindow.see-through`), photos and video, torch, zoom, focus, manual controls, Night and Portrait, faces, grey frames for codes. Known problem: the live picture was squashed on the Pixel 9a (fixed in 0.27.0).
- Flash always on, slow motion, time-lapse, RAW (DNG) beside the JPEG, HEIC from Android 9, a word when a video has no sound.
- New crate `plenty-codes` (rxing): QR codes and barcodes in a frame or picture, in pure Rust.
- The quick panel and the action card; `media::save` into Documents/ and Download/; Widget style shows only for apps with a home-screen widget; a long word in a `Row` breaks instead of widening the page.
- **Apps change:** only apps that use the camera add `include(":shell-camera")` (with its `projectDir` under `plenty-core/crates/plenty-shell/android-camera`) to `settings.gradle.kts`, `implementation(project(":shell-camera"))`, and `RECORD_AUDIO` if they film with sound (docs/SHELL.md).

## 0.23.0 (16 December 2026)

Plenty Music's pieces.

- New crate `plenty-player`: a queue on its own thread through AAudio, gapless (LAME, iTunSMPB, MP4 edit lists), crossfade never inside an album, equaliser, levelling, the sleep timer's fade, wake-up music.
- plenty-audio's `music` feature: Ogg Vorbis, ALAC, Matroska and WebM, AIFF, ID3v2, and songs read while they download (`growing`).
- The shell's `playing` (`PlentyPlaying`): Android's own media session and browser in one foreground service, Android Auto, audio focus, outputs, Plenty Clock's wake-up hooks. Named `playing` so it sits beside Gallery's `media`.
- `notify::show_progress`; plenty-ui's `MiniPlayer`, `SeekBar`, `PlayerControls`, `Pill`, `SliderRow`, `ArrangeRow`, `TilePalette`.
- Fixed: a speaker write that took frames is a success (ndk 0.9 reported it as an error and the speaker reopened again and again).

## 0.22.0 (16 December 2026)

Plenty Gallery's pieces.

- New crate `plenty-photo`: photo and video kinds, EXIF details, taking out where a JPEG was taken in place, turning by the orientation entry, an edited copy keeping the original's EXIF.
- `plenty_sync::parcels`: the sealed-parcel calls Gallery and Files share.
- The shell's `media` (`PlentyMedia`, `PlentyVideo`): the media index, thumbnails, decoding, saving (Pictures › Shared with me), free space, the wallpaper, Android's player, `video_info`, `frame`, `trim`.
- The shell's `reply` (`PlentyReply`): answering another app's request to choose, make or pick files. A widget can show a photo.

## 0.21.0 (16 December 2026)

Plenty Voice Recorder's pieces.

- New crate `plenty-audio`: WAV written as it goes and repaired after a crash, our own FLAC, MP3 (LAME), M4A and 3GP through the phone, trim and cut, 0.75× to 2× with the pitch kept, skip silence.
- New crate `plenty-transcribe`: whisper.cpp with FUTO's English models pinned by SHA-256, a queue on disk; builds for 64-bit and 32-bit ARM (`tools/android-bindgen.sh`).
- The shell's `audio` (`PlentyRecorder`, the recording service with Pause, Mark, Save) and `codec` (the phone's AAC and AMR-WB).
- plenty-ui's `Waveform`, `PlayerCard`, `RoundButton`, the bottom bar's action tab with a hold; a message button takes its own word; the shell's `open_write`.
- **Apps change:** an app that records adds the service `org.plentysoftware.shell.PlentyRecorder` (`foregroundServiceType="microphone"`) and its permissions to its manifest (docs/SHELL.md).

## 0.20.0 (15 December 2026)

Plenty Plants' pieces.

- New crate `plenty-ml`: picture models on the phone with rten, the model pinned by SHA-256, Pillow's resampling matched byte for byte.
- `chart::over_time` with `LineChart`; `plenty_pdf::sheet` (pages laid out by hand, a label grid); the shell's `sensor` (`PlentySensor`, the light sensor).
- `ModePicker` tiles take a second line (`PickerTile.detail`) and a row under the grid.
- **Apps change:** an app that builds `PickerTile` adds `detail: "".into()` (Calculator, when it moves up).

## 0.19.1 (15 December 2026)

- About shows App version and, under it, Core version (tap either to copy); Send feedback's details include the Core version.
- **Apps change:** nothing; picked up at the next update.

## 0.19.0 (15 December 2026)

Plenty Recipes' pieces.

- New crate `plenty-web`: web pages read safely (JSON-LD, meta tags, microdata, words, the character set), every redirect checked so nothing reaches the person's own network.
- The shell's `job` (`PlentyJob`): a long job with a progress notification and Stop, as a foreground service; finishing straight after the last progress no longer makes Android close the app.
- `screen::volume_keys` and `take_volume_key`; `PlentyMenu` `at-action` (the + with a menu above it); eleven icons.
- **Apps change:** an app that runs a long job adds `PlentyJob` (special use, with its reason) to its manifest (docs/SHELL.md).

## 0.18.0 (15 December 2026)

Plenty Notes' pieces.

- `plenty_ui::markdown`: the editor with 13 formatting tools, the formatted view (tap a box to tick it: `markdown::tick`), Find; `FormatRow`, `MarkdownEditor`, `MarkdownView`, `FindBar`, `GroupedMenu`.
- `plenty_crypto::notelock`: locked notes exactly as Notes 0.20.4 wrote them.
- `plenty_store::tree` and the shell's `DocTree` (a picked folder, `can_write`); the shell's `print` (`PlentyPrint`); `plenty_pdf::document` (a note on A4).
- `screen::listen_off`, `off_count`, `widget::opened_subject`, `widget::done_setting_up`, `search-focus`.
- Fixed for every app with a `help_page`: Help opens the app's help page (it opened a page that doesn't exist).

## 0.17.0 (15 December 2026)

Plenty Budget's pieces.

- New crate `plenty-ocr`: text in pictures with ocrs, models fetched by `tools/ocr-models.sh` and pinned by SHA-256 (CC BY-SA 4.0, credited as their author asks).
- First open's setup steps (`StepScreen`, `RadioCard`, `TickList`, `WriteYourOwn`); `FirstOpen`'s `whole-icon` for a full-colour icon.
- `PeriodSwitcher`, `DonutChart`, `BarRows`, `ProgressBar` (also in widgets), the chart palette at 3:1, `SwatchPicker`, `settings::make::time`; icons account, goal, export.
- `plenty_backup::csv` (the formula guard, Standard §4.4), the shell's `files::asset`, `PlentyWindow::take-back-focus()`; a settings row with a wrapped line no longer overlaps the next.

## 0.16.1 (15 December 2026)

- Fix: two shared words were missing, "Back" (for screen readers) and "Allow notifications"; apps showed the word's name instead.

## 0.16.0 (15 December 2026)

Plenty Warranty's pieces, and the receipt pieces Plenty Budget shares.

- plenty-ui's `scan` (edges found, corners dragged, turned, straightened, cleaned), `receipts`, `ReceiptTile`, `ReceiptGrid`, `ReceiptViewer`, `ScanScreen`; GIF pictures; twelve icons.
- New crate `plenty-pdf` (scans as one PDF, lists on A4); plenty-store's `keep_file`, `thumb`, `tidy_files`.
- The shell's `Pick::Photo`, `Pick::OpenMany`, `share_files`, `open_file`; plenty-sync's `fetch_hop` and `host_of`.
- `FormScreen`'s `ask-saves` ("Save your changes?"). Fixes: rows with a line under them respond to a tap again, a settings page opens at its top, a one-line `TextBox` never widens a form.
- `PlentyActivity` keeps a new intent handed to the open screen and notes it for Rust (`widget::took_new_intent`), so something shared to an open app isn't lost.
- **Apps change:** to get that, an app names `PlentyActivity` in its manifest in place of `android.app.NativeActivity` (an `activity-alias` keeps the old name) and reads `widget::took_new_intent` (docs/SHELL.md).

## 0.15.0 (15 December 2026)

Plenty Wallet's pieces.

- The shell: any barcode with its format (`Pick::Barcode`, `scan`), PDF pages as pictures (`pdf`, `PlentyPdf`), `biometric::unlock`, `screen::secure_while`, `remind::Button::opens`, `shortcut` (badges, pinning), `calendar::add_with_chooser`, `inbound::handed`.
- plenty-ui's `picture` (PNG, JPEG, WebP with the image crate, upright, made smaller), `ChooserScreen`, `Selection::spoken`; plenty-sync's `files::sha256_file`.
- **Apps change:** an app using biometric unlock declares `USE_BIOMETRIC` (as the sample does; docs/SHELL.md lists the manifest lines).

## 0.14.0 (15 December 2026)

Plenty Weather's pieces.

- Charts with spoken summaries (`LineBarChart`, `RangeBar`, `Meter`, `ColumnBars`), `ZoomPicture` and `Timeline`, `MapPicker` on OpenStreetMap tiles, `ListPicker`, `TopBar`'s own lines and dots, `warning::Level`.
- The shell: rough location (`location`), `notify::show_at`, Do Not Disturb access (`policy_access`, `through_dnd`), `widget::request_pin`, `Backdrop`, `opened_text`, `secret::keep`/`get`, `background::cancel`.
- plenty-sync: `socket` (IPv6 and IPv4 raced), `fetch_limited`, `fetch_step`, `tiles`.
- **Apps change:** `table::Cell` gains `Null`; an app matching every `Cell` adds an arm (none does).

## 0.13.0 (15 December 2026)

Plenty To Do's pieces.

- plenty-ui's `ArrangeGrid`, `ChoiceCard`/`ChoiceScreen`, `FormScreen` (Save pinned, "Throw away your changes?"), `tabs` (a bottom-bar tab that comes and goes).
- The shell's `remind` (`PlentyReminder`), list widgets (`WidgetRow`, `PlentyWidgetRows`, `PlentyWidgetTap`, `PlentyWidgetSetup`), `table` (`PlentyTable`, the today door); `app_hooks!` gains optional `reminder` and `table`.
- `PlentyOpen`, `widget::opened_action` and `SETTINGS_ACTION`: an entry Android starts by name opens the app afresh at its place.
- **Apps change:** an app with Android's app-settings entry or a join link declares a one-line stub under the old name with `Theme.NoDisplay` and the meta-data `org.plentysoftware.open_place` (docs/SHELL.md).

## 0.12.0 (14 December 2026)

Plenty Clock's pieces.

- The shell's `alarm`, `ring`, `device`, `speech`, `sound`, `calendar`, `screen`, more of `notify` (quiet notices, `Notice`, beeps), `widget::refresh`, `provider_of`. Alarms re-set after a restart before the first unlock, ring through Do Not Disturb, never silent.
- plenty-ui's top-bar group chips, pinned lines, group label, warning card, two-way choice, day circles, slider, keypad, tonal buttons, time and date pickers, Always on, Permissions reasons.
- Other ways to sync for any app (`plenty_sync::phone::runner` and `keep`, `PlentyNsd`), compatible with the Kotlin apps; `phone::first_day` (Monday in Australia); `PlentyActivity` (volume keys while ringing go to the app).
- Fixed: quiet notices no longer call `setSilent` (it failed on Android 16); a takeover keeps "Follow phone" for an app that never chose a theme.
- **Apps change:** call `Phone::kept(&app)` at the top of `android_main`, every time it runs, instead of keeping the phone in the app's own `OnceLock` (Calculator and Plenty Connect at their next update).
- **Apps change:** an app opts in to alarms, ringing, speech, calendar and the screen saver by declaring them in its own manifest (docs/SHELL.md).

## 0.11.1 (14 December 2026)

- A Plenty Software row at the bottom of Help and About in every app's Settings, opening plentysoftware.org, with the logo in its own colours (`icons::OWN_COLOURS`).

## 0.11.0 (14 December 2026)

The family look and shared Settings of the Plenty Software Standard 3.1.0 and the layout sheet 2.1.0.

- The look: the lighter tab pill and action tabs, white chips on the bar, grey section labels, an icon on every header card, accent text at 4.5:1.
- Settings: backups keep 7 a day or 4 a week (or the person's choice), no size limit on servers with `backup-any-size`; screenshots off with the one-time question; Going online; the bin's switch and Export; money's thousands marks; Stays on this phone; the household note; "device" in pairing.
- First open as one screen with Join Plenty Connect; Use Plenty Connect? lists what the app syncs.
- Pieces for Plenty Connect's redesign (off by default): `TopBar` subtitle, `NumbersRow`, `NeedsYou`, `BigChoices`, `Row::Page`'s summary, `Row`'s initial and own-colour icon, the shell's `family::open_app`, `app_label`, `app_icon`, `opened_link`, `plenty_sync::identity`, `client::take_over`.
- AccessKit's clickable fix for Voice Access and Switch Access (`vendor/accesskit_android-0.9.1`).
- **Apps change:** add the `[patch.crates-io]` line for `vendor/accesskit_android-0.9.1`.

## 0.1.0 to 0.10.3 (13 December 2026): the first builds

There is no 0.9.0 tag: 0.9.0 was folded into 0.10.0.

- **0.1.0:** `plenty-model` (collections, ids, shares, limits), `plenty-crypto` (the encrypted link, signing, sealed formats), `plenty-protocol` (problems in plain words), test vectors from the Node server and Kotlin code.
- **0.2.0:** the engine: `plenty-store` (records, the 30-day bin, files by hash), `plenty-sync` (joining, signed and encrypted sync, files in pieces, restore, phone to phone, folder sync), `plenty-backup` (Export everything, scheduled backups), and the `plenty-check` test program.
- **0.3.0:** `plenty-ui` on Slint (the theme, region formats, the shared words, the basic pieces), the phone's key in Android's Keystore (`plenty-shell`), Move over Wi-Fi.
- **0.4.0:** the shared Settings pages and search, first open, the recycle bin, with today's words.
- **0.5.0:** the join screen, the Move page with QR codes, the colour picker and preview, Permissions, Other ways to sync.
- **0.6.0:** pairing, background work (`PlentyWorker`), notifications, permissions, file and folder pickers, QR scanning, the family door.
- **0.7.0:** Back, notification buttons, sharing files, Send once, the share sheet, Add to calendar, join and pair once for the whole phone, safer imports, contact cards, `app_hooks!`.
- **0.8.0:** the ⋮ menu, date and time pickers, the crash note, Send feedback, the screens check (`tools/screens.py`), protocol vectors.
- **0.10.0 (with 0.9.0):** Make it yours as the Standard says, row icons, clearer words, the bin as a Settings page, Switch to, tool screens, widgets, the tile and shortcuts, the takeover reader, the shared Settings controller (`shared::Shared`, `shared::Nav`, `slint_glue!`), the six-screen check.
- **0.10.1:** long lists in a dialog scroll, currency signs and names, an app's own https fetch (`http::fetch`), an app's own row icons.
- **0.10.2:** Android 8.0 and newer, the shared Settings actions, Hide from screenshots, `colour_glue!`.
- **0.10.3:** App lock (PIN, pattern, fingerprint; `lock_glue!`), backups with the backup password, passwords typed twice, locked files, `SelectBar`, dialogs above the keyboard, the phone's region for Format. Plenty Calculator 0.21.0 was built on it.
