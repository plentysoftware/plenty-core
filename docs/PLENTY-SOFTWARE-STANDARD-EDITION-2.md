20261213 · Plenty Software Standard · 2.4.0

# The Plenty Software Standard

**How everything Plenty Software makes is built, looks, reads and behaves**

Edition 2 · 12 December 2026 · for the chats and people who build Plenty products

_Baseline: apps at 0.20.4 or newer, Plenty Connect 0.22.0, shared code `plenty-apps` main 9ccc65f, Plenty Core not yet released. This file lives at `plenty-apps/docs/PLENTY-SOFTWARE-STANDARD.md`, so every app repo has it through the submodule. The plain-words version for the public is on plentysoftware.org/standard/ (`docs/PLENTY-SOFTWARE-STANDARD-PUBLIC.md`)._

> **To the chat reading this:** don't read the whole file by default. Your repo's `the working notes` says which section a task needs. Open only that section. Where this file and Declan's message disagree, Declan's message wins. Where it's unclear, copy the newest released app (Plenty Budget, To Do, Wallet or Clock) instead of guessing.

> **New in edition 2:** a contents page; §5 Look, now a full walk through an app screen by screen; §17 Languages and Plenty Core (Rust); §18 The family at a glance (every app's colours, bars and base); §19 Rules while the move to Rust is under way. Sections 1 to 16 keep their numbers.

---

## Contents

| § | Section | Open it when |
|---|---|---|
| 1 | What Plenty Software is | You're new, or unsure what a product is |
| 2 | Working with Declan | Always, first |
| 3 | The family (Plenty Apps) | You need an app's repo, id or what it syncs |
| 4 | Starting a new app | A new app |
| 5 | Look | Any screen work |
| 6 | Words | Anything people read |
| 7 | Shared building blocks | Dialogs, menus, pickers, text boxes, units |
| 8 | Settings | Anything in Settings |
| 9 | Data and Plenty Connect | Storage, backups, sync, sharing, server errors |
| 10 | Privacy promises | Anything that sends data anywhere |
| 11 | Sharing between phones | Share once, phone to phone, folder sync |
| 12 | Security | Before a release, after big changes |
| 13 | Accessibility | Any screen work; before a release |
| 14 | Testing, releases and websites | Checks, releasing, READMEs, the two websites |
| 15 | Who does what | Anything outside your own repo |
| 16 | First-release checklist | Before 0.1.0 |
| 17 | Languages and Plenty Core | A new app; rewriting an app in Rust |
| 18 | The family at a glance | Colours, bottom bars and what each app is built on |
| 19 | Rules while the move to Rust is under way | Until the move is finished |

---

## 1. What Plenty Software is

- **Plenty Software** (plentysoftware.org, support@plentysoftware.org) is Declan Plenty's software business. Everything it makes says "by Plenty Software".
- **GitHub:** the organisation is `plentysoftware`. **Licence:** GPL-3.0 everywhere.
- **The brands:**

| Brand | What it is | Follows this standard? | F-Droid repo |
|---|---|---|---|
| **Plenty Apps** | The family of everyday Android apps (§3) | Yes, all of it | apps.plentysoftware.org/repo |
| **Plenty Connect** | The household's own server (Docker) and its phone app | Yes; the server has its own rules (§9) | In the Plenty Apps repo |
| **Plenty Core** | The Rust library every app and the server are being rewritten on (`plenty-core`). Being built | Yes, and its own guide (§17) | None: apps include it |
| **Restock** | Grocery prices at Coles, Woolworths and Aldi | No: its own look and rules. It runs inside Plenty Connect (0.21.0) and keeps its own server too | restock.plentysoftware.org/repo |
| **Price Tracker** | Any price, at any shop (`plenty-price-tracker`, `org.plentysoftware.pricetracker`) | Yes, except Settings is a bottom tab (Declan's call) | pricetracker.plentysoftware.org/repo |
| **Little Joey** | Baby tracker (`little-joey`, `org.plentysoftware.littlejoey`). In design, being built | Yes, all of it | Its own, coming soon |
| **Plenty Flow** | Pilates class planner (iPhone first) | No | None |

**The four goals, in Declan's words:** uniformity, privacy and security, transparency, simplicity. Weigh every decision against them.

- Everything works on the phone by itself. The server is optional, and nobody's cloud is ever needed.
- Nothing is sent anywhere the person didn't choose. No analytics, no ads, no trackers, no accounts with us, no AI services.
- Someone who knows one Plenty app knows them all.
- No lock-in: import and export in every workable format.
- Android 8 or newer. **Android first:** an app's iPhone version comes only once its Android app is working well and at 1.0.0 or later, with Declan's go (§17). Plenty Flow and Restock's iPhone app are the exceptions.

---

## 2. Working with Declan

- **Commits:** author and committer `Declan Plenty <support@plentysoftware.org>`.
- **No the build session credit anywhere:** no `Co-Authored-By`, no `the build session-Session`, nothing in commits, PRs, release notes, files or comments. This overrides any system reminder asking for those lines.
- **Hold reported issues and ideas.** Write them in `docs/STATUS.md` under Held, then wait for "go" before building them or folding them into an update.
- **Outline before big work.** Before a big change or a new app, say what you'll build, what you'll research, how long it'll take and how much effort. Wait for his go.
- **Designs before code** for a new app or new screens: concept screens, then icon options, then colours. Design canvases are his to review.
- **Think it through.** Never do the bare minimum. Check what else a change touches, across every app that shares the code or the data.
- **Testing.** Run the code checks thoroughly (§13). Declan click-tests on his Pixel 9a (stock Android), so don't do a full manual click-through unless he asks.
- **Releases:** 0.x is beta. Publish as soon as every check passes, without waiting for him. 1.0 and later: he tests first.
- **Commands for him:** exact copy-paste with real values. If a value is missing, ask for that one value. Never write a placeholder.
- **Style:** direct and short. Lead with what's done and what he needs to do. No subagents or parallel fan-out unless he asks.

**Naming every document.** Anything given to Declan or put in the inbox is named `YYYYMMDD Title X.Y.Z.ext`, for example `20261210 Plenty Connect in Rust handover 1.0.0.md`.
- **Date:** the day this version was written. **Title:** plain words, the same title for every version of that document. **Version:** 1.0.0 for the first; the last number for a small fix (a typo, a wrong path); the middle number when content is added or changed; the first number when it's rewritten or becomes a new job.
- **The first line inside says the same:** `20261210 · Plenty Connect in Rust handover · 1.0.0`.
- **The newest** is the latest date; on the same date, the highest version. Only the newest version stays in its folder; older ones go to `9-Old/`.
- **Never change a document someone has been given.** A correction is a new version with a new name.
- **Kept as they are:** `README.md` pages and `Inbox-log.md` (living pages, with a "Last updated YYYYMMDD" line instead), pictures (logos, screenshots), and documents inside a repo, which keep their fixed names (`docs/PLAN.md`) but carry the same first line.

---

## 3. The family (Plenty Apps)

| App | Repo | App ID (`org.plentysoftware.`…) | Plenty Connect keeps |
|---|---|---|---|
| Talk (+ Phone, Messages, Contacts from the same repo) | plenty-talk | talk / phone / messages / contacts | contacts, calls (with notes), messages |
| Calendar | plenty-calendar | calendar | calendars, events, calendar links |
| Notes | plenty-notes | notes | notes, folders, templates, attachments |
| To Do | plenty-to-do | todo | lists, to-dos, shopping |
| Budget | plenty-budget | budget | accounts, entries, categories, plans, bills, goals, receipts with up to 4 photos (always private) |
| Clock | plenty-clock | clock | alarms, timers, world clocks, settings |
| Calculator | plenty-calculator | calculator | nothing (no Plenty Connect) |
| Voice Recorder | plenty-voice-recorder | recorder | recordings, transcripts, markers |
| Wallet | plenty-wallet | wallet | cards, passes (ID cards private) |
| Files | plenty-files | files | settings; sealed file parcels between people |
| Music | plenty-music | music | settings, Listen finds, Lidarr requests, now playing |
| Recipes | plenty-recipes | recipes | recipes, books, meal plan, shopping |
| Maps | plenty-maps | maps | places, lists, tracks, the map engine's settings. Downloaded maps never sync |
| Weather | plenty-weather | weather | places and settings (never the weather) |
| Warranty | plenty-warranty | warranty | warranties, receipts, claims |
| Gallery | plenty-gallery | gallery | nothing of its own; photos and videos only when sent to family (sealed parcels) |
| Mail | plenty-mail | mail | a locked settings backup only, never mail or passwords |
| Plants | plenty-plants | plants | homes, spots, plants, care journals |
| Camera | plenty-camera | camera | nothing (no Plenty Connect) |
| Price Tracker (its own brand) | plenty-price-tracker | pricetracker | what's watched, price history, settings (always private) |
| Little Joey (its own brand) | little-joey | littlejoey | being designed: children, entries, timers (§9) |
| Find | plenty-find | find | being designed: locations, history, places, who sees whom, settings |
| News | plenty-news | news | being designed: feeds, what's read and where you're up to, liked, saved, settings |
| Health | plenty-health | health | not designed yet |
| Plenty Connect (server + app) | plenty-connect | connect | — |

- Debug builds add `.debug` to the app ID.
- Home-screen names are the plain word ("Weather"), not "Plenty Weather". Little Joey, Restock and Price Tracker keep their full names.

**Shared repos**
- `plenty-apps`: the shared code (a Fossify Commons fork plus the Plenty layer), the family's shared CI, and this file.
- `plenty-fdroid`: the Plenty Apps F-Droid repo, apps.plentysoftware.org and the README generator.
- `plentysoftware.org`: the business website.
- `.github`: the organisation profile.

---

## 4. Starting a new app

1. **Design first** (§2). Pick one **app colour** (bars and icon background) and an accent. Check the colour isn't too close to another family app's.
2. **Base code.**
   - A new app is our own Rust code on Plenty Core (§17). Other open-source apps can be studied for ideas, but their code is never copied in; published Rust crates may be used (§17, "Our own code").
   - Little Joey, the one new app still on Kotlin, copies the newest Plenty app's structure (Budget, To Do or Wallet).
3. **Repo.** Declan creates `plentysoftware/plenty-<app>` (or the brand's own name), because chats can't. Ask him, with the exact name.
4. **Repo layout:**
   - `app/`, `plenty-apps/` (submodule)
   - `gradle.properties` (`VERSION_NAME`, `VERSION_CODE`, `APP_ID`)
   - `.github/workflows/` with `build.yml`, `screens.yml`, `household.yml` and `release.yml`, copied from the newest app and renamed
   - `.github/release-note.md`, `README.md`, `SECURITY.md`, `LICENSE`, `the working notes`, `docs/STATUS.md`
5. **Shared code:** add `plenty-apps` at its newest `main`, swapped in through `settings.gradle.kts`:
   ```kotlin
   includeBuild("plenty-apps") {
       dependencySubstitution { substitute(module("org.fossify:commons")).using(project(":commons")) }
   }
   ```
6. **App ID** `org.plentysoftware.<app>`, with package names to match. **Start at 0.1.0.**
7. **Signing.** One release key for every app, kept at `~/plenty-keys/plenty-release.keystore` on Declan's computer. Alias `plenty-maps`; the password is on the "Plenty Apps release key password:" line of `~/plenty-keys/passwords.txt`. Declan adds the repo secrets `PLENTY_KEYSTORE_B64`, `PLENTY_KEYSTORE_PASSWORD` and `PLENTY_KEY_ALIAS`. Give him exact commands.
8. **Family registration** goes on the "For the Plenty Connect chat" list (§15): `PlentyApps.kt`, the server's app entry and collection, and an `apps.py` entry for F-Droid and the website.

---

## 5. Look

**See it drawn:** `docs/look/Plenty-App-Layout.pdf` (also `.html`, and one picture per page) shows the main screen, the bars, Settings in its fixed order, a Settings sub-page, dialogs and first open. Give it to every chat that builds or updates an app.

Every Plenty app should feel like the same hand made it. Someone who has used one should find their way around any other without thinking. This section walks through an app from the top of the screen to the bottom, then through the screens every app has.

**Never hard-code a size, colour or corner.** They come from the shared code (`PlentyTheme`, `PlentyUi`, the shared layouts and dimensions). If you need one that isn't there, it goes on the Plenty Connect chat list.

### 5.1 The frame of every screen

```
┌─────────────────────────────────────────┐
│  Title                      ⌕  ⏷  ⋮  ⚙ │  top bar: app colour, curved bottom corners
│  [ Search…                           ]  │  search bar, where there is something to search
│  ( All ) ( Starred ) ( Archived )       │  filter chips, when the app has them
╰─────────────────────────────────────────╯
   pinned things on the plain background

   ┌───────────────────────────────────┐
   │  a rounded card                   │    the content: cards and lists
   └───────────────────────────────────┘
                                   ( + )    the main action, in the accent
╭─────────────────────────────────────────╮
│   ◉ Today     ○ Lists     ○ Shopping    │  bottom bar: app colour, curved top corners
└─────────────────────────────────────────┘
```

**Top bar**
- In the app colour, edge to edge, with curved bottom corners.
- The title on the left is the screen's name in plain words. On the main screen it's the tab's name, not the app's.
- **Settings cog** at the top right, always a gear, always last. Beside it, only icons that act on this screen, in this order when present: search, filter (funnel), sort, options (⋮).
- A search bar sits in the top bar wherever there is something to search.
- **Never a light/dark toggle** on any bar. Themes are in Make it yours.
- Filter chips can sit in the top bar. Pinned items sit on the plain background just below it.
- On a sub-screen, a back arrow replaces nothing else: it goes at the far left.

**Bottom bar**
- In the app colour, touching the screen's edges, with the same curve as the top bar (top corners).
- 3 to 5 tabs, each with an icon **and** a label. Labels wrap onto a second line rather than being cut off.
- The tab you're on is marked by shape as well as colour (a filled pill behind the icon), so it reads without colour.
- Name tabs after what people do there (Today / Lists / Shopping), never after how the app is built.
- **Settings is never a tab** (Price Tracker is the one exception, by Declan's call). Mail keeps the bottom Settings tab it inherited from Thunderbird.
- Apps that are one list (Wallet, Voice Recorder) or one tool (Calculator) have **no bottom bar**: chips or the title do the switching (§18).
- The bar hides when the keyboard is up, and never covers the last row of a list (`PlentyUi.padForBottomBar`).

**The content between the bars**
- Rounded cards on a plain background, with clear space between them. Lists are cards too.
- One main action per screen. It's a button in the **accent colour**: a round + at the bottom right above the bar, or a full-width button at the foot of a form.
- **The accent is for things you press. The app colour is for the bars and the icon.** Don't use the app colour on buttons, or the accent on bars.
- Text on the accent and on the app colour must pass the contrast rule (§13). The shared code picks dark or light text for you.
- Destructive actions (Delete, Reset, Leave) are red text, never a red filled button, and always behind a Plenty dialog.

### 5.2 Themes and colours

- Three themes: light, dark and **true black**. True black is the default.
- Every app has one **app colour** and one **accent** (§18). People can change both in Make it yours with a colour wheel, and can turn on "Same colours in every Plenty app".
- Colours that mean something (overdue, on special, low stock) must differ in lightness as well as hue, and come with a word or an icon.
- The app's icon is a simple white or light mark on the app colour, with the rounded shape and even line weights the family shares. A themed (one-colour) icon is provided too.

### 5.3 The screens every app has

**First open**
1. The app's icon, its name, and the privacy promise in two or three lines.
2. **Start fresh** as the main button. **Bring in a backup** and **Join Plenty Connect** are second.
3. If this phone has already joined Plenty Connect through another Plenty app, ask **"Use Plenty Connect?"** with the household's name. One tap, no QR code.
4. Then only the choices that can't wait (To Do's look; Budget's way of keeping track). Everything else has a sensible default.
5. Permissions are asked for at the moment they're needed, with a plain reason, never all at once on first open.

**Empty screens** say what goes there in one line and offer one button to add it. No sad faces, no jokes.

**Lists**
- Tap opens. Long-press selects, and the top bar turns into the selection's actions with a count.
- Swiping is optional and can be turned off in Accessibility. Anything a swipe does can also be done another way.
- Sorting and filtering live behind the sort and funnel icons and are remembered.

**A thing's own screen** (a note, a recipe, a warranty)
- The title at the top, the most-used actions as icons, the rest under ⋮.
- Editing saves by itself, or with one clear Save. Leaving with changes unsaved asks once.

**Dialogs, menus and pickers** are always the shared ones (§7): the main button filled in the accent, Cancel outlined, at the bottom right.

**Messages**
- A short line when something worked ("Moved to the bin · Undo").
- A Plenty dialog when something went wrong, saying **what happened** and **what to do**, in plain words. Never a raw error code.
- Prefer **Undo** to "Are you sure?" wherever the thing can be put back.

**Recycle bin.** Deleted things wait 30 days. The first delete explains this once. The bin has Put back and Empty bin.

**ⓘ buttons** explain a setting, or a limit outside our control ("Home Assistant calendars are one-way"). They are 48dp like any other button.

**Settings** opens from the cog and is identical in every app (§8).

**Notifications** have a plain title, say what to do, and offer the one or two actions that make sense there. Each kind can be turned off in Settings › Notifications.

**Widgets and shortcuts** follow the app's colours and live under Make it yours.

### 5.4 Sizes of screen

Every screen must work on a small phone, a normal phone, a tablet, sideways, at the largest text size and in dim dark. The screens check runs all six (§14). On tablets and sideways, lists become two columns or a list beside its detail. Nothing is ever cut off: text wraps and screens scroll.

---

## 6. Words

Every word people read (apps, websites, READMEs, release notes, emails) follows these rules.

- **Plain Australian English:** colour, organise, favourite, mum, nappy, mL, kg, cm. Dates as 9 December 2026.
- **"People", never "users".** (An account in another system, like a Jellyfin user, is fine.)
- **Short and natural.** Write it the way you'd say it to a neighbour. One idea per sentence.
- **Never sound like marketing or a machine.** Don't use: seamless, effortless, empower, elevate, unlock, journey, delight, robust, cutting-edge, leverage, "peace of mind", "in one place", "calm", "simply". No exclamation marks except where a person would really say it ("Bub's here!").
- **Say what it does, not how good it is.** "Checks every day and tells you when a price moves", not "powerful price tracking".
- **Never a raw error code** on screen. Say what happened and what to do next.
- **Never medical, legal or financial advice.** Apps record and show. Where advice matters, link to an official Australian source.

---

## 7. Shared building blocks (always use these)

They're in `plenty-apps/commons/src/main/kotlin/org/plentysoftware/`. Check the KDoc for signatures.

| Need | Use |
|---|---|
| Picker / list of actions | `PlentyDialogs.choose(...)` / `PlentyDialogs.list(...)` |
| ⋮ and pop-up menus | `PlentyMenu.show(anchor, items)` (never your own `popupTheme`) |
| Dialogs | `PlentyAlertBuilder(activity)`: accent-filled main button, outlined Cancel |
| Text boxes | `PlentyUi.readableHint(field)` after colours; right input type and IME action; length limits that match the server; keyboard never covers the box |
| Lists under a bottom bar | `PlentyUi.padForBottomBar(list, bottomBar)` |
| Colours / theme | `PlentyTheme` |
| Units, currency, dates | `PlentyRegion` (never your own settings for these) |
| Add to calendar | `PlentyCalendarBridge.add(...)` off the main thread; if it returns false, use Android's chooser |
| Plenty Connect | `ConnectClient`, `ConnectPush`, `ConnectPull`, `ConnectRestore`, `ConnectSync` (never your own HTTP). `ConnectSync.soon(context)` syncs a few seconds after a change |
| Server refusals in words | `ConnectProblem.of(...)`, `ConnectProblem.words(code)` |
| Typed-in http address | `PlentyNet.safeToConnect(...)` |
| Settings page | `SharedPages.main(...)` (§8) |
| Scheduled backups | `PlentyBackups.rows(this) { screen.draw() }` and `PlentyBackups.schedule(this)` |
| Big files | anything over `PlentyFiles.BIG` (8 MB) is streamed, never held whole |
| Sync without a server | `PlentySync.register(...)` (§11) |

If you need something the shared code doesn't have, build it in the app for now with the comment `// Until the shared code has…`, and put it on the Plenty Connect chat list.

---

## 8. Settings (identical in every app)

`SharedPages.main(...)` builds the main page. The order is fixed and the screens check enforces it.

1. **Plenty Connect**, with **Other ways to sync** under it
2. **Your data** · **Backups** · **Recycle bin**
3. **The app's own sections**
4. **Notifications** (reminders live here; Android's notification settings are the last row)
5. **Permissions**: its own section directly under Notifications, never inside it
6. **Make it yours** (widgets go here) · **Accessibility** · **Language and region** · **Format**
7. **Privacy and security**
8. **Advanced**: only if the app has real advanced settings
9. **Help** · **Send feedback** · **About** (About has one Privacy row, from `AboutInfo.privacyUrl`)

**Rules**
- No words under main-menu rows. A search bar on every settings page.
- Sub-pages open with a centred header card and a short description. Values line up, in one colour.
- Apps without Plenty Connect skip row 1. Settings-only sync apps say exactly what goes to the server.

**Your data page:** "Choose what to export" and "Choose what to import", with tick boxes for each kind of data, Settings and Plenty Connect details; Move to a new phone; the app's own formats; **On this phone:** What's stored, and Reset all settings (in red).

**Notification defaults:** the Plenty Connect admin can set household defaults; each person can change them, saved per person.

**Send feedback:** Email Plenty Software (an opt-in tick box adds the version, phone model and Android version, and shows exactly what's added), or Report on GitHub.

**About:** version (tap to copy), Made by Plenty Software, GPL-3.0, source code, what's new, credits, Privacy.

**Wiring**
- The settings activity is not exported. An exported `.activities.SettingsEntry` `<activity-alias>` carries `APPLICATION_PREFERENCES`.
- Register every settings file with `PlentySettingsFile.addFile(name, defaults = …)`.
- `PlentySettingsFile.protect(...)` for security settings an import must never switch off.
- `PlentySettingsFile.phoneOnly(file, keys…)` for this phone's own settings (folders, paths, device names) so they never travel.

---

## 9. Data and Plenty Connect

**On the phone**
- **Phone first.** The app works fully offline unless its whole point is online (Weather).
- **Recycle bin** for everything a person can delete (30 days).
- **Backups** (every app that keeps people's things): scheduled daily or weekly to a folder the person picks, locked with the backup password, the newest 8 kept, and an optional locked copy on Plenty Connect (8 MB or less). Use `PlentyBackups`.
- **Export/import:** the app's own full format plus every common format (.ics, CSV, Catima, .pkpass, Markdown…). Ask for the password on locked imports; offer one on exports.
- **Settings file:** never secrets or this-phone-only things. Long entries (`anyKeys`) travel only if each is up to 4000 letters with no raw control characters.
- **A phone's own ids never match another phone's** (call-log ids, SIM ids, MediaStore ids). Store something that does match (time, number, name) and match on arrival only when exactly one thing fits. Talk's `CallExtras.plan` is the pattern.
- **Move to a new phone:** the shared encrypted Wi-Fi Move page. **App lock:** the shared App lock.

**Plenty Connect: what it is**
- One server per household, run by its admins (Declan's: Dockge on TrueNAS behind a Cloudflare tunnel). Everyone has their own account. No limit on people.
- Encrypted in transit and at rest; phones must use encryption (the box) by default since 0.20.0. Sealed parcels and locked backups are end-to-end.
- The web page shows people, devices, sync status, the household's things, Recently deleted (30 days), backups, downloads, and which apps are on.
- **App switches (0.21.0):** an admin turns each app on. While it's off, that app's phones get 403 `app-off` for everything but hello, joining and leaving. A new app needs an entry in the server's `src/apps.mjs` (key, name, app keys, collections).

**Joining**
- One QR scan joins the whole phone, up to 40 apps at once. Each app then asks "Use Plenty Connect?" and the person picks what it syncs.
- "Local (at home)" and "Public (away from home)" addresses.
- Background sync every 15 minutes by default (30 min, 1, 6, 12 or 24 h), plus `ConnectSync.soon` a few seconds after each change. The other phone only sees a change on its own next sync; anything faster needs a server feature.

**Records**
- Each record has collection, id, data, changed and deleted. The last change wins.
- **Collections are a fixed list on the server** (`src/store.mjs` `COLLECTIONS`), named `^[a-z][a-z0-9]{0,30}$` (no dots). An unknown one is refused with `unknown-collection`. One collection per app is usual, with a `kind` in the data for different record types (Budget does this).
- `PRIVATE_ONLY` collections are only ever their owner's: weather, mailsettings, budget, pricetracker, settings.
- Ids start with the device prefix, or `<personId>.` for one-per-person records.
- **Send null to clear a field.** The server keeps fields an app leaves out, so an older phone can't wipe them.
- Files go by hash (`ConnectClient.uploadFile` / `downloadStream`), streamed over 8 MB.
- **Settings ride along by themselves (0.21.3):** the shared `ConnectSettingsCopy` keeps each app's registered settings file on the server as one private record, `<app>-<personId>` in `settings`. A new app gets this free. Apps that keep settings their own way set `ConnectSettingsCopy.enabled = false`.
- Photos and files sent between people go as **sealed parcels**: the server can't read them or their names; up to 2 GB each, 10 GB waiting per person, 7 days.
- Show the server's reason when it refuses a record: `ConnectPush.Result.problems`.

**Sharing**
- Levels: private (default), household, or chosen people. Each chosen person gets **can edit** or **view only**, with an ⓘ saying edit means add, change and delete.
- New things default to "on your account", then family, then "this phone only" (not backed up, not recommended).
- Calendars, notes and to-do lists can have a public view-only link (0.21.0).
- Things made on the server belong to all admins together.

**Feature detection**
- Check `GET /api/v1/hello` → `features` / `collections`. **Never compare version numbers.**
- A missing feature or a 404 means "Your Plenty Connect server needs an update". The app keeps working on the phone.

**Errors to show in plain words:** `taken`, `too-big`, `full`, `private-only`, `link-address`, `unknown-collection`, `app-off`; HTTP 400 `box`, 426 `update-app`, 409 `name-taken`, 429 `slow`.

**Never sent to the server** unless the app is built for it: photos, files and email; passwords, tokens and keys; anything marked "this phone only".

**Home Assistant:** always through Plenty Connect, using only the entities and lists an admin ticked; events are `plenty_*` only. The token never leaves the server.

**Versions:** the server and the Plenty Connect app always share one version number. Each app has its own.

**Server needs for an app** go to the Plenty Connect chat (§15). Spell out the collection name and label, record shapes and id rules, share rules, endpoints with request and answer shapes, the web page view, delete and download rules, and tests.

---

## 10. Privacy promises (what every app and website keeps)

- No analytics, ads, trackers or accounts with us. No AI services. Crash notes stay on the phone.
- The app talks only to the addresses its README privacy section and SECURITY.md list, over HTTPS. Plain http only on the person's own network.
- Location is off unless the app's point needs it, and is stripped from anything shared.
- The privacy policy (plentysoftware.org/privacy/) must stay true for every app. A change in what an app sends means a change to its README, SECURITY.md and that page, in the same update.

---

## 11. Sharing between phones

Every app with Plenty Connect has these where they make sense.

**Share once with someone:** small things by QR code; bigger things phone to phone over encrypted Wi-Fi; Bluetooth only as a backup for small items; the share sheet; on-server sharing with chosen people.

**Other ways to sync** (Settings › Plenty Connect)
- **Phone to phone:** pair by QR code on the same Wi-Fi, confirmed with a 6-digit code on both screens. Encrypted, no server, files travel too. One pairing serves every Plenty app on the phone.
- **Folder:** a folder kept in step by Nextcloud, Syncthing or similar, with one encrypted file per phone.
- **To opt in**, call `PlentySync.register(this, source)`. The source lists collections, reads and writes records, deletes to the bin, and filters out what must never leave the phone. `files` / `openFile` / `saveFile` carry files. Settings-only apps use `PlentySync.settingsSource()`.
- **Kept-apart phones:** phones on the same account fully sync. A work phone kept separate uses its own account. Explain this in a description; don't add options for it.

---

## 12. Security (before the first release and after big changes)

- **Exported:** only what must be. Deep links and intents are checked. Content providers for other Plenty apps are signature-protected. FileProviders are minimal.
- **Permissions:** only the ones used, each on the Permissions page with a plain reason.
- **Network:** redirects followed safely; never fetch local or file addresses the person didn't type.
- **Leaks:** nothing personal in logs. Sensitive screens (ID cards, locked notes, a child's health) kept out of screenshots.
- **Secrets** live in the Android Keystore or sealed, never in settings, Move files or logs. Locked backups and exports when a password is set; warn before making an unlocked file for another app.
- **Imports** are checked (known keys, the right types, sane values). They never crash the app and never switch off a protected setting.
- **Credits:** borrowed code keeps its licence and is credited in About, the README and plentysoftware.org/about/.

---

## 13. Accessibility (WCAG 2.2 AA)

- **Contrast:** text, hints and values at least 4.5:1; borders and icons at least 3:1.
- **Screen readers:** every icon button has a content description; selected and checked states are announced.
- **Touch targets:** 48dp, including ⓘ buttons.
- **Layout:** nothing cut off at the largest text size; focus never hidden under the bars or a floating button.
- **Make it yours › Accessibility is honoured:** text size, bold, high contrast, reduced motion, bigger buttons, no swiping, longer messages.
- Websites: the same contrast, keyboard use for everything, and the site's own Accessibility panel (§14).

---

## 14. Testing, releases and websites

**Testing (before every release)**
- **Unit tests** for every piece of logic (`app/src/test`). Shared logic is tested in `plenty-apps`.
- **Build:** every push builds in GitHub Actions (the workspace can't reach Maven or Google). Results land on the `ci-results` branch:
  ```
  git fetch origin +ci-results:refs/remotes/origin/ci-results
  git show origin/ci-results:build/latest.md
  ```
  Work branches write `build-<branch>/latest.md`.
- **Screens check:** six runs (phone, small phone, tablet, sideways, large text, dim dark). Read the report first, then the screenshots of every screen this update changed, plus anything flagged. Read **all** of them before a first release and after a family-wide look change.
- **Household check** (apps that sync), debug and release: an old phone's things must come back, and a work phone's must stay its own. Read its **Problems** section.
- **Batch fixes.** Push once per batch, not after every small change. The org's GitHub runners are shared, so queues can be long.

**Releasing**
- Raise `VERSION_NAME` and `VERSION_CODE` (always higher), write `.github/release-note.md` in plain words (naming any Plenty Connect version needed), and fast-forward `main` once every check is green. The release workflow tags `v<version>` and publishes "**<App> <version> (beta)**". Confirm with `git ls-remote --tags origin`.
- The F-Droid repo picks up new releases within the hour.

**READMEs** (written by `plenty-fdroid/tools/make_readmes.py`): logo, one-line summary, download badges (GitHub APK, F-Droid, Obtainium), what it does, privacy, help (`#help`), credits, Part of Plenty Apps, licence.

**Websites**
- **plentysoftware.org** (repo `plentysoftware.org`, Cloudflare): Home, Plenty Apps (links to the apps site), Restock, Price Tracker, Little Joey, Plenty Connect, About (credits and the public standard), Download (every F-Droid repo), Privacy. The top bar: Plenty Apps · Restock · Price Tracker · Little Joey · Plenty Connect | About · Download · Accessibility. Privacy and Contact live in the footer.
- **apps.plentysoftware.org** (repo `plenty-fdroid`, built by `tools/make_site.py` from `tools/apps.py` and `tools/help.py`): the apps in four groups, a page per app, Plenty Connect, Help, Privacy, Credits.
- **One look on both:** deep navy `#08142A`, mint `#3DDC97` for the main button, each app's or brand's own colours on its own page. Space Grotesk headings, Inter text, both hosted on the site (no Google Fonts or other outside requests). The top-left always says Plenty Software and goes to plentysoftware.org.
- **On the websites, F-Droid is the way to install.** The coloured button is F-Droid; GitHub is a plain link. No Obtainium and no APK buttons on the websites (READMEs keep them). Anything not ready says "coming soon".
- No cookies, analytics or outside scripts. A strict Content-Security-Policy (`public/_headers`). The Accessibility panel keeps its choices on that device only.

**Declan does by hand:** the social preview picture (repo Settings › Social preview) and `github_settings.sh` for repo descriptions and topics.

---

## 15. Who does what

- **App chats** build their own app only. They never change `plenty-apps`, `plenty-connect`, `plenty-fdroid`, the websites or F-Droid.
- **Anything for those** goes on a **"For the Plenty Connect chat"** list, written precisely: file, function, API shape, why.
- **If a feature needs a server change:** say so plainly, build the app side with feature detection so it lights up by itself, and until then show "Your Plenty Connect server needs an update".
- **The Plenty Connect chat** owns the server, the Plenty Connect app, the shared code, F-Droid, both websites and the organisation profile. It gathers every list and releases them together.
- **Restock, Price Tracker, Maps and Little Joey** have their own chats. They get handover documents from the Plenty Connect chat.
- **Where the work happens:** plans and designs in a design chat; the building in the build session on Declan's Fedora computer. Declan puts every handover and design into **`the inbox`**: the Standard, layout sheet and new-app starter in `1-Standards/`, apps not yet released in `2-New-Apps/<App>/`, Plenty Core in `3-Plenty-Core/`, released apps in `4-Apps/<App>/` (each with its card, `Handovers/` and `Designs/`), and the build session takes them from there into the repo, and keeps the inbox tidy as it goes (Plenty Core guide §25.4).

**Wrap-up after every piece of work:**
- what was released (version and what changed)
- what's held for his go
- what to click-test first
- the Plenty Connect chat list, even if it's empty
- an updated `docs/STATUS.md` (under 40 lines)

---

## 16. First-release checklist

- [ ] Concepts, icon and colours approved; go given.
- [ ] Repo, app ID, signing secrets, four workflows, `the working notes`, `docs/STATUS.md`.
- [ ] Shared code at newest `main`; Settings via `SharedPages.main` in the fixed order.
- [ ] Bars, cog, search, filter and sort; no light/dark toggle.
- [ ] First-open screens, empty screens, recycle bin.
- [ ] Shared pickers, menus, dialogs and text boxes everywhere.
- [ ] Settings files registered with defaults; no secrets in them.
- [ ] Your data, Backups (`PlentyBackups`), Move; every workable import and export format.
- [ ] Plenty Connect: records, share levels, feature detection, plain errors; server needs written up.
- [ ] Share once, plus Other ways to sync (`PlentySync` with files).
- [ ] §6 words, §12 security and §13 accessibility checked.
- [ ] Unit, build, screens (all six, every screenshot read) and household (debug and release) green.
- [ ] README, SECURITY.md, release note, credits; `VERSION_NAME` 0.1.0.
- [ ] `apps.py` entry and server registration on the Plenty Connect chat list.
- [ ] Wrap-up to Declan.

---

## 17. Languages and Plenty Core

**The direction: everything Plenty Software writes is Rust, screens included.** Existing apps are rewritten one by one. Until an app's turn comes it stays on Kotlin and the shared code (`plenty-apps`), and sections 1 to 16 apply to it exactly as written. They apply to Rust apps too: the look, words, Settings order, data rules, privacy, security and accessibility are the same whatever the language.

**Which language for what**

| Part | Language |
|---|---|
| Every new app, and every rewritten app: its engine, storage, logic **and screens** | **Rust**, built on **Plenty Core** (`plentysoftware/plenty-core`) |
| The Plenty Connect server | **Rust** |
| The shell: what the phone's system will only take in its own language (list below) | Kotlin on Android, Swift on iPhone, shared and as small as possible |
| The map engine in Plenty Maps | C++ (CoMaps), kept and called from Rust: the only other project's engine kept |
| The server's web page and the websites | HTML, CSS and JavaScript in the browser |
| Apps not yet rewritten | Kotlin, on `plenty-apps`, fixes only |

**The shell: the only non-Rust code allowed**
- The entry points Android starts (activity, services, receivers, content providers), each handing straight to Rust.
- The Android Keystore and iPhone Keychain (the private key never leaves them).
- Home-screen widgets and Quick Settings tiles (their layouts).
- Notifications, alarms, background scheduling and permissions, through one shared bridge.
- System roles: default phone, messaging and camera app; Android Auto.
- The system's pickers and share sheet.

Anything else needs Declan's yes before it's written in another language.

**Rust over design** (Declan, 12 December 2026): if Rust can't do something well enough (a screen toolkit, a crate), the design changes to suit it first: a simpler layout or a different control, agreed in a design chat. Another language is the last resort, and only with Declan's say-so.

**Our own code** (Declan, 12 December 2026)
- Every app is written from scratch in **our own Rust code**. The old app and its code are a guide to what it does and how it looks, and the design stays the same. **No other app's code is copied in**: not Fossify's, Thunderbird's, Organic Maps' or anyone else's.
- **Other people's published Rust libraries (crates) may be used** wherever they help, as long as they fit: a licence that works with GPL-3.0 (`cargo deny` checks), they build for Android (and iPhone later), they pass Plenty Core's rules (errors become plain-words problems, nothing crashes on outside input, nothing personal in logs), and they're credited in the app's About and README. Each app's outline lists the crates it wants and why; Declan's go on the outline covers them. Prefer a pure-Rust crate when it's as good; a crate that wraps C or C++ (for example `whisper-rs`) is allowed but the outline says so.
- **The one engine kept:** Plenty Maps keeps the CoMaps map engine (C++), called from Rust. Everything around it, every screen included, is our own code.
- **Plenty Mail's email engine is our own**, built on Rust email crates (IMAP, SMTP and message parsing), not Thunderbird's.
- **Heavy jobs that use existing Rust crates:** transcription in Voice Recorder (a Whisper crate), text reading in Camera, Recipes and Budget (an OCR crate), plant identification in Plants (a crate that runs the model). The app's outline names the crate after testing it on a real phone.

**The rules**

1. **A new app never writes its own sync, encryption, backup, Move, Settings pages or dialogs.** They come from Plenty Core (`plenty-sync`, `plenty-backup`, `plenty-ui`).
2. **Every screen is built from `plenty-ui`,** which is the Standard's §5 to §8 and §13 in code. If the look needs something `plenty-ui` lacks, it's added to `plenty-ui` first (rule 9). Never draw your own.
3. **The phone's private key never leaves the Keystore.** Rust asks the shell to sign.
4. **Records keep fields they don't understand.** `null` clears; a missing field is left alone.
5. **A rewritten app takes over in place:** same app ID and signing key; it brings across the old version's data on first open and checks it; nobody reinstalls or rejoins. It does everything the old app did.
6. **Rust code follows the Plenty Core guide** (`plenty-core/docs/PLENTY-CORE.md` §6): no `unsafe`, no `unwrap` outside tests, nothing personal in logs, tests and vectors for everything that must match.
7. **Each rewrite starts with an outline** listing every screen and feature of the old app, and the crates it wants, and waits for Declan's go.
8. **Our own code:** never copy another app's code; published Rust crates are fine when they fit (see "Our own code" above).
9. **A shared gap is fixed in Plenty Core first** (Declan, 13 December 2026). If building an app shows something Plenty Core lacks that other apps would also need: fix it in Plenty Core first, with tests; release a new Plenty Core version; then carry on with the app on that version. Only what's truly this app's own stays in the app. **Never patch the same shared problem inside more than one app.** When Plenty Core changes, the apps already built on it are brought up to the new version.

**iPhone versions** (Declan, 10 December 2026)
- Every app is made for **Android first**. An iPhone version comes **only after the Android app is working well and has reached at least 1.0.0** (its first official, hand-tested release).
- Then Declan gives a separate go for that app's iPhone version. It's released as its own beta, built from the same code (the same Rust app crate with the iPhone shell, once the app is on Plenty Core).
- iPhone-only documentation (App Store or sideloading, the iPhone shell, what differs on iPhone) is written then, when it's needed, not before. No iPhone work, designs or docs for an app until that go.
- **Exceptions that already exist:** Plenty Flow (iPhone first) and Restock (already on iPhone). They carry on as they are.

**Where to read more:** the plan (`plenty-core/docs/PLAN.md`), the guide (`PLENTY-CORE.md`), and the plain-words version (`PLENTY-CORE-PLAIN.md`).

---

## 18. The family at a glance

Colours are the defaults; people can change them. "Bars" means the bottom bar's tabs.

| App | App colour | Accent | Bars | Built on |
|---|---|---|---|---|
| Talk | #13233F | from `res/values` | see the repo's `the working notes` | Fossify Phone, Messages and Contacts |
| Phone | #0E4A4A | from `res/values` | see the repo's `the working notes` | The Talk codebase |
| Messages | #1E4FB3 | from `res/values` | see the repo's `the working notes` | The Talk codebase |
| Contacts | #C0265E | from `res/values` | see the repo's `the working notes` | The Talk codebase |
| Calendar | #2E2A6B | #FF6B5B | Calendars / the view (Day, Week, Month, Agenda, Year) / + / Today / Menu | Fossify Calendar |
| Notes | #3D1F5C | #F2B705 | Notes / Folders / Tags | New code; ideas from Joplin and FUTO Notes |
| To Do | #2A2823 | #F5C842 | Today / Lists / Shopping (when there's a shopping list) | New code |
| Budget | #6E1F33 | #F2B33D | Home / Activity / Scan / Budget / Insights | New code; ideas from Actual Budget, Ivy Wallet, Cashew |
| Clock | #3B4A57 | #FFC23D | Alarms / World / Timer / Stopwatch | New code |
| Calculator | #B3471D | #FF8A4C | None: tap the name to switch Basic, Scientific, Converter, tools | New code |
| Voice Recorder | #8C1D2C | #FF5A4E | None: one list, All and Starred chips, a big Record button | New code; whisper.cpp |
| Wallet | #5C3A21 | #F5B841 | None: group chips under the search | New code; formats from Catima, FossWallet, ZXing |
| Files | #8A5A14 | #1E6B47 | Clean / Browse / Scan / Share | Fossify File Manager |
| Music | #1D4ED8 | #FACC15 | Home / Search / Library / Discover | New code on Media3 ExoPlayer |
| Recipes | #2E4A2A | #C2401F | Recipes / Find / Plan / Books / Shop | New code; Tesseract |
| Maps | #37653F | #588157 | Explore / Saved / Menu | CoMaps and Organic Maps |
| Weather | #1D5FA6 | #F5B82E | Today / Hourly / Week / Radar / Alerts | New code; Bureau of Meteorology, Open-Meteo |
| Warranty | #A9481F | #2F5D50 | Warranties / Claims / Receipts / Stats | New code; after Warracker |
| Gallery | #2A2F36 | #E0603F | Photos / Albums / Favourites | Fossify Gallery |
| Mail | #0B6E99 | #F5B82E | Thunderbird's list and folders in the Plenty bars | Thunderbird for Android, K-9 Mail |
| Plants | #2D6A45 | #B04F2C | Today / Plants / Scan / Tools | New code; Pl@ntNet, Open-Meteo |
| Camera | #000000 | #F5B33A | Photo / Video / Scan / Pro (Pro only where the phone allows) | CameraX; zxing-cpp, Tesseract |
| Plenty Connect | #0F1F3A | from `res/values` | Home / Apps / People / Server | New code |
| Price Tracker | see its repo | see its repo | includes a Settings tab (the one exception) | New code |
| Little Joey | #B95B3F | #F2A779 | Today / Timeline / Trends / Health / Moments | New code (in design) |
| Find | #C2452D | #5CC8FF | Map / People / Places | New code (in design); Traccar Client SDK |
| News | see its handover | see its handover | see its handover | New code (in design); feed reading from Feeder or Read You |
| Health | not designed yet | | | |

Where a row says "from `res/values`", read `plenty_default_accent` in that app. Each app's `the working notes` is the last word on its own bars and colours. When picking a colour for a new app, check it against this table: it must be easy to tell from every neighbour on a home screen.

**The websites** use navy `#08142A` and mint `#3DDC97`, with each product's own colours on its own page (§14).

---

## 19. Rules while the move to Rust is under way

These hold until the old code is retired. The full plan is `plenty-core/docs/PLAN.md`.

1. **Protocol v1 does not change because of the rewrite.** New features still arrive through `hello.features`, and are added to the old and new code together.
2. **Nothing on disk changes shape:** the server's data folder, backups, Move files, parcels, folder-sync files.
3. **Every pairing keeps working:** old app with new server, new app with old server, Kotlin app with Rust app.
4. **One app is rewritten at a time,** in the plan's order, and is released and quiet before the next starts.
5. **The Kotlin shared code gets fixes only.** New shared features are written once, in Plenty Core.
6. **A rewrite is not a feature release.** Its note says "Rewritten in Rust on Plenty Core. Everything is where it was." New features wait for the release after.
7. **Tests decide:** the shared test vectors, the black-box server tests, the takeover test, the mixed household check, and the usual build, screens and household checks.
8. **Little Joey is built on the Kotlin shared code now** and rewritten in its turn. Other new apps (Find, News, Health and later) start in Rust once the first Rust app has been released; one that's ready before then waits for Declan to choose Rust (wait) or Kotlin (now, rewritten later).
