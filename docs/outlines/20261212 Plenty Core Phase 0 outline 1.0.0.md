20261212 · Plenty Core Phase 0 outline · 1.0.0

# Plenty Core, Phase 0: getting ready

**For:** Declan, for a go or changes. **From:** the Plenty Core session in the build session, 12 December 2026, after setting up the Fedora computer.
**Built on:** the plan 1.2.0 §7 (Phase 0), the guide 1.2.0 §12 to §14, and a read-only look at `plenty-connect` and `plenty-apps` on GitHub today.

## 1. The job in one paragraph

Before any real Rust is written, three things have to exist: **test vectors** (known-good examples written by today's Kotlin and Node code, which Rust must match byte for byte), a **black-box server test suite** (today's server tests, changed to talk to a server only over the network, so the same tests can check the Node server and later the Rust one), and a **screen toolkit trial** (the same few screens built in Slint, Dioxus and egui, run on the Pixel 9a, so you can pick one). Nothing an app or the server does changes in Phase 0.

**Done when** (plan §7): the vectors are committed here, the black-box suite passes against the Node server in GitHub Actions, and you've picked a toolkit from the trial report, or stopped the screens part of the plan because none passed.

## 2. Part A: test vectors (in this repo)

**What gets written**, one folder each under `vectors/` (guide §13), with where the old code lives:

