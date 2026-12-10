# The Plenty Core guide

**The Rust library behind every Plenty Software app and the Plenty Connect server**

Edition 1 (draft) · 10 December 2026 · Plenty Software · repo `plentysoftware/plenty-core` · licence GPL-3.0

> **To the chat reading this:** read §1 to §4 first. Then open only the section your task needs. Where this guide and Declan's message disagree, Declan's message wins. Where this guide and the Plenty Software Standard disagree, the Standard wins on how Plenty products look, read and behave, and this guide wins on how Rust code is written. **Build nothing until Declan says go.**

---

## Contents

**Part A: Understand it**
1. [What Plenty Core is](#1-what-plenty-core-is)
2. [The rules that never bend](#2-the-rules-that-never-bend)
3. [What goes in Core, and what never does](#3-what-goes-in-core-and-what-never-does)
4. [The crates](#4-the-crates)

**Part B: Build it**
5. [The repo, the tools and the commands](#5-the-repo-the-tools-and-the-commands)
6. [How Rust is written here](#6-how-rust-is-written-here)
7. [plenty-model: the shared data](#7-plenty-model-the-shared-data)
8. [plenty-crypto: keys, the box, signing and sealing](#8-plenty-crypto-keys-the-box-signing-and-sealing)
9. [plenty-protocol: requests, answers and errors](#9-plenty-protocol-requests-answers-and-errors)
10. [plenty-sync: the client engine](#10-plenty-sync-the-client-engine)
11. [plenty-backup: backups and Move](#11-plenty-backup-backups-and-move)
12. [plenty-ffi: the bindings for Kotlin and Swift](#12-plenty-ffi-the-bindings-for-kotlin-and-swift)
13. [plenty-testkit and the test vectors](#13-plenty-testkit-and-the-test-vectors)
14. [Testing and continuous checks](#14-testing-and-continuous-checks)
15. [Versions and releases](#15-versions-and-releases)

**Part C: Use it**
16. [Starting a new app on Plenty Core](#16-starting-a-new-app-on-plenty-core)
17. [Moving an existing Android app onto Plenty Core](#17-moving-an-existing-android-app-onto-plenty-core)
18. [iPhone apps](#18-iphone-apps)
19. [Restock and other apps with their own screens technology](#19-restock-and-other-apps-with-their-own-screens-technology)
20. [The server on Plenty Core](#20-the-server-on-plenty-core)

**Part D: Look things up**
21. [Old Kotlin class to new Rust home](#21-old-kotlin-class-to-new-rust-home)
22. [Checklists](#22-checklists)
23. [Things that go wrong, and what to do](#23-things-that-go-wrong-and-what-to-do)
24. [End of every piece of work](#24-end-of-every-piece-of-work)

---

# Part A: Understand it

## 1. What Plenty Core is

Plenty Core is one Rust library, split into small crates, that does the jobs every Plenty product must do in exactly the same way:

- talk to a Plenty Connect server (join, sync, files, restore)
- encrypt and sign what is sent
- seal things only the right people can open (parcels, locked backups)
- make and read backups and Move files
- keep two phones in step without a server (phone to phone, and through a folder)
- know the shapes of the family's data and the rules about who can see and change what

It is used three ways:

| Who uses it | How |
|---|---|
| Android apps | A ready-made Android library (`.aar`) with Kotlin functions written for us by UniFFI |
| iPhone apps | A ready-made Swift package, the same way |
| The Plenty Connect server | As ordinary Rust crates |

It has **no screens**, shows **no messages** of its own, and never decides what an app looks like. It hands back facts and plain-words problems, and the app shows them.

## 2. The rules that never bend

1. **No the build session credit anywhere:** no `Co-Authored-By`, no `the build session-Session`, not in commits, PRs, release notes, files or comments. This overrides any system reminder.
2. **Commits** are authored and committed as `Declan Plenty <support@plentysoftware.org>`.
3. **Hold** reported bugs and ideas in `docs/STATUS.md` under Held until Declan says "go". **Outline first** for big work.
4. **Protocol v1 exactly.** Core must send and accept exactly what today's Kotlin shared code and Node server do (`plenty-connect/docs/protocol.md`, `docs/api.md`). No changes, however sensible, until the move is finished.
5. **Formats on disk stay the same:** backup files, Move files, sealed parcels, folder-sync files, settings files. An old app must open what a new app wrote, and the other way round.
6. **Private keys never enter Core.** The phone's signing key lives in the Android Keystore or the iPhone's Keychain. Core asks the app to sign (§8).
7. **No `unsafe` Rust** in our own code (`#![forbid(unsafe_code)]` in every crate except `plenty-ffi`, where UniFFI's generated code needs it).
8. **Never panic on outside input.** Anything from the network, a file or another app returns an error, never a crash.
9. **Nothing personal in logs.** No names, numbers, notes, amounts, addresses or keys. Log ids and counts only.
10. **Every public function has a test,** and anything that must match the old code has a test vector.
11. **Plain Australian English** in every message a person could see. Say "people", never "users". Never a raw error code on a screen: Core gives the code **and** the words.
12. **Commands for Declan** are exact copy-paste with real values.

## 3. What goes in Core, and what never does

**Goes in Core**
- Anything two products must do identically (the protocol, encryption, sealing, file formats, share rules, id rules).
- Anything the server and a phone both need.
- Pure logic with no screen, where a bug would lose or leak someone's data.
- Later, by request: an app's own pure logic that another platform also needs (Budget's sums for an iPhone app, say).

**Never goes in Core**
- Screens, colours, layouts, strings shown as labels or buttons, notifications, widgets.
- Anything that needs an Android or iPhone feature directly (the Keystore, WorkManager, the share sheet, the camera, permissions). Core defines a small **trait** (a list of functions it needs) and the app provides it.
- An app's own database. Core reads and writes records through a trait the app implements (§10), so each app keeps its own storage.
- Other projects' code (Fossify, Thunderbird, CoMaps).
- Anything used by one app only, with no second platform in sight.

If you're unsure, ask: *"Would a second implementation of this, on another platform, be able to disagree with the first and hurt someone's data?"* If yes, it belongs in Core.

## 4. The crates

Each crate depends only on the ones above it in this table.

| Crate | What it holds | Depends on | Used by |
|---|---|---|---|
| `plenty-model` | Collections, records, ids, share strings, limits, app keys | nothing of ours | everything |
| `plenty-crypto` | The box, signature strings, checking signatures, sealing, the backup lock, hashing, random | model | protocol, sync, backup, server |
| `plenty-protocol` | Every request and answer as Rust types, every error code with its words, feature names | model, crypto | sync, server |
| `plenty-sync` | The client: join, hello, push, pull, restore, files, settings copy, phone-to-phone, folder sync | model, crypto, protocol | ffi |
| `plenty-backup` | Backup and Move file formats, the keep-8 rule, the server copy | model, crypto | ffi, server (for restore) |
| `plenty-ffi` | The UniFFI layer: what Kotlin and Swift can call | sync, backup | Android and iPhone apps |
| `plenty-testkit` | Loads test vectors; a pretend server; helpers | all | tests only |

The server (`plenty-connect/server`, see the handover) uses `plenty-model`, `plenty-crypto`, `plenty-protocol` and `plenty-backup`. It never uses `plenty-sync` or `plenty-ffi`.

---

# Part B: Build it

## 5. The repo, the tools and the commands

```
plenty-core/
  Cargo.toml              the workspace: lists the crates, shared settings and lints
  rust-toolchain.toml     the exact Rust version everyone uses
  the working notes               short rules, loaded by every chat
  LICENSE                 GPL-3.0
  README.md
  SECURITY.md
  crates/
    plenty-model/  plenty-crypto/  plenty-protocol/
    plenty-sync/   plenty-backup/  plenty-ffi/  plenty-testkit/
  vectors/                test vectors, written by the old Kotlin and Node code (§13)
  tools/
    compare/              sends the same requests to two servers and reports differences
    make-vectors/         the scripts that write the vectors from the old code
  android/                the Gradle project that packs the .aar, and the test app
  apple/                  the Swift package and the test app
  docs/
    PLAN.md  PLENTY-CORE.md  PLENTY-CORE-PLAIN.md  HANDOVER-PLENTY-CONNECT.md  STATUS.md
  .github/workflows/
    check.yml             fmt, clippy, tests, vectors (every push)
    android.yml           builds the .aar for four processor types
    apple.yml             builds the Swift package
    release.yml           tags and publishes
```

**Commands** (this workspace has Rust and can reach crates.io, so unlike the Android apps, Core builds and tests here):

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Run all three before every push. A push with any of them failing is never made.

**The Android library** is built only in GitHub Actions (it needs the Android NDK): `cargo ndk` builds for `arm64-v8a`, `armeabi-v7a`, `x86_64` and `x86`, UniFFI writes the Kotlin, and Gradle packs `plenty-core-<version>.aar`. Results go to the `ci-results` branch like every Plenty repo:

```
git fetch origin +ci-results:refs/remotes/origin/ci-results
git show origin/ci-results:check/latest.md
```

## 6. How Rust is written here

- **Edition 2021, stable Rust only.** The version is pinned in `rust-toolchain.toml`. Raising it is its own small change.
- **Lints** are set once in the workspace `Cargo.toml` and every crate inherits them: `unsafe_code = "forbid"`, `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic` and `clippy::indexing_slicing` as `deny` outside tests.
- **Errors:** each crate has one error enum made with `thiserror`. No `anyhow` in library crates. Every error that can reach a person maps to a `Problem` (§9) with a code and plain words.
- **No `unwrap()` or `expect()`** outside tests. Use `?`.
- **Dependencies are few and well known.** A new one needs a line in the pull request saying why. Agreed set:

| Job | Crate |
|---|---|
| JSON and data shapes | `serde`, `serde_json` |
| Errors | `thiserror` |
| P-256 keys, ECDH, ECDSA | `p256`, `ecdsa` (RustCrypto) |
| AES-256-GCM | `aes-gcm` |
| HKDF, SHA-256, HMAC | `hkdf`, `sha2`, `hmac` |
| Password stretching (whatever the old backup lock uses; read the Kotlin first) | `pbkdf2` or the matching RustCrypto crate |
| Random | `rand_core` with `getrandom` |
| Wiping secrets from memory | `zeroize` |
| Base64url, hex | `base64`, `hex` |
| HTTP for the client | `ureq` (small, blocking) with `rustls`; no OpenSSL |
| Zip files (backups) | `zip` |
| Bindings | `uniffi` |
| Server only (in `plenty-connect`) | `tokio`, `axum`, `rusqlite` (bundled SQLite) |

- **`cargo deny`** runs in CI: only licences that fit GPL-3.0, and no crate with a known security advisory.
- **Secrets** (derived keys, passphrases) live in types that wipe themselves (`zeroize`) and never implement `Debug` or `Display`.
- **Big data is streamed.** Anything over 8 MB (the family's `PlentyFiles.BIG`) is read and written a piece at a time. No function takes a whole large file as one block of memory.
- **Time and randomness are passed in** (a `Clock` and a random source), so tests are exact.
- **Blocking by default.** `plenty-sync` is written as plain blocking code and the app calls it from a background thread (WorkManager on Android). This keeps the bindings simple. The server uses async (`tokio`) in its own repo.
- **Comments say why, not what.** Every public item has a doc comment with one example.
- **Names** follow the protocol's own words (`rev`, `share`, `hello`, `box`), so code and `protocol.md` read alike.

## 7. plenty-model: the shared data

The source of truth today is `plenty-connect/src/store.mjs` (`COLLECTIONS`, `PRIVATE_ONLY`), `src/apps.mjs` and the "What's in a record" table in `docs/protocol.md`. Port from those, not from memory.

**What it defines**

- `Collection`: every collection the server knows, with its label and whether it is private-only. Names match `^[a-z][a-z0-9]{0,30}$`. Today's list includes: `contacts`, `calls`, `messages`, `calendars`, `events`, `notes`, `todo`, `places`, `tracks`, `settings`, `alarms`, `recordings`, `weather`, `mailsettings`, `wallet`, `recipes`, `mealplan`, `warranties`, `photoshares`, `planthomes`, `plants`, `budget`, `pricetracker` and the rest in `COLLECTIONS`. Private-only: `weather`, `mailsettings`, `budget`, `pricetracker`, `settings`.
- `AppKey`: each app (`talk`, `phone`, `calendar`, … `restock`, `pricetracker`, `littlejoey`), its Android id and the collections it uses (from `apps.mjs` and the Kotlin `PlentyApps`).
- `RecordId` and the id rules: `dev_xxxxxxxx.<n>` (a phone's own), `per_xxxxxxxx.<…>` and `<app>-per_xxxxxxxx` (one per person), `household.<…>` (admins), `ha.`, `ha_`, `link_` (the server only). `__proto__`, `constructor` and `prototype` are never ids.
- `Share`: the share string, parsed and written back exactly:
  - `private`
  - `household`, `household:view`
  - `people:<id>=edit,<id>=view`
  - `household:view;<id>=edit`
  - the older forms `people:<id>,<id>` and a trailing `:view`, which are read and rewritten in the new form.
- `Change`: `{ c, id, base, share, deleted, data, owner? }`, and `Record` as the server returns it (with `rev`, `by`, `gone`).
- **Rights:** given a person and a record, can they see it, change it, delete it, re-share it. Includes "things inside things" (an event follows its calendar, a to-do its list, a note its folder, a place its list, a contact its group).
- `Limits`: 1000 changes per send, 500 per read by default, note length, 8 MB streaming line, parcel sizes (2 GB each, 10 GB waiting per person, 7 days), backups kept.

**How record data is held.** The `data` of a record stays a JSON object (`serde_json::Value`) at this level, with **typed views** for the collections Core itself must understand (settings copy, parcels, calendars for rights). Core must never drop a field it doesn't know: a newer app's extra fields pass through untouched. Explicit `null` clears a field; a missing field is left as it was.

## 8. plenty-crypto: keys, the box, signing and sealing

Everything here must match today's code bit for bit. Each item has vectors (§13).

**The phone's identity key (P-256)**
- Made in the Android Keystore or the iPhone Keychain. **Core never sees the private key.**
- Core defines the trait and the app implements it:

```rust
/// Implemented by the app. On Android this calls the Keystore.
pub trait DeviceKey: Send + Sync {
    /// The public key, SPKI DER.
    fn public_spki(&self) -> Vec<u8>;
    /// ECDSA P-256 / SHA-256 signature over `message`, DER encoded.
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, KeyError>;
}
```

**The box (the encrypted link), v1**
- For each request: a new P-256 key pair, ECDH with the server's long-term key, then HKDF-SHA256 with salt = phone key SPKI followed by server key SPKI, giving two AES-256-GCM keys with `info` = `plenty-connect-box-v1 request` and `plenty-connect-box-v1 answer`.
- Header `X-Plenty-Box: v1 <phone's new key, SPKI, base64url>`. Body = `iv (12) | tag (16) | ciphertext`. Empty bodies stay empty. Every answer, errors included, is encrypted.
- Before joining, the phone checks `base64url(sha256(server key))` equals the `k` in the QR code.
- Core provides both halves: `seal_request` / `open_answer` for clients, `open_request` / `seal_answer` for the server.

**Signing**
- Header: `Authorization: PlentyConnect1 d=<device id>, t=<unix ms>, n=<16 to 48 character nonce>, s=<signature>, v=2`.
- Version 2 signs: `plenty-connect-v2\n<METHOD>\n<path with query>\n<t>\n<n>\n<base64url(sha256(plain body))>\n<box>`, where `<box>` is the `X-Plenty-Box` header exactly as sent, or `-` when there is none. For a map upload the body hash is the `X-Content-SHA256` header's value.
- Version 1 (first six lines, starting `plenty-connect-v1`) is still **accepted by the server** under the rules in `protocol.md`. Core's client **always sends version 2** when the server lists it.
- Core builds the string and calls `DeviceKey::sign`. The server half checks signatures, the 10-minute clock rule and nonce reuse.

**Sealing** (port from the Kotlin; read the code, then write vectors before writing Rust)
- Parcels: `plenty-gallery/.../parcels/Parcel.kt` and Plenty Files' copy (the same format).
- The backup lock: `share/PlentyBackupLock.kt`, `share/PlentyProtect.kt`.
- Folder sync files and phone-to-phone: `sync/SyncCrypto.kt`, `sync/SyncFolderFile.kt`.
- Mail's sealed settings: `plenty-mail/.../MailBackup.kt`.

**Other**
- `sha256` of files by streaming; base64url without padding; constant-time comparison for secrets.
- `ConnectTrust`'s pinned keys (added in shared code for 0.22.0): port as is.

## 9. plenty-protocol: requests, answers and errors

- One Rust type per call in `protocol.md` and `api.md`, with `serde` names matching the JSON exactly. Unknown fields in an answer are ignored, never an error.
- `Hello`: who I am, the household's people, addresses, `rev`, `restore`, `features`, `collections`, `limits`, `signing`.
- **Features** are a set of strings. Core offers `server.has("settings-copy")`. **Core never compares version numbers.** Today's names: `weather`, `mailsettings`, `parcels`, `ha-control`, `music-accounts`, `nowplaying`, `links`, `history-names`, `call-notes`, `keep-left-out`, `feed-expiry`, `container-delete`, `budget`, `parcel-limits`, `parcel-share-body`, `budget-receipt-photos`, `pricetracker`, `app-switches`, `public-links`, `settings-copy`, `restock-join`, `mine`.
- **`Problem`**: every refusal becomes one value with a `code` and `words`:

```rust
pub struct Problem {
    pub code: ProblemCode,      // Taken, TooBig, Full, PrivateOnly, LinkAddress, UnknownCollection,
                                // AppOff, Box, UpdateApp, NameTaken, Slow, Clock, Replay, Removed,
                                // Auth, ViewOnly, NoteTooLong, ServerNeedsUpdate, Offline, Other(String)
    pub words: String,          // the server's own `message` when it sent one, else Core's words
    pub what_to_do: Option<String>,
}
```

- The words come from the Kotlin `ConnectProblem` (copy them exactly) and the server's `message`. The server's `message` always wins when present.
- A 404 for a route, or a missing feature, becomes `ServerNeedsUpdate` with "Your Plenty Connect server needs an update."

## 10. plenty-sync: the client engine

**The shape.** The app owns its data and its settings. Core owns the conversation with the server. They meet at three traits the app implements:

```rust
/// The app's own records, however it stores them.
pub trait SyncSource: Send + Sync {
    fn collections(&self) -> Vec<Collection>;
    /// Everything changed on this phone since `mark` (Core keeps the mark).
    fn changed_since(&self, collection: &Collection, mark: u64) -> Result<Vec<Change>, SourceError>;
    /// A change from the server to apply here. Deletes go to the app's recycle bin.
    fn apply(&self, record: &Record) -> Result<(), SourceError>;
    /// Files: open one to send, and save one that arrived (both streamed).
    fn open_file(&self, hash: &FileHash) -> Result<Box<dyn Read + Send>, SourceError>;
    fn save_file(&self, hash: &FileHash, data: &mut dyn Read) -> Result<(), SourceError>;
    /// True for anything marked "on this phone only": it never leaves.
    fn stays_here(&self, change: &Change) -> bool;
}

/// Small durable key-value storage for Core's own bookkeeping (marks, the server's key, addresses).
pub trait Ledger: Send + Sync { /* get, put, remove */ }

/// The phone's key (see §8).
pub trait DeviceKey: Send + Sync { /* ... */ }
```

**What Core then does for the app**

| Job | Notes |
|---|---|
| Join | From a QR link or a join-once code. Fetches `/api/v1/box`, checks the fingerprint, joins over the box, stores the server's key and both addresses |
| Home and away | Tries the home address, then the away one, and remembers what worked |
| Hello | Features, people, limits, what can be restored |
| Push | Up to 1000 changes a send, `base` revs, `lastWins` where the app asks; conflicts handed back to the app or resolved last-change-wins as the app chooses |
| Pull | Pages with `since` and `more` until done; `gone: "unshared"` removes the local copy |
| Restore | After a reinstall or on a new phone: take things back (`restore`, `POST /api/v1/move`) |
| Files | By hash; streamed above 8 MB; resumed where the server allows |
| Settings copy | The app's registered settings as one private record `<app>-<personId>` in `settings`, when the server has `settings-copy` and the app hasn't turned it off |
| Soon | "Sync a few seconds after a change": Core says when; the app schedules it |
| Problems | Every refusal as a `Problem` with plain words; what's waiting to be sent is kept |
| Leave | This app, or every Plenty app on the phone |
| Phone to phone | Pairing by QR code with a 6-digit check, encrypted over Wi-Fi |
| Folder sync | One encrypted file per phone in a folder kept in step by Nextcloud, Syncthing or similar |

**What stays in Kotlin:** scheduling (WorkManager), the join and pairing screens, the family door between apps (a signature-protected content provider), notifications, and reading the QR code.

**Never sent,** whatever the app passes in: anything `stays_here` says yes to, passwords, tokens, keys.

## 11. plenty-backup: backups and Move

- The backup file: the same zip layout and names as `share/PlentyEverythingZip.kt` and `PlentyData.kt` write today, locked with the backup password by the same method as `PlentyBackupLock.kt`.
- Scheduled backups: Core decides **what** to keep (the newest 8) and builds the file; the app decides **when** (WorkManager) and **where** (the folder the person picked).
- The server copy: sent when the file is 8 MB or less and the person turned it on.
- Imports are checked before anything is applied: known keys, the right types, sane values. A bad file is refused with plain words and never crashes. A protected setting is never switched off by an import (`PlentySettingsFile.protect` rules, ported from `PlentySettingsRules.kt`).
- Move to a new phone: the same encrypted Wi-Fi exchange as today's `PlentyTransferActivity` and `PlentyLan`, with the screens left in Kotlin.

## 12. plenty-ffi: the bindings for Kotlin and Swift

- UniFFI's "proc-macro" style: Rust types and functions are marked with `#[uniffi::export]` and friends, and the Kotlin and Swift files are generated. Nobody writes binding code by hand.
- **The surface is small and stable.** Kotlin sees a handful of objects (`PlentyCore`, `ConnectSession`, `BackupFile`, `Problem`) and the traits to implement (`DeviceKey`, `SyncSource`, `Ledger`), which UniFFI calls "callback interfaces".
- **Records cross the boundary as JSON text** for `data`, plus typed fields for the envelope (`collection`, `id`, `rev`, `share`, `deleted`). This avoids a binding change every time an app adds a field.
- **Nothing blocks the main thread.** Every call that can touch the network or disk is documented as "call from a background thread".
- **Errors** cross as a Kotlin exception carrying the `Problem`.
- **Package names:** Kotlin `org.plentysoftware.core`; Swift module `PlentyCore`.
- **Size:** release builds use `opt-level = "z"`, link-time optimisation, one codegen unit, `panic = "abort"` and stripped symbols.
- The Android library is published as `plenty-core-<version>.aar` on GitHub Releases, with its SHA-256 in the release note. Apps download that exact file and check the hash in their build.

## 13. plenty-testkit and the test vectors

A **vector** is a JSON file holding inputs and the exact right output, written by the **old** code. If the old Kotlin and the old Node code agree on it, it is the truth.

```
vectors/
  box/            request and answer, with all keys given, so the result is exact
  signing/        v1 and v2 strings and signatures (checked, not reproduced: ECDSA is random)
  share/          share strings: in, understood as, written back as
  ids/            which ids each kind of person may make
  rights/         person + record + parent -> see / change / delete
  errors/         every code and its words
  sealing/        parcels, backup lock, folder-sync file, mail settings box
  backup/         a small real backup file and what's in it
  protocol/       real requests and answers for every call, recorded from the Node server's tests
```

- `tools/make-vectors/` holds the scripts that write them: a Node script run in `plenty-connect`, and a small Kotlin test in `plenty-apps` that writes files in CI.
- Each crate's tests load its vectors through `plenty-testkit`. A vector is never edited by hand to make a test pass. If Rust disagrees with a vector, Rust is wrong.
- `plenty-testkit` also has a small pretend server (in memory) for `plenty-sync` tests.

## 14. Testing and continuous checks

| Check | When | What |
|---|---|---|
| `cargo fmt --check` | every push | formatting |
| `cargo clippy -D warnings` | every push | lints, including the no-unwrap rules |
| `cargo test --workspace` | every push | unit tests and vectors |
| `cargo deny check` | every push | licences and security advisories |
| Property tests (`proptest`) | every push | share strings and ids survive a round trip; no input makes a parser panic |
| Fuzzing (`cargo fuzz`) | weekly | the box opener, the backup reader, every parser of outside data |
| Against the real server | every push | `plenty-sync` joins and syncs with the Node server started from `plenty-connect` (and later the Rust one) |
| Android `.aar` | every push to `main` and work branches | builds for four processor types; the test app runs on an emulator and syncs |
| Swift package | every push to `main` | builds; the test app's tests run |
| Coverage | every push | reported; aim for 90% of lines in model, crypto and protocol |

Push once per batch, not after every small change. The GitHub queue is shared across the organisation.

## 15. Versions and releases

- **Semantic versions.** While at 0.x: a change apps must react to raises the middle number (0.2.0); anything else raises the last (0.1.1). The binding surface is listed in `docs/API.md`, and a change to it is always called out in the release note.
- **Release:** raise `version` in the workspace `Cargo.toml`, write `.github/release-note.md` in plain words, run the three commands in §5, fast-forward `main` when every check is green. `release.yml` tags `v<version>` and publishes the `.aar`, the Swift package and their hashes as "**Plenty Core <version> (beta)**". Confirm with `git ls-remote --tags origin`.
- Beta (0.x) releases go out as soon as every check passes, without waiting for Declan.
- **Core never breaks an app:** apps pin an exact version. A new Core changes nothing for an app until that app raises its pin.

---

# Part C: Use it

## 16. Starting a new app on Plenty Core

Follow the Standard's §4 (designs, repo, layout, signing) first. Then:

1. Use the newest `plenty-apps` (it brings Plenty Core with it) and set `plenty.core=true` in `gradle.properties`.
2. Ask the Plenty Connect chat for your collection and app entry (Standard §9 and §15). One collection per app, with a `kind` in each record.
3. Write your records as plain data classes with a `toJson` and `fromJson`. Keep unknown fields.
4. Implement `SyncSource` for your store: `collections`, `changed_since`, `apply`, the two file functions and `stays_here`.
5. Register it: `PlentySync.register(this, source)` (phone to phone and folder) and `ConnectSync.register(this, source)` (Plenty Connect). These names are the Kotlin wrappers; they call Core.
6. Register your settings file with `PlentySettingsFile.addFile(...)`, and mark this phone's own keys `phoneOnly`. Settings then travel by themselves.
7. Add backups: `PlentyBackups.rows(this) { screen.draw() }` and `PlentyBackups.schedule(this)`.
8. Check `hello.features` for anything newer than the baseline. Never compare versions.
9. Show every `Problem` with a Plenty dialog: its words, and what to do.
10. Tests: your source's round trip (send, wipe, restore, compare); the household check; the screens check.

## 17. Moving an existing Android app onto Plenty Core

The app's code should hardly change, because the wrapper classes in `plenty-apps` keep their names. The move is mostly switching and proving.

1. **Read** the app's `docs/STATUS.md` and its `the working notes`. Note anything that app does its own way (Maps' engine settings, Mail's sealed backup, Talk's call notes).
2. **Move the shared code** to the commit that has the wrappers (the Plenty Connect chat names it).
3. **Switch on:** `plenty.core=true` in `gradle.properties`.
4. **Find direct uses** of anything that no longer exists as before: `rg "ConnectBox|ConnectKeys|SyncCrypto|PlentyBackupLock" app/`. Replace with the wrapper calls the shared code's notes list.
5. **Run the app's unit tests,** then push the branch for build, screens and household.
6. **Run the mixed household check:** this app on Core with the others on the old engine, and the reverse.
7. **Check a backup both ways:** a backup made by the last release restores in the new build, and one made by the new build restores in the last release.
8. **Release** as a normal beta. The release note says "Now runs on Plenty Core" in one plain line, and nothing else changes for people.
9. **Way back:** `plenty.core=false` and a new release. Use it without hesitating if anything looks wrong.
10. **Tell the Plenty Core chat** anything the wrappers lacked. Never work around a gap inside the app.

## 18. iPhone apps

- Add the Swift package from Plenty Core's release.
- Implement `DeviceKey` with a Keychain or Secure Enclave P-256 key, `Ledger` with a small file or `UserDefaults`, and `SyncSource` over the app's store.
- Scheduling uses `BGTaskScheduler`. Everything else is as §16.
- The family door between apps is Android-only. On iPhone each app joins with its own QR code or code, as Restock does today.

## 19. Restock and other apps with their own screens technology

Restock's screens are TypeScript, with a Java layer on Android and Swift on iPhone. It uses Plenty Core **through those native layers**: the TypeScript calls the same native plugin it calls today, and the plugin calls Plenty Core's Kotlin or Swift bindings. Restock's own server conversation (`/api/v3`) is Restock's, and stays in Restock until the Restock chat decides to move it.

## 20. The server on Plenty Core

See `HANDOVER-PLENTY-CONNECT.md`. In short: the server uses `plenty-model` (collections, ids, shares, rights), `plenty-crypto` (the box's server half, checking signatures, sealing it must check) and `plenty-protocol` (the request and answer types, and errors). Because both sides use the same types, a mismatch becomes a compile error instead of a phone that won't sync.

---

# Part D: Look things up

## 21. Old Kotlin class to new Rust home

All paths are under `plenty-apps/commons/src/main/kotlin/org/plentysoftware/`.

| Kotlin today | Rust home | What stays in Kotlin |
|---|---|---|
| `connect/ConnectProtocol.kt` | `plenty-protocol` | nothing |
| `connect/ConnectBox.kt` | `plenty-crypto::boxv1` | nothing |
| `connect/ConnectKeys.kt` | `plenty-crypto` (signature strings) | the Keystore key, behind `DeviceKey` |
| `connect/ConnectTrust.kt` | `plenty-crypto` | nothing |
| `connect/ConnectClient.kt` | `plenty-sync::client` | a wrapper with the same functions |
| `connect/ConnectPush.kt`, `ConnectPull.kt`, `ConnectRestore.kt`, `ConnectPieces.kt` | `plenty-sync` | wrappers |
| `connect/ConnectSync.kt` | `plenty-sync` (what and when) | WorkManager scheduling |
| `connect/ConnectSettingsCopy.kt` | `plenty-sync::settings_copy` | reading the settings file |
| `connect/ConnectProblem.kt` | `plenty-protocol::Problem` | showing it in a dialog |
| `connect/ConnectFamily.kt`, `family/PlentyFamily.kt` | not moved | the door between apps is Android's |
| `connect/ConnectJoinActivity.kt`, `ConnectAutoJoinActivity.kt`, `ConnectWelcomeBack.kt` | not moved | screens |
| `connect/PlentyCalendarBridge.kt`, `FamilyContacts.kt` | not moved | Android content providers |
| `sync/SyncCore.kt`, `SyncLedger.kt`, `PhoneSync.kt`, `FolderSync.kt`, `SyncFolderFile.kt`, `SyncCrypto.kt`, `FileRef.kt` | `plenty-sync::local` | wrappers; pairing screens |
| `sync/PlentySyncSource.kt`, `SettingsSource.kt` | the `SyncSource` trait | the app's implementation |
| `share/PlentyBackups.kt` | `plenty-backup` (what to keep, the file) | WorkManager, the folder picker, the Settings rows |
| `share/PlentyBackupLock.kt`, `PlentyProtect.kt` | `plenty-crypto::lock` | nothing |
| `share/PlentyEverything.kt`, `PlentyEverythingZip.kt`, `PlentyData.kt`, `PlentyChunks.kt`, `PlentyFiles.kt` | `plenty-backup` | file pickers |
| `share/PlentyLan.kt`, `PlentyTransferActivity.kt` | `plenty-backup::transfer` (the exchange) | the screens, finding the other phone |
| `share/SendOnce.kt`, `ShareSheet.kt`, `Sharing.kt`, `PlentyVCard.kt` | not moved for now | Android sharing |
| `security/PlentyZip.kt`, `PlentyInbound.kt` | `plenty-backup` (safe zip reading, import checks) | intent checks |
| `settings/PlentySettingsFile.kt`, `PlentySettingsRules.kt` | rules in `plenty-backup::settings` | the file itself (SharedPreferences) |
| `settings/*` (pages), `ui/*`, `theme/*`, `bin/*` | not moved | all screens and look |

## 22. Checklists

**Before any push to plenty-core**
- [ ] `cargo fmt --all`, `cargo clippy ... -D warnings`, `cargo test --workspace` all pass here.
- [ ] No `unwrap`, `expect`, `panic!` or `unsafe` outside tests and `plenty-ffi`'s generated code.
- [ ] New outside-data parser? It has a property test and a fuzz target.
- [ ] Must match old code? It has a vector written by the old code.
- [ ] Nothing personal can reach a log.
- [ ] Commit is by Declan Plenty, with no credit lines.

**Before a Plenty Core release**
- [ ] Every check green, including the Android test app syncing with the real server code.
- [ ] `docs/API.md` matches the binding surface; changes are in the release note.
- [ ] Version raised; release note in plain words; `docs/STATUS.md` updated (under 40 lines).

**Before an app's first release on Plenty Core**
- [ ] Steps 1 to 7 of §17 done.
- [ ] Mixed household check passed both ways.
- [ ] Backups cross-restore with the previous release.
- [ ] `plenty.core=false` still builds (the way back works).

## 23. Things that go wrong, and what to do

| What you see | Likely cause | Do this |
|---|---|---|
| The server answers 401 `auth` to Core but not to the old code | The signed string differs by one character (often the path's query order, or the box header's spacing) | Print both strings in a test, compare with the `signing/` vectors |
| 400 `box` | The request wasn't encrypted, or the header format is off | Compare with the `box/` vectors |
| The answer can't be opened | Wrong HKDF salt order or `info` text | Salt is phone SPKI then server SPKI; `info` is exact (§8) |
| 401 `clock` | The phone's time is more than 10 minutes out | Show the server's words; nothing to fix in Core |
| A field disappears after a round trip | A typed struct dropped unknown fields | Keep `data` as JSON; never rebuild it from a struct |
| `UnsatisfiedLinkError` on Android | The `.aar` lacks that processor type, or was stripped by the app's packaging rules | Check the four ABIs are in the `.aar`; check the app's `packaging` block |
| The app freezes on sync | A Core call was made on the main thread | Call from a background thread |
| A backup from the new build won't open in the old one | A format changed | Stop. That breaks rule 5. Fix Core to write the old format |
| `cargo deny` fails | A new dependency's licence or an advisory | Replace the crate or pin a fixed version; say why in the pull request |

## 24. End of every piece of work

1. Update `docs/STATUS.md` (under 40 lines): version, what's released, Held, Next, open questions.
2. Wrap-up for Declan: what was released (version and changes), what's held, what to click-test first, and the lists for other chats (Plenty Connect chat, app chats), even if empty.
