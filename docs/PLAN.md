# The Plenty Rust plan

**Moving Plenty Software onto one Rust core**

Version 1 (draft for Declan's approval) · 10 December 2026 · Plenty Software

> **Status: a plan, not yet approved.** Nothing in here is built until Declan says go. Where a decision is still his to make, it is marked **DECISION**.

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
11. [Decisions Declan needs to make](#11-decisions-declan-needs-to-make)
12. [What Declan does by hand](#12-what-declan-does-by-hand)
13. [Which chat does what](#13-which-chat-does-what)
14. [The documents](#14-the-documents)
15. [Words used in these documents](#15-words-used-in-these-documents)

---

## 1. The plan on one page

1. **Build one Rust library, Plenty Core** (`plentysoftware/plenty-core`). It holds the parts every Plenty product needs and that must behave exactly the same everywhere: Plenty Connect sync, the encrypted link, signing, sealing, backups, phone-to-phone and folder sync, and the shared shapes of the data.
2. **Use it in every new app from the day it's ready.** A new app never writes its own sync, backup or encryption code.
3. **Rewrite the Plenty Connect server in Rust**, on top of the same core. It speaks exactly the same language to phones as today's server, reads the same data folder, and runs from the same Docker image name. Nobody has to rejoin and nothing is converted.
4. **Move the existing apps onto Plenty Core gradually**, one at a time, starting with the simplest. The old Kotlin shared code keeps working the whole time. An app that hasn't moved yet keeps syncing with an app that has.
5. **Move Restock and Plenty Flow** onto it too, so Android, iPhone and the server all run the same sync and backup code.
6. **Retire the old code only when nothing uses it.**

Nothing is switched over in one go. At every step, every released app keeps working with every released server.

---

## 2. What "rewrite in Rust" means here

There are two different jobs inside every app, and the plan treats them differently.

| Part of an app | What it is | What happens to it |
|---|---|---|
| **The engine** | Sync, encryption, signing, backups, import and export, the rules about who can see what, the shapes of records | **Moves to Rust** (Plenty Core). Written once, used on Android, iPhone and the server. |
| **The screens** | Everything people see and touch: bars, buttons, lists, Settings, dialogs, notifications, widgets, the camera, the dialler | **Stays native**: Kotlin on Android, Swift on iPhone. The screens call the Rust engine. |

**Why the screens stay native.** This is a recommendation, and Declan can overrule it (see §11, decision 1):

- Android has no Rust screen toolkit that gives the Plenty look, works with TalkBack and the phone's own text size, and supports widgets, Quick Settings tiles, the lock screen, the default phone app and Android Auto. The apps would look and behave worse, and accessibility (standard §13) would go backwards.
- Several apps are built on other projects' Android code: Fossify (Talk, Calendar, Gallery, Files), Thunderbird (Mail) and CoMaps (Maps, whose engine is C++). Rewriting their screens in Rust means throwing that work away and losing their updates.
- The bugs that have actually cost time (apps and server disagreeing, memory running out on big files, Restock and Plenty Connect not joining) are all in the engine, not the screens. Moving the engine to Rust fixes those. Moving the screens would not.

So "the app is rewritten in Rust" means: **its engine is Plenty Core, and its screens are thin**. Over time more of each app's own logic (Budget's sums, Clock's repeat rules, Recipes' unit conversion) can move into Rust too, app by app, where it earns its keep.

**The server is different: it is rewritten completely in Rust.** It has no native screens. Its web page (HTML and JavaScript that runs in the browser) is kept as it is.

---

## 3. Why do it, and what it costs

**What we get**

- **One implementation instead of three.** Today the same protocol is written in Kotlin (the shared code), JavaScript (the server) and again in Java and TypeScript (Restock). When they disagree, people's phones stop syncing. With one Rust core, the phone and the server run the same code for the encrypted link, signing, record rules and errors.
- **iPhone for free, later.** Rust builds for iPhone. Restock's iPhone app and Plenty Flow get real Plenty Connect sync and backups without a second rewrite in Swift.
- **A smaller, faster, safer server.** One small program with no Node inside, a smaller Docker image, less memory on the NAS, and a language that rules out whole classes of crash and memory bugs.
- **Big files handled properly once.** Streaming, sealing and hashing of large files lives in one tested place.
- **New apps start faster.** Little Joey, Plenty Find and Plenty News get sync, backups and Move by adding one library.

**What it costs**

- **Time.** This is months of work, not weeks (estimates in §7). While it runs, feature work on the apps slows down.
- **A harder build.** Apps will include a compiled Rust library for four kinds of phone processor. We keep that out of each app's build by publishing the library ready-made (§5).
- **Risk during the move.** Two implementations exist side by side for a while. §9 is how we keep them identical.
- **Bigger downloads.** Each app grows by roughly 2 to 4 MB.

**One honest warning about timing.** Little Joey needs to be in testing by mid-January 2027 and trusted before 1 March 2027. Plenty Core will not be proven by then. The plan below does **not** make Little Joey wait for it (see §11, decision 3).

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
                        ┌──────────────────────────────────────────┐
                        │        plenty-core  (Rust, GPL-3.0)       │
                        │  model · crypto · protocol · sync ·       │
                        │  backup · ffi · testkit                   │
                        └───────────────┬──────────────────────────┘
          ┌────────────────────────────┼─────────────────────────────┐
          │                            │                             │
  Android apps (Kotlin screens)   iPhone apps (Swift screens)   Plenty Connect server (Rust)
  through generated Kotlin        through generated Swift       uses the crates directly
  bindings, shipped as an         bindings, shipped as a        one small program in the same
  .aar file                       Swift package                 Docker image name
```

- **Plenty Core** is a Rust "workspace": several small libraries (crates) in one repo. The Core guide (`docs/PLENTY-CORE.md`) describes each one.
- **Bindings** are made by a tool called UniFFI. It reads the Rust code and writes the matching Kotlin and Swift, so a Kotlin screen calls `PlentyCore.sync()` like any Kotlin function.
- **Apps never compile Rust themselves.** Plenty Core's own GitHub Actions build it for every kind of phone and publish a ready-made Android library (`plenty-core-<version>.aar`) and a Swift package with each release. An app names the version it uses, exactly as it names a commit of `plenty-apps` today.
- **The Kotlin shared code (`plenty-apps`) stays**, but shrinks. It keeps everything that is about screens (Settings pages, dialogs, theme, the join screen). Its sync, crypto and backup classes become thin wrappers that call Plenty Core, with the same names and the same functions, so apps don't have to change when it switches over.
- **The server** becomes one Rust program in the `plenty-connect` repo, using Plenty Core's crates. The web page files are served as they are.

---

## 6. The rules for the whole move

These never bend. They are repeated in the Standard and in every handover.

1. **Protocol v1 does not change because of the rewrite.** No new fields, no renamed errors, no "small improvements" slipped in. New features go through `hello.features` as always, and only after the Rust version matches the old one.
2. **Everything on disk stays readable both ways.** The Rust server opens today's `plenty.db` and `keys.json` without converting them, and the Node server can open them again afterwards. The same goes for backup files, Move files, sealed parcels and folder-sync files on phones. No format changes until the old code is retired.
3. **Old and new must work together in every pairing:** old app with new server, new app with old server, old app with new app (phone to phone and folder sync).
4. **The private key never leaves the phone.** Signing stays in the Android Keystore (and the iPhone's Secure Enclave or Keychain). Plenty Core asks the phone to sign; it never holds the key.
5. **One app moves at a time,** and it is released and watched before the next one starts.
6. **Every move can be undone.** An app can go back to the Kotlin engine by changing one line. The server can go back to the Node image by changing its tag.
7. **Tests decide, not opinions.** A piece of Rust replaces a piece of old code only when the shared test files (§9) pass on both.
8. **All the standing rules still apply:** no Claude credit anywhere; commits as Declan Plenty; hold bugs and ideas until "go"; outline before big work; plain Australian English; beta releases go out when checks pass.

---

## 7. The phases

Estimates are working time for one build chat with the GitHub queue as it is now. They are honest guesses, not promises.

### Phase 0: Get ready (about 1 week)

- Declan approves this plan and answers §11.
- Declan creates the repo `plentysoftware/plenty-core` (§12).
- **Write the test vectors.** Small scripts in the current Kotlin and Node code write out known-good examples of everything that must match byte for byte: an encrypted request and answer, a signed request, a sealed parcel, a locked backup, a folder-sync file, share strings and how they are understood, every error and its words. These files become Plenty Core's test data.
- **Make the server's tests black-box.** Today's 30 test files are changed (where needed) so they talk to the server only over HTTP, at an address given to them. The same tests can then be pointed at the Node server or the Rust server.

*Done when:* the vectors are committed in `plenty-core/vectors/`, and the black-box suite passes against the Node server.

### Phase 1: Plenty Core, the foundations (about 3 to 4 weeks)

- `plenty-model`: records, collections, ids, share strings, limits.
- `plenty-crypto`: the encrypted link (box v1), signature strings v1 and v2 and checking them, sealing for parcels, the backup lock, the folder-sync file format.
- `plenty-protocol`: every request and answer, every error code with its plain words, feature names.
- `plenty-testkit`: loads the vectors; a tiny pretend server for tests.

*Done when:* every vector passes; test coverage of these three crates is high (aim for 90% of lines); `cargo clippy` is clean; no `unsafe` code.

### Phase 2: Plenty Core, the client (about 4 to 6 weeks)

- `plenty-sync`: join, hello, push, pull, restore, conflicts, the "soon" sync, settings copy, files by hash with streaming, feature detection, plain-words problems. Then phone-to-phone and folder sync.
- `plenty-backup`: the backup file format, locking, keep-the-newest-8, the server copy.
- `plenty-ffi`: the Kotlin and Swift bindings, the Android `.aar` and Swift package, published by GitHub Actions.

*Done when:* a test Android app joins Declan's real server, syncs a collection both ways, and restores a backup, using only Plenty Core; and the household check passes with one phone on the old engine and one on the new.

### Phase 3: The Rust server (about 6 to 10 weeks, can overlap Phase 2)

Built in the `plenty-connect` repo in a `server/` folder, beside the Node code.

1. The spine: config, `plenty.db`, `keys.json`, the box, signing, `hello`, join, sync, files. Black-box tests for these pass.
2. People, devices, sharing rules, Recently deleted, history, backups, restore, moves.
3. The web page's API (sign-in, two-step, admin pages, downloads, `/api/v1/mine/*`).
4. Each area module: calendar links and public links, parcels, maps, budget, plants, music (Lidarr, Music Assistant, Jellyfin accounts), Home Assistant, app switches.
5. Restock inside the server (see §11, decision 4).
6. Docker image, health check, updates from the web page.

*Done when:* the whole black-box suite passes against the Rust server; a copy of Declan's real data folder opens and every phone in the house syncs against it; and it has run beside the Node server on the NAS as a preview for two weeks with no differences found by the comparison tool (§9).

### Phase 4: First apps on Plenty Core (about 2 to 3 weeks)

- `plenty-apps` gains the wrappers: `ConnectClient`, `ConnectPush`, `ConnectPull`, `ConnectRestore`, `ConnectSync`, `ConnectBox`, `ConnectKeys`, `PlentyBackups`, `PlentySync` keep their names and call Plenty Core underneath, switched on per app by one setting in `gradle.properties` (`plenty.core=true`).
- The first apps switch (order in §8), one at a time, each with a release.

### Phase 5: Everything else moves (about 2 to 4 months, in the background)

- The remaining apps switch in their normal update rounds.
- Restock moves its sync onto Plenty Core on Android, then iPhone.
- Plenty Flow gets Plenty Connect through the Swift package.
- The Rust server becomes the normal image; the Node image stays available for one more release as the way back.

### Phase 6: Retire the old code

- Remove the Kotlin engine code from `plenty-apps` and the Node `src/` from `plenty-connect`, once no released app or server uses them.
- Only now may formats or the protocol change (as protocol v2, with its own plan).

---

## 8. The order the apps move in

Simplest and lowest-risk first. Each must be released and quiet for a few days before the next.

| Order | App | Why here |
|---|---|---|
| 1 | **A test app** inside `plenty-core` | Proves the bindings before any real app depends on them |
| 2 | **Plenty Connect's phone app** | Declan's own tool; exercises join, hello and the admin calls |
| 3 | **Weather** | Syncs two small private records. Almost nothing to break |
| 4 | **Calculator, Camera** | No Plenty Connect: prove backups and Move only |
| 5 | **Clock, To Do, Notes** | Ordinary records, sharing, the recycle bin. Notes adds attachments and locked notes |
| 6 | **Budget, Wallet, Warranty, Recipes, Plants, Voice Recorder** | Files by hash, big files, private-only collections |
| 7 | **Files, Gallery** | Sealed parcels |
| 8 | **Music, Mail, Price Tracker** | Settings-style sync, sealed mail backup |
| 9 | **Calendar, Talk (Phone, Messages, Contacts)** | The most-used and most complicated; go last among Plenty apps |
| 10 | **Maps** | Its own C++ engine and build; needs care |
| 11 | **Restock** (Android, then iPhone) | Its own sync code replaced by Plenty Core |
| 12 | **Plenty Flow** | New Plenty Connect support |

**New apps** (Little Joey, Plenty Find, Plenty News): on Plenty Core from the start **only if** Phase 2 is finished when they begin. See §11, decision 3.

---

## 9. How we know nothing broke

1. **Test vectors** (Phase 0). The old code writes the answers; the new code must produce exactly the same bytes or accept exactly the same input.
2. **The black-box server suite.** One set of tests, run against both servers in GitHub Actions on every push.
3. **The comparison tool** (`plenty-core/tools/compare`). It sends the same requests to a Node server and a Rust server started from the same copy of the data, and reports any difference in the answers (ignoring times and random values). It runs on a copy of Declan's real data during the preview.
4. **Mixed household check.** The family's existing household check, run with every pairing: old app and new server, new app and old server, one phone old and one phone new.
5. **The usual checks for every app release:** unit tests, build, screens (six variants) and household (debug and release). Nothing about the standard's testing rules changes.
6. **Declan's click-test** on his Pixel 6a, with a short list each time.

---

## 10. Risks, and what we do about each

| Risk | How likely | What we do |
|---|---|---|
| The Rust and old code disagree in some small way and a phone stops syncing | Medium | Vectors, black-box suite, comparison tool, one app at a time, one-line way back |
| The Rust server damages the real database | Low, but serious | It runs on a **copy** during the preview. No table changes until the Node server is retired. The nightly backup keeps running. Declan takes a manual backup before the real switch |
| Little Joey is late because it waited for Plenty Core | High if it waits | It doesn't wait (decision 3) |
| Restock inside the server can't run because it's JavaScript | Certain, needs a decision | Decision 4 |
| App builds get slow or break because of Rust | Medium | Apps use a ready-made `.aar`; they never compile Rust |
| The keys can't be used from Rust | Low | The phone signs; Core only asks (rule 4). Proved in Phase 2's test app |
| Other projects' code (Fossify, Thunderbird, CoMaps) is hard to connect | Low | Only the Plenty engine classes change; their screens aren't touched |
| The work drags and two engines have to be kept for a long time | Medium | Phases have "done when" lines; old engine gets fixes only, no new features, from Phase 4 |
| F-Droid listing rules about compiled code | Low | Plenty apps ship from Plenty's own F-Droid repos, built by GitHub Actions from public source, so this is allowed. It would matter only if an app went to the main F-Droid.org repo |
| App downloads get bigger | Certain, small | 2 to 4 MB each; trimmed with size settings in the build |

---

## 11. Decisions Declan needs to make

1. **Screens stay native (Kotlin and Swift), engine in Rust.** Recommended, for the reasons in §2. The other choice, screens in Rust too, would mean rebuilding every screen of every app and losing the Fossify, Thunderbird and CoMaps bases. **Approve, or say otherwise.**
2. **Where the Rust server lives.** Recommended: in the `plenty-connect` repo (`server/`), so the server and its phone app still share one version number and one release. The other choice is its own repo.
3. **Little Joey.** Recommended: build Little Joey now on the existing Kotlin shared code, so it's ready for January, and move it to Plenty Core later, like every other app. The other choice is to make it the first Plenty Core app, which risks the January date.
4. **Restock inside the server.** Today it's Restock's JavaScript server running inside the Node server. Choices:
   - **(a) Recommended to start:** the Rust server starts Restock's Node code as a small helper program inside the same Docker container and passes its requests through. The image keeps Node in it for now. Nothing changes for Restock.
   - **(b) Later:** the Restock chat rewrites the Restock server in Rust on Plenty Core, and it becomes part of the server properly. Then Node leaves the image.
5. **Version numbers.** Recommended: the first Rust server release is **Plenty Connect 0.30.0**, to make the change obvious. Plenty Core starts at **0.1.0**.
6. **Licence for Plenty Core.** Recommended: GPL-3.0, the same as everything else.
7. **Who builds what.** Recommended in §13: a new **Plenty Core chat**, and this (Plenty Connect) chat for the server.

---

## 12. What Declan does by hand

Chats can't create repos or add secrets. These are the exact commands.

**Create the repo** (run on your computer):

```
gh repo create plentysoftware/plenty-core --public --license gpl-3.0 --description "Plenty Core: the Rust library behind every Plenty Software app and the Plenty Connect server (sync, encryption, backups, shared data)"
```

**Let the app repos download the library.** Nothing to do: the `.aar` is published on Plenty Core's public GitHub Releases.

**Before the real server switch (Phase 3, later):** take a manual backup from the server's web page (Server › Backups › Back up now), and keep the Node image tag handy. The handover gives the exact Dockge lines at that point.

---

## 13. Which chat does what

| Chat | Owns | Does in this plan |
|---|---|---|
| **Plenty Core chat** (new) | `plenty-core` | Phases 0 to 2: vectors, the crates, bindings, the `.aar` and Swift package |
| **Plenty Connect chat** | `plenty-connect`, `plenty-apps`, `plenty-fdroid`, websites | Phase 3 (the Rust server), the wrappers in `plenty-apps` (Phase 4), the phone app's move |
| **Each app chat** | its own app | Switches its app on when told, runs its checks, releases |
| **Restock chat** | `Restock`, `restock-server` | Its move in Phase 5; the Restock server decision |
| **Little Joey chat** | `little-joey` | Builds on Kotlin shared code now (if decision 3 is approved) |

A chat never edits another chat's repo. Requests go on a list for the owning chat, as now (standard §15).

---

## 14. The documents

| Document | For | Where it lives |
|---|---|---|
| **The Plenty Rust plan** (this one) | Declan, and every chat, to understand the whole move | `plenty-core/docs/PLAN.md` |
| **The Plenty Software Standard**, edition 2 | Every build chat. How everything is built, looks and reads, now including Plenty Core | `plenty-apps/docs/PLENTY-SOFTWARE-STANDARD.md` |
| **The Plenty Software Standard, public version** | People who want to know what Plenty stands for | plentysoftware.org/standard/ |
| **The Plenty Core guide** | The Plenty Core chat, and any chat building on or moving to Core | `plenty-core/docs/PLENTY-CORE.md` |
| **Plenty Core in plain words** | People, and Declan, who want the idea without the code | `plenty-core/docs/PLENTY-CORE-PLAIN.md` |
| **Plenty Connect in Rust: handover** | The chat that rewrites the server and moves the phone app | `plenty-core/docs/HANDOVER-PLENTY-CONNECT.md` (copied to `plenty-connect/docs/` when work starts) |

---

## 15. Words used in these documents

| Word | Meaning |
|---|---|
| **Rust** | A programming language. Fast like C, but the compiler refuses code with whole classes of memory bugs |
| **Crate** | A Rust library. Plenty Core is several crates in one repo |
| **Workspace** | A repo holding several crates that are built and tested together |
| **Cargo** | Rust's tool for building, testing and fetching crates |
| **Binding / FFI** | The join between Rust and another language. "FFI" means foreign function interface |
| **UniFFI** | The tool that writes the Kotlin and Swift bindings for us |
| **.aar** | An Android library file. Apps add it like any other library |
| **Engine** | The part of an app with no screens: sync, encryption, backups, rules |
| **Protocol v1** | The exact way phones and the Plenty Connect server talk today |
| **The box** | Plenty Connect's encrypted link, used even over plain http at home |
| **Test vector** | A saved example of a correct input and output, used to check a new implementation matches |
| **Black-box test** | A test that only talks to the server from outside, over HTTP |
| **Wrapper** | Old-named Kotlin code that now just calls Plenty Core |