| Folder | What it proves | Node (`plenty-connect/src/`) | Kotlin (`plenty-apps/commons/…/plentysoftware/`) |
|---|---|---|---|
| `box/` | The encrypted link: request and answer, with every key and random value given, so the bytes are exact | `box.mjs`, `store.mjs` | `connect/ConnectBox.kt` |
| `signing/` | v1 and v2 signing strings exactly; signatures checked, not reproduced (they're random by design) | `auth.mjs` | `connect/ConnectProtocol.kt`, `ConnectKeys.kt` |
| `share/` | Share strings: in, understood as, written back as | `api.mjs` | `share/Sharing.kt`, `connect/ConnectFamily.kt` |
| `ids/`, `rights/` | Which ids each kind of person may make; who may see, change or delete what | `api.mjs`, `store.mjs` | `connect/ConnectFamily.kt`, `sync/SyncCore.kt` |
| `errors/` | Every problem code and its words | `api.mjs`, `docs/api.md` | `connect/ConnectProblem.kt` |
| `sealing/` | Parcels, the backup lock, the folder-sync file, the mail settings box | `parcels.mjs`, `backup.mjs` | `share/PlentyBackupLock.kt`, `share/PlentyProtect.kt`, `sync/FolderSync.kt` |
| `backup/` | A small backup file and a small Move file, and what's inside | `backup.mjs`, `restore.mjs` | `share/PlentyBackups.kt`, `share/PlentyEverything.kt`, `share/PlentyEverythingZip.kt` |
| `protocol/` | Real requests and answers for every call | Recorded from the black-box suite (Part B) | |

**How:**
- **Two writers.** A Node script in `tools/make-vectors/node/`, run against a checkout of `plenty-connect` (it calls the server's own functions, so nothing is re-typed). A Kotlin unit test in `plenty-apps/commons/src/test/`, next to the ones already there (`ConnectBoxTest.kt`, `ConnectSigningV2Test.kt` and others), that writes the same cases. It runs on the JVM, so it works here on Fedora and in CI.
- **Both must agree.** Each case is written by one side and checked by the other. If Node and Kotlin disagree, I stop, record it in STATUS under Held, and ask you. I don't pick a winner.
- **Made-up data only.** Fixed made-up keys, names and records. Nothing from your real household.
- **Every vector file says where it came from:** the exact `plenty-connect` and `plenty-apps` commits that wrote it. A vector is never edited by hand (rule 8).
- **A small loader in `plenty-testkit`** reads and lists the vectors, so CI proves they're all well-formed. Matching them is Phase 1's job.

## 3. Part B: the black-box server suite (in the `plenty-connect` repo)

**What's there today:** 30 test files, 283 tests, 6,648 lines. They start the server inside the test itself (`makeServer`). Of the 30 files:

| They… | Files | What changes |
|---|---|---|
| use the server's own code (`../src/`) | 24 | Only the client side stays: the box, signing (as a phone does it) |
| read or change its storage directly | 20 | Set up data through the API instead, and check results through the API |
| set the server's clock | 21 | A test-only clock the suite can set over the network |
| fake the server's outgoing web requests (Restock, music, maps) | 11 | Point the server at a small fake web server run by the suite |
| look at its data folder on disk | 21 | Through the API where possible; a short list of disk checks stays Node-only |

**How:** one helper decides where the server is. With `PLENTY_TEST_URL` set, the tests talk to that server over HTTP. Without it, they start the Node server as today, so nothing gets slower or weaker in the meantime. The test-only clock and seeding live behind a start-up setting (`PLENTY_TEST_FIXTURES=1`) that is never set in the Docker image. The Rust server will have to offer the same switch. Any test that can only be done from the inside stays, labelled Node-only, with the reason.

**Done when:** all 283 tests (less the labelled Node-only ones) pass against a running Node server, as a second job in `test.yml`, and the suite has recorded the `protocol/` vectors for Part A.

**Whose job:** this is also step 0 of the Plenty Connect in Rust handover (1.0.1), in the Plenty Connect chat's repo. See question 1.

## 4. Part C: the screen toolkit trial (in this repo, `trial/`)

**The screens, the same in each toolkit, in the Plenty look** (Standard and app layout sheet, Calculator's colours from its card):
1. Plenty Calculator's main screen.
2. A list of 5,000 rows with the top bar, filter chips and bottom bar.
3. A Settings page in the Standard's order, with a dialog and a text box.

**The toolkits** (plan §7): **Slint** first, then **Dioxus** and **egui** for comparison.

**Research first** (about a day, written into the report): each one's current Android support, its screen-reader support on Android (all three now lean on other projects, AccessKit or the web view, and that's the biggest unknown), its licence, and what it needs from the shell. **Dioxus on phones draws its screens inside a web view** (Android's built-in browser engine), not with its own drawing. It's still worth trying for comparison, but you should know before judging it (question 4).

**Measured on the Pixel 9a (Android 17), plus the emulator, for each toolkit:**

| Test | How |
|---|---|
| TalkBack reads and works everything | By hand, against a checklist; you repeat it yourself |
| Follows the phone's text size (to the largest) and bold text | Phone settings, screenshots at each size |
| Keyboard, cursor and text selection in the text box | By hand |
| The 5,000-row list scrolls smoothly | `adb shell dumpsys gfxinfo` frame times |
| Light, dark and true black | Screenshots of each |
| App size | The debug and release APK sizes |
| Build time | Clean build and a one-line change |
| Reaching the shell (notifications, widgets, pickers) | One real notification from each, the rest judged from the docs |

**Out of it comes** a **Screen toolkit trial report** (named `YYYYMMDD Screen toolkit trial report 1.0.0`), with the numbers, screenshots and my recommendation, plus the three trial apps on your phone. **You pick.** If none passes the TalkBack and text-size tests, the report says so plainly and we stop the screens part, as the plan says.

## 5. Order and time

The plan's guess is 2 to 3 weeks of working time. Mine is the same, with Part B the most uncertain (it depends on how many tests need rethinking).

| Week | Part A: vectors | Part B: black-box | Part C: trial |
|---|---|---|---|
| 1 | The folders, both writers, the loader; box, signing, errors, share | The helper and the fixture switch; the first 10 files | Research; Slint built and on the phone |
| 2 | Ids, rights, sealing, backup | The next 20 files | Dioxus and egui built; measurements |
| 3 | Protocol vectors from the suite | Second CI job green against Node | The report; you try the apps and pick |

Pushes go once per batch. At the end, Plenty Core **0.1.0** is released (vectors and the loader), as a beta, when every check is green.

## 6. Downloads I'll ask about along the way (none yet)

| What | Why | Size |
|---|---|---|
| Clone `plenty-connect` (shallow) | The Node writer and Part B | The repo is about 1.1 GB with history; a shallow clone is much less. It has no npm packages to install |
| Clone `plenty-apps` | The Kotlin writer | About 5 MB, plus Gradle's own downloads on the first build (likely 1 to 2 GB, in `~/.gradle`) |
| The toolkits' crates, and Dioxus's command-line tool (`dx`) if needed | Part C | Sizes given when I get there |

## 7. Not in Phase 0

Any real code in `plenty-model`, `-crypto`, `-protocol` (that's Phase 1); any change to the protocol, to a file format or to how an app or the server behaves; iPhone (Android first); the Rust server itself.

## 8. Questions for you

1. **Part B: who does it?** It's step 0 of the Plenty Connect chat's handover, in its repo. (a) I do it here in the build session, on a branch of `plenty-connect`, test files and the test-only switch only, and tell the Plenty Connect chat; or (b) the Plenty Connect chat's own the build session session does it, and I wait for its recorded vectors. I'd suggest **(a)**: it's the same work Phase 0 needs, and it unblocks the Rust server sooner.
2. **The Kotlin writer in `plenty-apps`.** It's one test file (plus a CI step that saves its output), no app change. OK for me to add it on a branch there?
3. **The test-only switch in the Node server** (`PLENTY_TEST_FIXTURES=1`: a settable clock and data seeding, never on in the image). It touches the server's start-up code, though not its behaviour. OK, or should it go past the Plenty Connect chat first?
4. **Dioxus draws inside a web view on phones.** Try it anyway for comparison (my suggestion), or skip it and spend the time on Slint and egui?
5. **The documents say Pixel 6a; the test phone is a Pixel 9a.** I'll put that on the list for the design chat to fix in the next plan and guide versions. Nothing to do now.
