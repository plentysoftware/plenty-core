20261212 · Plenty Rust plan · 1.3.0

# The Plenty Rust plan

**Moving Plenty Software onto one Rust core**

Version 1 · approved by Declan, 10 December 2026 · Plenty Software

> **What this document is for.** It is the map of the whole move. Declan doesn't have to do anything with it except the two things in §12. Every chat working on the move gets it attached, so they all follow the same plan.

---

## Contents

1. [The plan on one page](#1-the-plan-on-one-page)
2. [What "rewrite in Rust" means here](#2-what-rewrite-in-rust-means-here)
3. [Why do it, and what it costs](#3-why-do-it-and-what-it-costs)
4. [Where everything is today](#4-where-everything-is-today)
5. [Where everything ends up](#5-where-everything-ends-up)
6. [The rules for the whole move](#6-the-rules-for-the-whole-move)
7. [The phases](#7-the-phases)
8. [The order the apps move in](#8-the-order-the-apps-move-in)
9. [How we know nothing broke](#9-how-we-know-nothing-broke)
10. [Risks, and what we do about each](#10-risks-and-what-we-do-about-each)
11. [Decisions made](#11-decisions-made)
12. [What Declan does by hand](#12-what-declan-does-by-hand)
13. [Where the work happens: design chats, then Claude Code](#13-where-the-work-happens-design-chats-then-claude-code)
14. [Which chat does what](#14-which-chat-does-what)
15. [The documents](#15-the-documents)
16. [Words used in these documents](#16-words-used-in-these-documents)

---

## 1. The plan on one page

**The goal: every Plenty product is written in Rust, screens included.** Another language is used only where there is truly no way to do the job in Rust, and then as little of it as possible.

1. **Build one Rust library, Plenty Core** (`plentysoftware/plenty-core`). It holds what every product needs: Plenty Connect sync, the encrypted link, signing, sealing, backups, phone-to-phone and folder sync, the shared shapes of the data, and the Plenty look as Rust screen components.
2. **Rewrite the Plenty Connect server in Rust** on that core. It speaks exactly the same language to phones as today's server, reads the same data folder and runs from the same Docker image name. Nobody rejoins and nothing is converted.
3. **Build every new app in Rust** from the day the core is ready.
4. **Rewrite the existing apps in Rust, one by one, slowly,** simplest first. Each rewritten app takes over from the old one in place: same app, same data, same look. Apps that haven't been rewritten yet keep working as they are, and keep syncing with the ones that have.
5. **Rewrite Restock and Plenty Flow** the same way, so Android, iPhone and the server share one code base.
6. **Retire the old code only when nothing uses it.**

Nothing is switched over in one go. At every step, every released app keeps working with every released server.

---

## 2. What "rewrite in Rust" means here

**Everything we write is Rust:** the engine (sync, encryption, backups, rules, each app's own logic and storage) **and the screens** (bars, lists, Settings, dialogs).

**The only code that isn't Rust is "the shell":** the thin layer the phone's system insists on. It is written once, shared by every app, and kept as small as possible.

| Thing | Why it can't be Rust | How small we keep it |
|---|---|---|
| The app's entry points on Android (the activity, services, receivers, content providers named in the manifest) | Android starts apps through Java classes | A few lines each that hand straight over to Rust |
| The Android Keystore and the iPhone Keychain | The phone's private key must never leave them | One small class: "sign this" |
| Home-screen widgets and Quick Settings tiles | Android draws these itself from its own layouts | Layouts only; Rust supplies what they show |
| Notifications, alarms, background scheduling, permissions | System services reached through Java or Swift calls | One shared bridge used by every app |
| Being the default phone, messaging or camera app; Android Auto | System roles with fixed Java interfaces | The smallest class that satisfies the role |
| The system's pickers and share sheet | Belong to the system | Called through the bridge |
| The map engine in Plenty Maps (CoMaps, C++) | A huge existing engine in another language | Kept as it is and called from Rust |
| The server's web page and the two websites | They run in a web browser | Stay as HTML, CSS and JavaScript |

**Anything not on this list is Rust.** If a chat thinks something else can't be done in Rust, it stops and asks Declan before writing it in another language.

**The screens in Rust.** Screens are built with a Rust screen toolkit, and the Plenty look (bars, cards, buttons, Settings pages, dialogs) is built **once** as a crate called `plenty-ui`, so every app looks the same by construction. Which toolkit is decided by a trial in Phase 0 (§7), because it must pass real tests on a real phone: the screen reader (TalkBack), the phone's text size, the keyboard, smooth scrolling of long lists, and app size. The Standard's accessibility rules (§13) are not relaxed for the rewrite. **If a toolkit falls short, the designs change to fit it, rather than leaving Rust** (Declan, 12 December 2026): the trial report says, toolkit by toolkit, what design changes (simpler layouts, different controls) would let it pass. A non-Rust option is the last resort, and only with Declan's say-so.

**Our own code** (Declan, 12 December 2026). Every app is rewritten from scratch in our own Rust code, with the old app only as a guide and the design kept the same. No other app's code is copied in. Other people's published Rust crates may be used when they fit (licence, Android, Plenty Core's rules, credited; guide §6). Maps keeps the CoMaps map engine; Mail gets our own email engine on Rust email crates; transcription, text reading and image models use existing Rust crates.

**Apps built on other projects.** Talk, Calendar, Gallery and Files (Fossify), Mail (Thunderbird) and Maps (CoMaps) are rewritten too, which means leaving those bases behind (except Maps' map engine). They are the biggest jobs, so they go last (§8), and each gets its own outline first. Until then they stay as they are.

**The server** has no shell: it is Rust from top to bottom.

---

## 3. Why do it, and what it costs

**What we get**

- **One implementation instead of three.** Today the same protocol is written in Kotlin (the shared code), JavaScript (the server) and again in Java and TypeScript (Restock). When they disagree, people's phones stop syncing. With one Rust core, the phone and the server run the same code for the encrypted link, signing, record rules and errors.
- **iPhone later, from the same code.** Rust builds for iPhone. Restock's iPhone app and Plenty Flow get real Plenty Connect sync and backups without a second rewrite in Swift. Every other app gets an iPhone version only after its Android app is working well and at 1.0.0 or later, with Declan's go; its iPhone documentation is written then.
- **A smaller, faster, safer server.** One small program with no Node inside, a smaller Docker image, less memory on the NAS, and a language that rules out whole classes of crash and memory bugs.
- **Big files handled properly once.** Streaming, sealing and hashing of large files lives in one tested place.
- **New apps start faster.** Little Joey, Plenty Find and Plenty News get sync, backups and Move by adding one library.

**What it costs**

- **Time.** The core and the server are months of work (§7). Rewriting all 22 apps, Restock and Plenty Flow, screens included, is realistically **one to two years** at one app after another. While it runs, feature work on the apps slows down.
- **A harder build.** Each app is compiled for four kinds of phone processor. GitHub Actions does this; the checks take longer.
- **Leaving other projects' work behind.** The rewritten Talk, Calendar, Gallery, Files and Mail no longer get Fossify's and Thunderbird's fixes for free.
- **Risk during the move.** Two implementations exist side by side for a while. §9 is how we keep them identical.
- **Download size changes.** Measured in the toolkit trial and reported per app.

**One honest warning about timing.** Little Joey needs to be in testing by mid-January 2027 and trusted before 1 March 2027. Plenty Core will not be proven by then, so Little Joey is built on the Kotlin code now and rewritten later (§11).

---

## 4. Where everything is today

| Piece | Language | Repo | Size (about) | Notes |
|---|---|---|---|---|
| Plenty Connect server | JavaScript (Node 22, no packages) | `plenty-connect` | 8,400 lines in `src/`, 30 test files | One SQLite file (`/data/plenty.db`) plus `keys.json`. Version 0.22.0 |
| Server web page | JavaScript in the browser | `plenty-connect/public` | 360 KB | Stays as it is |
| Restock inside the server | JavaScript | `plenty-connect/vendor/restock` (from `restock-server`) | its own project | Runs inside the Node server today |
| Plenty Connect phone app | Kotlin | `plenty-connect/android` | 12 screens | Uses the shared code |
| Shared code | Kotlin | `plenty-apps` | 17,700 lines of Plenty code, on a Fossify Commons fork | Sync, settings, backups, sharing, look |
| 22 Plenty apps | Kotlin (Maps also C++) | `plenty-<app>` | — | All on the shared code |
| Restock | TypeScript screens, Java on Android, Swift on iPhone | `Restock` | — | Its own sync code; joins Plenty Connect through a family door |
| Price Tracker | Kotlin | `plenty-price-tracker` | — | On the shared code |
| Little Joey | Not built yet | `little-joey` | — | Designs approved |
| Plenty Flow | Swift (iPhone first) | — | — | No Plenty Connect yet |

**The protocol** (how phones and the server talk) is written down in `plenty-connect/docs/protocol.md` and `docs/api.md`. It is called **protocol v1**. The whole plan depends on one promise: **Plenty Core and the Rust server speak protocol v1 exactly.**

---

## 5. Where everything ends up

```
                 ┌────────────────────────────────────────────────────┐
                 │            plenty-core  (Rust, GPL-3.0)             │
                 │  model · crypto · protocol · sync · backup          │
                 │  store · ui (the Plenty look) · shell · testkit     │
                 └───────────────┬────────────────────────────────────┘
        ┌───────────────────────┼────────────────────────────┐
        │                       │                            │
  Every app (Rust)        Plenty Connect server (Rust)   iPhone apps (Rust)
  screens from plenty-ui  one small program in the       the same app code,
  + the thin Android      same Docker image name         with the thin iPhone
  shell                                                   shell
```

- **Plenty Core** is a Rust "workspace": several small libraries (crates) in one repo. The Core guide (`docs/PLENTY-CORE.md`) describes each one.
- **An app** is a Rust crate in its own repo: its records, its logic, its storage and its screens, built from Plenty Core's pieces. The same app code builds for Android and iPhone.
- **The shell** (§2) is one shared piece per platform, published by Plenty Core. An app's repo holds almost no Kotlin or Swift of its own.
- **The Kotlin shared code (`plenty-apps`) stays as it is** for apps not yet rewritten. It gets fixes only. When the last app has been rewritten, it is retired.
- **The server** is one Rust program in the `plenty-connect` repo, using Plenty Core's crates. The web page files are served as they are.

---

## 6. The rules for the whole move

These never bend. They are repeated in the Standard and in every handover.

1. **Protocol v1 does not change because of the rewrite.** No new fields, no renamed errors, no "small improvements" slipped in. New features go through `hello.features` as always, and only after the Rust version matches the old one.
2. **Everything on disk stays readable both ways.** The Rust server opens today's `plenty.db` and `keys.json` without converting them, and the Node server can open them again afterwards. The same goes for backup files, Move files, sealed parcels and folder-sync files on phones. No format changes until the old code is retired.
3. **Old and new must work together in every pairing:** old app with new server, new app with old server, old app with new app (phone to phone and folder sync).
4. **The private key never leaves the phone.** Signing stays in the Android Keystore (and the iPhone's Keychain). Rust asks the shell to sign; it never holds the key.
5. **One app at a time,** released and watched before the next one starts. Each rewrite begins with its own outline and Declan's go.
6. **A rewritten app takes over in place.** Same app ID, same signing key, same name and icon. On first open it brings across everything the old version kept on the phone (its database, files and settings) and checks the counts match before the old copy is cleared. Nobody reinstalls, rejoins or restores.
7. **A rewritten app does everything the old one did.** No feature is dropped. Its screens match the Standard and the old app closely enough that nobody has to relearn it.
8. **Every move can be undone.** The last Kotlin version of each app stays published, and the rewritten app keeps the old data untouched for 30 days so going back loses nothing. The server can go back to the Node image by changing its tag.
9. **Rust first.** Another language only for the shell list in §2. Anything else needs Declan's yes.
10. **Tests decide, not opinions.** A piece of Rust replaces a piece of old code only when the shared test files (§9) pass on both.
11. **All the standing rules still apply:** no Claude credit anywhere; commits as Declan Plenty; hold bugs and ideas until "go"; outline before big work; plain Australian English; beta releases go out when checks pass.

---

## 7. The phases

Estimates are working time for one build chat with the GitHub queue as it is now. They are honest guesses, not promises.

### Phase 0: Get ready (about 2 to 3 weeks)

- Declan creates the repo `plentysoftware/plenty-core` (§12).
- **Write the test vectors.** Small scripts in the current Kotlin and Node code write out known-good examples of everything that must match byte for byte: an encrypted request and answer, a signed request, a sealed parcel, a locked backup, a folder-sync file, share strings and how they are understood, every error and its words. These files become Plenty Core's test data.
- **Make the server's tests black-box.** Today's 30 test files are changed (where needed) so they talk to the server only over HTTP. The same tests can then be pointed at the Node server or the Rust server.
- **The screen toolkit trial.** Build one real screen set (Plenty Calculator's main screen, a long list, a Settings page with a dialog and a text box) in the candidate Rust toolkits, in the Plenty look, and run them on Declan's test phone, a Pixel 9a on stock Android. Candidates to try: **Slint** first (draws its own screens, runs on Android, iPhone and desktop, and its GPL-3.0 option fits our licence), then **Dioxus** and **egui** for comparison. Scored on: TalkBack reads and operates everything; the phone's text size and bold text are followed; the keyboard and text selection behave; a 5,000-row list scrolls smoothly; light, dark and true black; app size; build time; how well it reaches widgets, notifications and pickers through the shell.

*Done when:* vectors are committed, the black-box suite passes against Node, and Declan has picked a toolkit from the trial report. If none passes as it stands, the report proposes the design changes that would let one pass, and Declan decides; a non-Rust option only with his say-so.

### Phase 1: Plenty Core, the foundations (about 3 to 4 weeks)

- `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-testkit` (see the guide).

*Done when:* every vector passes; coverage of these crates is high (aim for 90% of lines); `cargo clippy` is clean; no `unsafe` code.

### Phase 2: Plenty Core, the engine (about 4 to 6 weeks)

- `plenty-sync`: join, hello, push, pull, restore, conflicts, settings copy, files with streaming, feature detection, plain-words problems; then phone-to-phone and folder sync.
- `plenty-backup`: the backup and Move formats, the lock, keep-the-newest-8, the server copy.
- `plenty-store`: a small local database layer (SQLite) for apps, with the recycle bin and "on this phone only" built in.

*Done when:* a command-line test program joins Declan's real server, syncs a collection both ways and restores a backup; and the household check passes with one side on the old engine and one on the new.

### Phase 3: The Rust server (about 6 to 10 weeks, can overlap Phases 2 and 4)

Built in the `plenty-connect` repo in a `server/` folder, beside the Node code. Steps are in the handover.

*Done when:* the whole black-box suite passes against the Rust server; a copy of Declan's real data folder opens and every phone in the house syncs against it; and it has run beside the Node server as a preview for two weeks with no differences found by the comparison tool (§9).

### Phase 4: The Plenty look and the shell in Rust (about 6 to 10 weeks)

- `plenty-shell`: the shared Android shell (§2), and later the iPhone one.
- `plenty-ui`: the Plenty look as Rust components, following the Standard: top and bottom bars, cards, lists, buttons, chips, the search bar, dialogs, menus, pickers, text boxes, messages with Undo, empty screens, first open, the recycle bin, and **the whole shared Settings** (every page in the Standard's §8 order, Plenty Connect page, Your data, Backups, Make it yours with the colour wheel, Accessibility, Format, Privacy and security, About), the join and pairing screens, and Move.
- A screens check for Rust apps that does what today's does: six variants, screenshots, a report.

*Done when:* a sample app made only of `plenty-ui` pieces passes the screens check and the Standard's accessibility checklist on a real phone, and Declan has click-tested it beside a current Plenty app and can't easily tell them apart.

### Phase 5: The first apps in Rust (about 2 to 3 months)

- **Plenty Calculator** first, then **Clock**, then **To Do** (order and reasons in §8). Each: outline, go, build, takeover test from the installed Kotlin version, all checks, release.
- New apps that start after this point are written in Rust from the beginning.

### Phase 6: Every other app, one by one (a year or more, in the background)

- The remaining apps in the order of §8, each with its own outline and go.
- Restock and Plenty Flow.
- The Rust server becomes the normal image; the Node image stays available for one more release as the way back.

### Phase 7: Retire the old code

- Remove `plenty-apps` (the Kotlin shared code) and the Node `src/` from `plenty-connect`, once no released app or server uses them.
- Only now may formats or the protocol change (as protocol v2, with its own plan).

---

## 8. The order the apps are rewritten in

Simplest and lowest-risk first. Each must be released and quiet for a couple of weeks before the next starts.

| Order | App | Why here |
|---|---|---|
| 1 | **Calculator** | No sync, no sharing, few screens. Proves screens, Settings, backups and the takeover |
| 2 | **Clock** | Adds sync, alarms, notifications and the lock-screen: the first real test of the shell |
| 3 | **To Do** | Sharing, the recycle bin, widgets, Home Assistant lists |
| 4 | **Plenty Connect's phone app** | Declan's own tool; admin screens and the family door |
| 5 | **Weather, Wallet, Warranty, Budget** | Ordinary records, files by hash, charts, receipts |
| 6 | **Notes, Recipes, Plants, Voice Recorder, Price Tracker** | Editors, attachments, locked notes, recording, on-phone text reading |
| 7 | **Camera, Music** | Heavy use of system features (camera, playback, Android Auto): more shell |
| 8 | **Files, Gallery** | Leaving Fossify; sealed parcels; big files |
| 9 | **Calendar** | Leaving Fossify; repeat rules, links, the calendar bridge |
| 10 | **Talk (Phone, Messages, Contacts)** | Leaving Fossify; default phone and messaging roles. The most-used apps, so nearly last |
| 11 | **Mail** | Leaving Thunderbird: a whole email engine to replace. Its own research first |
| 12 | **Maps** | The C++ map engine stays; everything around it becomes Rust |
| 13 | **Restock** (Android and iPhone together), then the Restock server | One Rust app for both phones |
| 14 | **Plenty Flow** | iPhone first |

**New apps** (Plenty Find, Plenty News, Plenty Health and later ones) are written in Rust from the start once Phase 5 has released its first app. If one is ready to build before then, Claude Code asks Declan: wait for Plenty Core, or build on the Kotlin shared code now and rewrite it in its turn. **Little Joey** is the exception: it is built now on the Kotlin shared code so it's ready for January 2027, and is rewritten in Rust in its turn.

---

## 9. How we know nothing broke

1. **Test vectors** (Phase 0). The old code writes the answers; the new code must produce exactly the same bytes or accept exactly the same input.
2. **The black-box server suite.** One set of tests, run against both servers in GitHub Actions on every push.
3. **The comparison tool** (`plenty-core/tools/compare`). It sends the same requests to a Node server and a Rust server started from the same copy of the data, and reports any difference in the answers (ignoring times and random values). It runs on a copy of Declan's real data during the preview.
4. **Mixed household check.** The family's existing household check, run with every pairing: old app and new server, new app and old server, one phone on the Kotlin app and one on the Rust app.
5. **The takeover test.** For every rewritten app: install the last Kotlin release, fill it with test data, update to the Rust build, and compare every record, file and setting. Then the same on a copy of Declan's real phone data before release.
6. **Side-by-side screens.** The Rust app's screenshots beside the Kotlin app's, screen by screen, in all six variants.
7. **The usual checks for every app release:** unit tests, build, screens (six variants) and household (debug and release). Nothing about the standard's testing rules changes.
8. **Declan's click-test** on his Pixel 9a, with a short list each time.

---

## 10. Risks, and what we do about each

| Risk | How likely | What we do |
|---|---|---|
| No Rust screen toolkit is good enough on Android (screen reader, text size, keyboard) | **Real.** This is the biggest unknown in the plan | The trial in Phase 0, on a real phone, before anything depends on it. If one falls short, change the designs to fit it (the report lists what would let it pass). Non-Rust only as a last resort, with Declan's say-so |
| A rewritten app loses or damages what was on the phone | Low, but serious | The takeover test; old data kept untouched for 30 days; the last Kotlin release stays published |
| A rewritten app is missing something the old one did | Medium | Each rewrite starts with a written list of every screen and feature of the old app, ticked off before release |
| The Rust and old code disagree and a phone stops syncing | Medium | Vectors, black-box suite, comparison tool, mixed household check |
| The Rust server damages the real database | Low, but serious | It runs on a **copy** during the preview. No table changes until the Node server is retired. Nightly backups keep running |
| Leaving Fossify and Thunderbird means their security fixes no longer arrive | Certain, for those apps | They go last; until then they keep taking upstream fixes. After, we watch upstream for security fixes and port what applies |
| Writing our own email engine for Mail is very large | High | Its own research and outline; built on well-tested Rust email crates; it goes near the end |
| Things only the system can do (widgets, default phone app, Android Auto) turn out bigger than "thin" | Medium | Clock and To Do prove the shell early; the shell list in §2 is the only place other languages are allowed |
| The work takes years and two code bases must be kept | High | Old code gets fixes only; one app at a time; every phase has a "done when" line |
| Little Joey is late | Low now | It's built on the Kotlin code now and rewritten later |
| Restock inside the server is JavaScript | Certain | The helper program first, then the Restock server in Rust (§11) |
| App downloads grow | Unknown until the trial | Measured in the trial; size settings in the build |

---

## 11. Decisions made

Agreed with Declan on 10 December 2026.

1. **Everything is rewritten in Rust, screens included.** Another language is used only where there is no way to do it in Rust (the shell list in §2). Apps are rewritten one by one, slowly.
2. **The Rust server lives in the `plenty-connect` repo** (`server/`), so the server and its phone app still share one version number.
3. **Little Joey is built now on the Kotlin shared code,** to be ready for January 2027, and is rewritten in Rust in its turn.
4. **Restock inside the server** starts as a helper program run by the Rust server (Node stays in the image for that only). Later the Restock server is rewritten in Rust and Node leaves the image.
5. **Versions:** the first Rust server release is **Plenty Connect 0.30.0**. Plenty Core starts at **0.1.0**. A rewritten app's first Rust release raises its middle number (Calculator 0.21.0, say) and always a higher version code.
6. **Licence:** GPL-3.0 for Plenty Core and everything built on it.
7. **Chats:** a new Plenty Core chat builds the core; the Plenty Connect chat rewrites the server; each app's chat rewrites its app when its turn comes.
8. **The test phone** is a Pixel 9a on stock Android (12 December 2026).
9. **Rust over design** (12 December 2026): if a Rust toolkit or piece falls short, the designs are changed to fit it first. A non-Rust option is the last resort, and only with Declan's say-so.

**Still to decide, by trial:** which Rust screen toolkit (Phase 0).

---

## 12. What Declan does by hand

Chats and Claude Code can't create repos or add secrets for you. These are the exact commands.

**Create the repo** (run on your computer):

```
gh repo create plentysoftware/plenty-core --public --description "Plenty Core: the Rust workspace every Plenty Software app and the Plenty Connect server are built on"
```

**Start the Plenty Core design chat:** open a new normal chat and attach this plan, the Plenty Core guide, the Plenty Software Standard (edition 2) and the new-chat starter. It plans Phase 0 with you and picks the toolkits to trial. When you're happy, it writes the handover for Claude Code.

**Set up Claude Code:** on your Fedora computer, start Claude Code in `~/plenty/plenty-core` and give it the handover. Its first session walks you through setup (guide §25).

**Start the server rewrite:** give the Plenty Connect chat the handover ("Plenty Connect in Rust"), with the same documents attached. It writes the outline with you; when you're happy, it turns that into the Claude Code handover and the building happens in Claude Code.

**The toolkit trial (Phase 0):** Claude Code installs the trial apps on your phone over USB; try them on your Pixel 9a with TalkBack on and with the text size turned right up, and pick one.

**Before the real server switch (Phase 3, later):** take a manual backup from the server's web page (Server › Backups › Back up now), and keep the Node image tag handy. The handover gives the exact Dockge lines at that point.

---

## 13. Where the work happens: design chats, then Claude Code

Every piece of this plan (Plenty Core, the server, each rewrite, each new app) goes the same way:

1. **Plan and design in a normal Claude chat.** All the user interface work happens here: screens, mock-ups, colours, icons, wording, the outline, research and questions. No code except mock-ups.
2. **A handover.** When Declan is happy with the whole plan and every design, the chat writes one handover document. It holds everything Claude Code needs, because Claude Code can't see the chat, past chats or Claude's memory.
3. **Build in Claude Code on Declan's computer (Fedora Linux).** All the coding, testing, building, pushing and releasing. Claude Code reads each repo's `CLAUDE.md` by itself, so every standing rule still applies.

**Handing over:** Declan saves the handover (and any designs) into **`/srv/plenty-inbox`** on his computer: the app's `Handovers/` (in `2-New-Apps/` until its first release, then `4-Apps/`), Plenty Core's papers in `3-Plenty-Core/`, the Standard in `1-Standards/`. Claude Code reads it from there and copies it into the repo (Plenty Core guide §25.4).

If building turns up something the handover doesn't cover (a new screen, a changed design, a new setting), Claude Code stops, notes it in `docs/STATUS.md`, and Declan takes it back to a design chat.

**Setting up Claude Code:** the first Claude Code session sets up the computer with Declan before any code. The agent tells him exactly what to do, one step at a time, with copy-paste commands for Fedora. Before every download or install it says what it is, why, how big and where from, and waits for a yes. It never runs `sudo` itself, explains every permission Claude Code asks for, turns off Claude's credit on commits first and proves it with a test commit, and writes down what was installed. The full list and the rules are in the Plenty Core guide, §25.

Two limits to know: **releases and signing stay in GitHub Actions** (the signing keys never come onto the computer), and **iPhone builds need a Mac**, so they run on GitHub's Mac runners.

---

## 14. Which chat does what

| Chat | Owns | Does in this plan |
|---|---|---|
| **Plenty Core chat** (new) | `plenty-core` | Phases 0 to 2 and 4: vectors, the toolkit trial, the crates, `plenty-ui`, the shell |
| **Plenty Connect chat** | `plenty-connect`, `plenty-apps`, `plenty-fdroid`, websites | Phase 3 (the Rust server); later the phone app's rewrite |
| **Each app chat** | its own app | Rewrites its app in Rust when its turn comes: outline, go, build, takeover test, release |
| **Restock chat** | `Restock`, `restock-server` | Restock's rewrite, and the Restock server in Rust |
| **Little Joey chat** | `little-joey` | Builds on the Kotlin shared code now; rewrites later |

Each "chat" in this table is a pair: a normal chat for planning and design, and Claude Code sessions in that repo for building (§13). Neither edits another chat's repo. Requests go on a list for the owning chat, as now (standard §15).

---

## 15. The documents

| Document | For | Where it lives |
|---|---|---|
| **The Plenty Rust plan** (this one) | Declan, and every chat, to understand the whole move | `plenty-core/docs/PLAN.md` |
| **The Plenty Software Standard**, edition 2 | Every build chat. How everything is built, looks and reads, now including Plenty Core | `plenty-apps/docs/PLENTY-SOFTWARE-STANDARD.md` |
| **The Plenty Software Standard, public version** | People who want to know what Plenty stands for | plentysoftware.org/standard/ |
| **The Plenty Core guide** | The Plenty Core chat, and any chat building a new app or rewriting one in Rust | `plenty-core/docs/PLENTY-CORE.md` |
| **Plenty Core in plain words** | The public: for the website and READMEs | `plenty-core/docs/PLENTY-CORE-PLAIN.md` |
| **Plenty Connect in Rust: handover** | The chat that rewrites the server and moves the phone app | `plenty-core/docs/HANDOVER-PLENTY-CONNECT.md` (copied to `plenty-connect/docs/` when work starts) |

---

## 16. Words used in these documents

| Word | Meaning |
|---|---|
| **Rust** | A programming language. Fast like C, but the compiler refuses code with whole classes of memory bugs |
| **Crate** | A Rust library. Plenty Core is several crates in one repo |
| **Workspace** | A repo holding several crates that are built and tested together |
| **Cargo** | Rust's tool for building, testing and fetching crates |
| **The shell** | The thin non-Rust layer the phone's system insists on (§2) |
| **Toolkit** | The Rust library that draws screens |
| **plenty-ui** | The Plenty look, built once in Rust on that toolkit |
| **Takeover** | A rewritten app updating over the old one and keeping everything |
| **Engine** | The part of Plenty Core with no screens: sync, encryption, backups, rules |
| **Protocol v1** | The exact way phones and the Plenty Connect server talk today |
| **The box** | Plenty Connect's encrypted link, used even over plain http at home |
| **Test vector** | A saved example of a correct input and output, used to check a new implementation matches |
| **Black-box test** | A test that only talks to the server from outside, over HTTP |
