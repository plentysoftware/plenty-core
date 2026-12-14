20261214 · Plenty Core guide · 1.5.0

# The Plenty Core guide

**The Rust library every Plenty Software app and the Plenty Connect server are built on**

Edition 1 · 10 December 2026 · Plenty Software · repo `plentysoftware/plenty-core` · licence GPL-3.0

> **To the chat reading this:** read §1 to §4 first. Then open only the section your task needs. Where this guide and Declan's message disagree, Declan's message wins. Where this guide and the Plenty Software Standard disagree, the Standard wins on how Plenty products look, read and behave, and this guide wins on how Rust code is written. Big pieces of work still start with an outline and Declan's go.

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
12. [plenty-store, plenty-ui and plenty-shell: storage, screens and the system](#12-plenty-store-plenty-ui-and-plenty-shell-storage-screens-and-the-system)
13. [plenty-testkit and the test vectors](#13-plenty-testkit-and-the-test-vectors)
14. [Testing and continuous checks](#14-testing-and-continuous-checks)
15. [Versions and releases](#15-versions-and-releases)

**Part C: Use it**
16. [Starting a new app in Rust](#16-starting-a-new-app-in-rust)
17. [Rewriting an existing app in Rust](#17-rewriting-an-existing-app-in-rust)
18. [iPhone](#18-iphone)
19. [Restock, Mail, Maps and other special cases](#19-restock-mail-maps-and-other-special-cases)
20. [The server on Plenty Core](#20-the-server-on-plenty-core)

**Part D: Look things up**
21. [Old Kotlin class to new Rust home](#21-old-kotlin-class-to-new-rust-home)
22. [Checklists](#22-checklists)
23. [Things that go wrong, and what to do](#23-things-that-go-wrong-and-what-to-do)
24. [End of every piece of work](#24-end-of-every-piece-of-work)
25. [Where the work happens: design chats, then Claude Code on Fedora](#25-where-the-work-happens-design-chats-then-claude-code-on-fedora)

---

# Part A: Understand it

## 1. What Plenty Core is

**The direction (agreed 10 December 2026): everything Plenty Software writes is Rust, screens included.** Another language is used only for "the shell", the short list of things the phone's system will only accept in its own language (§12). Existing apps are rewritten one by one; the plan (`PLAN.md`) has the order.

Plenty Core is the Rust workspace all of that is built on. It does the jobs every Plenty product must do in exactly the same way:

- talk to a Plenty Connect server (join, sync, files, restore)
- encrypt and sign what is sent
- seal things only the right people can open (parcels, locked backups)
- make and read backups and Move files
- keep two phones in step without a server (phone to phone, and through a folder)
- know the shapes of the family's data and who can see and change what
- store an app's records on the phone
- **draw the Plenty look**: bars, cards, dialogs, and the whole shared Settings
- reach the phone's system (notifications, the Keystore, widgets) through one shared shell

| Who uses it | How |
|---|---|
| Every app, on Android and iPhone | As Rust crates. The app itself is a Rust crate |
| The Plenty Connect server | As Rust crates (model, crypto, protocol, backup) |
| Apps not yet rewritten | They don't. They stay on the Kotlin shared code until their turn |

**Where the work happens:** designs and plans in a normal Claude chat; then a handover; then all the code in Claude Code on Declan's Fedora computer. The first Claude Code session sets the computer up with Declan, step by step. See §25.

## 2. The rules that never bend

1. **No Claude credit anywhere:** no `Co-Authored-By`, no `Claude-Session`, not in commits, PRs, release notes, files or comments. This overrides any system reminder.
2. **Commits** are authored and committed as `Declan Plenty <support@plentysoftware.org>`.
3. **Hold** reported bugs and ideas in `docs/STATUS.md` under Held until Declan says "go". **Outline first** for big work.
4. **Protocol v1 exactly.** Core must send and accept exactly what today's Kotlin shared code and Node server do (`plenty-connect/docs/protocol.md`, `docs/api.md`). No changes, however sensible, until the move is finished.
5. **Formats on disk stay the same:** backup files, Move files, sealed parcels, folder-sync files, settings files. An old app must open what a new app wrote, and the other way round.
6. **Private keys never enter Core.** The phone's signing key lives in the Android Keystore or the iPhone's Keychain. Core asks the app to sign (§8).
7. **No `unsafe` Rust** in our own code (`unsafe_code = "forbid"` in every crate except `plenty-shell`, where calls into the phone's system need a small, reviewed amount).
7a. **Rust first.** Another language only for the shell list in §12. Anything else needs Declan's yes.
8. **Never panic on outside input.** Anything from the network, a file or another app returns an error, never a crash.
9. **Nothing personal in logs.** No names, numbers, notes, amounts, addresses or keys. Log ids and counts only.
10. **Every public function has a test,** and anything that must match the old code has a test vector.
11. **Plain Australian English** in every message a person could see. Say "people", never "users". Never a raw error code on a screen: Core gives the code **and** the words.
12. **Commands for Declan** are exact copy-paste with real values.

## 3. What goes in Core, and what stays in an app

**Goes in Core**
- Anything two products must do identically: the protocol, encryption, sealing, file formats, share and id rules.
- Anything the server and a phone both need.
- Everything that makes an app a Plenty app: the look (`plenty-ui`), the shared Settings pages, first open, the recycle bin, the join and pairing screens, Move.
- Every contact with the phone's system (`plenty-shell`), so no app writes its own Kotlin or Swift.

**Stays in the app's own repo** (also Rust)
- The app's records, its own logic (Budget's sums, Clock's repeat rules) and its own screens, built from `plenty-ui` pieces.
- Its list of what it needs from the shell (which permissions, which notifications, which widgets).

**Never in Core**
- One app's private logic, unless a second app needs it.

**A gap found while building an app** (Declan, 13 December 2026): if it's something other apps would also need, fix it in Core first, with tests; release a new Core version (§15); then carry on with the app on that version. Never patch the same shared problem inside more than one app.
- Other projects' code copied in. Use their published crates, credited, with licences that fit GPL-3.0 (§6, "Crates from other people").

If you're unsure where something goes, ask: *"Would two apps doing this differently confuse someone, or hurt their data?"* If yes, it belongs in Core.

## 4. The crates

Each crate depends only on the ones above it in this table.

| Crate | What it holds | Depends on | Used by |
|---|---|---|---|
| `plenty-model` | Collections, records, ids, share strings, limits, app keys | nothing of ours | everything |
| `plenty-crypto` | The box, signature strings, checking signatures, sealing, the backup lock, hashing, random | model | protocol, sync, backup, server |
| `plenty-protocol` | Every request and answer as Rust types, every error code with its words, feature names | model, crypto | sync, server |
| `plenty-sync` | The client: join, hello, push, pull, restore, files, settings copy, phone-to-phone, folder sync | model, crypto, protocol | apps |
| `plenty-backup` | Backup and Move file formats, the keep-8 rule, the server copy | model, crypto | apps, server (for restore) |
| `plenty-store` | An app's storage on the phone (SQLite): records, revs, the recycle bin, "on this phone only", files by hash | model | apps |
| `plenty-shell` | The one shared non-Rust layer per platform and its Rust side: the Keystore, notifications, alarms, scheduling, permissions, pickers, widgets, system roles | model | apps |
| `plenty-ui` | The Plenty look as Rust components, and the shared screens: Settings, first open, join, pairing, Move, recycle bin | model, crypto (App lock's hashes), protocol, sync, backup, store, shell | apps |
| `plenty-testkit` | Loads test vectors; a pretend server; helpers | all | tests only |

The server (`plenty-connect/server`, see the handover) uses `plenty-model`, `plenty-crypto`, `plenty-protocol` and `plenty-backup`. It never uses `plenty-sync`, `plenty-store`, `plenty-ui` or `plenty-shell`.

---

# Part B: Build it

## 5. The repo, the tools and the commands

```
plenty-core/
  Cargo.toml              the workspace: lists the crates, shared settings and lints
  rust-toolchain.toml     the exact Rust version everyone uses
  CLAUDE.md               short rules, loaded by every chat
  LICENSE                 GPL-3.0
  README.md
  SECURITY.md
  crates/
    plenty-model/  plenty-crypto/  plenty-protocol/
    plenty-sync/   plenty-backup/  plenty-store/
    plenty-ui/     plenty-shell/   plenty-testkit/
  vectors/                test vectors, written by the old Kotlin and Node code (§13)
  tools/
    compare/              sends the same requests to two servers and reports differences
    make-vectors/         the scripts that write the vectors from the old code
  android/                the shared Android shell (Kotlin, as small as possible) and the app template
  apple/                  the shared iPhone shell (Swift) and the app template
  trial/                  the screen toolkit trial (Phase 0)
  docs/
    PLAN.md  PLENTY-CORE.md  PLENTY-CORE-PLAIN.md  HANDOVER-PLENTY-CONNECT.md  STATUS.md
  .github/workflows/
    check.yml             fmt, clippy, tests, vectors (every push)
    android.yml           builds the sample app for four processor types and runs it on an emulator
    apple.yml             builds the sample app for iPhone
    release.yml           tags and publishes
```

**Commands** (this workspace has Rust and can reach crates.io, so unlike the Android apps, Core builds and tests here):

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Run all three before every push. A push with any of them failing is never made.

**Android builds** run only in GitHub Actions (they need the Android NDK): `cargo ndk` builds for `arm64-v8a`, `armeabi-v7a`, `x86_64` and `x86`, and Gradle packs the app with the shell. Results go to the `ci-results` branch like every Plenty repo:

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
| Screens | the toolkit chosen by the Phase 0 trial (Slint is the first candidate) |
| The phone's storage | `rusqlite` (bundled SQLite) |
| Calling Android and iPhone | `jni`, `ndk`; `objc2` |
| Server only (in `plenty-connect`) | `tokio`, `axum`, `rusqlite` (bundled SQLite) |

**Crates from other people** (Declan, 12 December 2026). Every app is our own code, written from scratch; no other app's code is ever copied in. Apps (and Core) may use other people's published Rust crates wherever they help, as long as each one:
- has a licence that fits GPL-3.0 and no known advisory (`cargo deny`);
- builds for Android (and iPhone, for later), in release mode at a sensible size;
- is wrapped so its errors become our `Problem`s, outside input can't crash the app, and nothing personal reaches a log;
- is credited in the app's About and README;
- is named in the app's outline with why, and covered by Declan's go on it. Prefer pure Rust when it's as good; a crate that wraps C or C++ is allowed, and the outline says so.

Crates to try first for the heavy jobs (test each on a real phone before choosing; the outline records the result):

| Job | Apps | Try first |
|---|---|---|
| Speech to text | Voice Recorder | `whisper-rs` (wraps whisper.cpp, reads FUTO's models as they are); a pure-Rust Whisper (Candle) to compare |
| Reading text in pictures | Camera, Recipes, Budget, Files | `ocrs` (pure Rust, early but improving); Tesseract through a crate to compare |
| Running an image model | Plants (identify, diagnose), Camera (processing) | `tract` or `rten` (pure Rust) |
| Email | Mail | `async-imap`, `mail-parser`, `mail-builder`, `lettre` (SMTP) |
| Barcodes and QR codes | Wallet, Camera, Files | a pure-Rust reader and writer (for example `rxing`) |
| Audio and video | Music, Voice Recorder, Gallery | `symphonia` (decoding); the phone's own encoders and players through the shell where Rust has none |
| PDF | Files, Camera, Recipes | `lopdf` or `pdf-writer` |
| Maps | Maps | the CoMaps engine (C++), kept and called from Rust |

- **`cargo deny`** runs in CI: only licences that fit GPL-3.0, and no crate with a known security advisory.
- **Secrets** (derived keys, passphrases) live in types that wipe themselves (`zeroize`) and never implement `Debug` or `Display`.
- **Big data is streamed.** Anything over 8 MB (the family's `PlentyFiles.BIG`) is read and written a piece at a time. No function takes a whole large file as one block of memory.
- **Time and randomness are passed in** (a `Clock` and a random source), so tests are exact.
- **Blocking by default.** `plenty-sync` is written as plain blocking code and runs on a background thread, never the screen's thread. The server uses async (`tokio`) in its own repo.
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
- `plenty-crypto` defines the trait and `plenty-shell` implements it:

```rust
/// Implemented by plenty-shell. On Android this calls the Keystore.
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

**The shape.** The app owns its data. `plenty-sync` owns the conversation with the server. They meet at these traits. `plenty-store` implements `SyncSource` and `Ledger` for any app that uses it, so most apps write none of this:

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

**What the shell does for it:** scheduling (WorkManager), the family door between apps (a signature-protected content provider), notifications and the camera for QR codes. The join and pairing **screens** are Rust, in `plenty-ui`.

**Never sent,** whatever the app passes in: anything `stays_here` says yes to, passwords, tokens, keys.

## 11. plenty-backup: backups and Move

- The backup file: the same zip layout and names as `share/PlentyEverythingZip.kt` and `PlentyData.kt` write today, locked with the backup password by the same method as `PlentyBackupLock.kt`.
- Scheduled backups: `plenty-backup` decides **what** to keep (the newest 8) and builds the file; the shell runs it on schedule (WorkManager) and reaches the folder the person picked. One backup is `plenty_backup::schedule::run` (written whole, locked when there's a backup password, then the oldest beyond 8 removed); the password is kept by `plenty_shell::secret` (0.10.3).
- The server copy: sent when the file is 8 MB or less and the person turned it on.
- Imports are checked before anything is applied: known keys, the right types, sane values. A bad file is refused with plain words and never crashes. A protected setting is never switched off by an import (`PlentySettingsFile.protect` rules, ported from `PlentySettingsRules.kt`).
- Move to a new phone: the same encrypted Wi-Fi exchange as today's `PlentyTransferActivity` and `PlentyLan`, with its screens in `plenty-ui`.

## 12. plenty-store, plenty-ui and plenty-shell: storage, screens and the system

_An app without Plenty Connect (Calculator) passes `connect: false` to `settings::move_page` and offers parts with `plenty_backup::everything::offered(parts, false)`: a Move never brings in Plenty Connect details or opens a join (`connect_after`)._

_An app's own fetch from the internet (Calculator's currency rates, later Weather and Fuel Prices) uses `plenty_sync::http::fetch(url, max_bytes)`: https only, up to 3 https redirects, a size limit, the same TLS as Plenty Connect (0.10.1); with hard limits, `fetch_limited(url, FetchLimits, headers)`: a connect limit with IPv6 and IPv4 raced, a limit on the whole fetch, a size limit, plain-words `FetchError` (branch `weather-core`). A plain TCP conversation (Weather's FTP) uses `plenty_sync::socket::Socket`; map tiles `plenty_sync::tiles`._

### plenty-store

- One SQLite file per app, through `rusqlite`. Tables for records (collection, id, rev, share, deleted, data as JSON, changed mark), files by hash, and Core's own bookkeeping.
- Built in: the 30-day recycle bin, "on this phone only", unknown fields kept, and the `SyncSource` and `Ledger` traits for `plenty-sync`.
- An app adds typed views and its own indexes on top. It never bypasses the store to write records.
- **Takeover readers.** Built in `plenty_store::takeover` (14 Dec): `read_prefs` reads Android's `shared_prefs/*.xml` into typed values, `settings_file` turns them into the Kotlin settings file's JSON (so they go through the settings rules), `read_bin` reads the Kotlin bin (`files/plenty_recycle_bin.json`), `read_left` reads an app's folder. Old files are only read, never changed. The app's own data (Room, its own files) still needs each app's own reader. For each app being rewritten, a small reader that opens the old Kotlin version's data (its Room or SQLite database, its files, its SharedPreferences) and brings it across. Written from the old app's code, tested against real old databases.

### plenty-ui

The Plenty Software Standard's §5 to §8 and §13, as code. An app's screens are made **only** from these pieces. The rules (what shows, what's chosen, the words) are plain Rust in `crates/plenty-ui/src/`, tested on the computer; the pieces are Slint in `crates/plenty-ui/ui/plenty.slint`. As built (0.8.0 and after):

| Piece | What |
|---|---|
| `PlentyWindow` | The window: the safe area, and Back (closes a dialog or page; closes the app on the main screen) |
| `TopBar`, `BottomBar`, `SearchBar`, `IconButton` | Bars in the app colour with curved corners; the screen's icons, the Settings gear always last |
| `Card`, `Row`, `Chip`, `Button`, `MainAction`, `Switch`, `SwitchRow`, `TextBox`, `SectionTitle` | The building blocks, all 48dp targets, labelled for screen readers. `Row` takes an icon (tinted in the accent); `Chip` can say whose it is ("Sarah: View") |
| `Dialog`, `Choice`, `PlentyMenu`, `ColourPicker` | The shared dialogs (main button filled in the accent, Cancel outlined); the ⋮ menu (a card under the ⋮, ticks, red for the dangerous one); the colour wheel |
| `PasswordFields` | A new password typed twice inside a `Dialog` (the backup password, a protected file), its problems from `plenty_ui::protect::check`: at least 8 characters, the same twice (the Kotlin `PlentyProtect.askPassword`; 0.10.3) |
| `SelectBar`, `BarAction` | The top bar while choosing several things in a list (Standard §5.3): close, "3 selected", then the list's actions; shown in place of its `TopBar`, Back stops choosing (0.10.3; first in Calculator's History) |
| `LockScreen`, `lock_glue!` | App lock exactly as today's apps (Fossify's lock): the PIN pad (1 to 9, C, 0, ✓), the 3 × 3 pattern drawn with a finger, the fingerprint through Android's prompt (`plenty_shell::biometric`), tabs only while setting one; `plenty_ui::lock` for the rules (carried over from `Prefs`, Lock after, 3 wrong then 5 seconds' wait) and `plenty_crypto::applock` for today's hashes. An app adds `lock_glue!(Window)`, the `lock-*` properties, the screen over everything, and calls `open_lock` at start and on Android's Start when `Lock::locks` (0.10.3) |
| `Dialog` and the keyboard | While the on-screen keyboard is up, a `Dialog` sits above it (its inside scrolls if need be), from `PlentyTheme.keyboard`, which `PlentyWindow` keeps from Slint's `virtual-keyboard-position` and `-size` (0.10.3) |
| `Message`, `ActionAndMessage` | The short "done" line with Undo, which goes by itself; the main action moves up out of its way |
| `EmptyScreen`, `FirstOpen`, `RecycleBin` | The screens every app has. First open (`first_open.rs`): one screen for an app with nothing to set up (`one_screen`: the promise, Start fresh, Bring in a backup, the privacy link), or the steps: Welcome, the privacy promise, then "Use Plenty Connect?" when another Plenty app here is already joined (one tap, no QR code), a backup, then joining with a QR code. The bin is in the Settings sub-page style: a header card, Bring it back on each item, Empty bin in red behind a dialog |
| `SettingsPage`, `SettingsList` | The whole shared Settings in the Standard's fixed order, with search, a message spot, and each main row's icon; the app adds only its own sections (`settings::App`) |
| `JoinScreen`, `QrCode`, `SendOnceDialog`, `ShareSheet` | Joining Plenty Connect, pairing and Move (with QR codes), Send once, and "Where it's kept and who sees it" |
| `ModePicker` | "Switch to": a full-screen picker from the title, with search, recent ones and groups (`picker.rs`); `TopBar`'s `switcher` puts the ⏷ after the title that opens it |
| `AnswersCard`, `Stepper`, number boxes | A tool screen's pieces (`tools.rs`): answers that copy when tapped, a − and + stepper, `TextBox` with the decimal keyboard read by `tools::number` in the region's marks |
| `Theme` | Light, Dark, True black (the default for new installs); the app colour and accent; Same colours in every Plenty app; Style, Corners, Spacing; the Accessibility settings |
| `shared::Shared`, `shared::Nav`, `slint_glue!` (0.10.0) | The shared settings read and written in the Kotlin `Prefs` keys (takeover, settings files and Move agree); the Settings controller (page stack, search, choice dialogs, every shared page; the app adds only its own pages, built with `settings::make`'s rows from its own words); and the macros an app calls once after `slint::include_modules!()`: `slint_glue!` for `apply_theme` and `settings_sections`, and `colour_glue!` for the colour wheel (`open_colour`, `wire_colour`). No app copies this glue |
| `actions` (0.10.2) | What a shared Settings row does, as plain rules: Help, Source code, What's new, Privacy, Licence, Made by (links); Version (copy); Send feedback (an email with the app, version and Android version); Android's own settings pages; Reset all settings (asked first). The app performs the answer through its phone glue |
| `when` (0.10.0) | Lists by date: Today, Yesterday, Earlier this week, then the month; the time ("6:50 pm" or 18:50) and the day ("Thursday 10 December") from the phone's offset |
| `Region`, `Words` | Units, currency (and `currency_sign`: $, €, £…, and `currency_name`), dates (the old `PlentyRegion`); every shared word: `words/en.json` is exactly the Kotlin's (checked), `words/core.json` holds newer words from the Standard and design handovers, never replacing a Kotlin one |
| Icons (`ui/icons/`, `icons::svg`) | Today's 27 Settings row icons, converted from the Kotlin (`tools/icons/convert.py`, checked), plus Plenty Core's own: Send feedback as an outline, a paintbrush (Make it yours), a ruler (Format), a one-colour Plenty Connect logo, a six-tooth gear. See `ui/icons/README.md` |

Rules:
- **Never draw your own bar, dialog, menu or Settings page.** If a piece is missing, it's added to `plenty-ui` first, with tests, and released (§3, "A gap found while building an app").
- Sizes, colours and corners come from `Theme`. Nothing is hard-coded in an app.
- Every piece must pass the Standard's accessibility rules on a real phone with TalkBack before it's released.
- The toolkit underneath is chosen by the Phase 0 trial (see `PLAN.md`). `plenty-ui` hides it: apps use `plenty-ui` types only, so the toolkit can be changed later without rewriting apps.
- **If the toolkit falls short** (in the trial or later), the design changes to fit it, rather than leaving Rust: say what change (a simpler layout, a different control) would make it pass, and take that to a design chat. A non-Rust screen is the last resort, and only with Declan's say-so.

### plenty-shell

The only non-Rust code, written once and shared. The allowed list:

| The system needs | The shell provides |
|---|---|
| Entry points (activity, services, receivers, providers) | Tiny classes that hand straight to Rust |
| Keystore and Keychain | `DeviceKey`: make the key, give its public half, sign |
| Notifications, alarms, exact timers, foreground services | A `Notify` and `Schedule` interface for Rust |
| Background work | WorkManager on Android, `BGTaskScheduler` on iPhone |
| Permissions | Ask, with the plain reason the app supplies |
| Pickers, the share sheet, the camera for QR codes | `Pick`, `ShareOut`, `ScanCode` |
| Widgets, Quick Settings tiles, launcher shortcuts | `PlentyWidget` draws the app's layout from Rust's `WidgetView`; `PlentyTile` and shortcuts open the app at a place (`widget::opened_at`). An app keeps its old shortcut ids so pinned ones keep working |
| System roles (default phone, messaging, camera; Android Auto) | The smallest class that satisfies each role |
| The family door between Plenty apps | The signature-protected content provider (`status`, `code`, `join`, `leave`, `sync`, `resync`), the same as the Kotlin one, so Kotlin apps and Rust apps join each other |

Rules:
- An app's repo holds **no Kotlin or Swift of its own** beyond a manifest and a generated stub. If an app needs something the shell lacks, it's added to the shell for everyone first, with tests, and released (§3).
- The shell never holds logic or words. It passes things through.
- Each shell call is listed in `docs/SHELL.md` with why it can't be Rust.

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
| Android sample app | every push to `main` and work branches | builds for four processor types; runs on an emulator, syncs, and passes the screens check |
| iPhone sample app | every push to `main` | builds; its tests run |
| Accessibility | every `plenty-ui` change | each piece has a label, role and 48dp target (automatic), plus TalkBack on a real phone before release |
| Coverage | every push | reported; aim for 90% of lines in model, crypto and protocol |

Push once per batch, not after every small change. The GitHub queue is shared across the organisation.

## 15. Versions and releases

- **Semantic versions.** While at 0.x: a change apps must react to raises the middle number (0.2.0); anything else raises the last (0.1.1). What apps may use is listed in `docs/API.md`, and a change to it is always called out in the release note.
- **Release:** raise `version` in the workspace `Cargo.toml`, write `.github/release-note.md` in plain words, run the three commands in §5, fast-forward `main` when every check is green. `release.yml` tags `v<version>` and publishes "**Plenty Core <version> (beta)**". Apps pin that tag. Confirm with `git ls-remote --tags origin`.
- Beta (0.x) releases go out as soon as every check passes, without waiting for Declan.
- **Core never breaks an app:** apps pin an exact version. A new Core changes nothing for an app until that app raises its pin.
- **Apps keep up** (Declan, 13 December 2026): when Core changes, the apps already built on it are brought up to the new version (raise the pin, run the app's checks, release), so no app is left on an old Core with a problem that's been fixed.

---

# Part C: Use it

## 16. Starting a new app in Rust

Follow the Standard's §4 first (designs, colours, the repo, signing). Then:

1. Copy the app template from `plenty-core/android` and `apple`. Set the app ID, name, colours and version.
2. Pin Plenty Core to an exact version in `Cargo.toml`.
3. Ask the Plenty Connect chat for your collection and app entry (Standard §9 and §15). One collection per app, with a `kind` in each record.
4. Define your records as Rust types with `serde`, keeping unknown fields (`#[serde(flatten)] extra`).
5. Open a `plenty-store` for them. Sync, the recycle bin and backups then work without more code.
6. Call `plenty_ui::slint_glue!(YourWindow)` after `slint::include_modules!()`, keep a `shared::Shared` and a `shared::Nav`, and build your screens from `plenty-ui`: a `Frame` with your tabs, your lists and detail screens, and your own Settings sections handed to `Settings`.
7. Tell the shell what you need: permissions with plain reasons, notification kinds, widgets.
8. Check `hello.features` for anything newer than the baseline. Never compare versions.
9. Tests: your logic; store round trip (send, wipe, restore, compare); the screens check (six variants); the household check.
10. First-release checklist: Standard §16.

## 17. Rewriting an existing app in Rust

One app at a time, in the plan's order. **A rewrite is not a feature release.**

1. **The inventory.** Read the old app's code and write `docs/REWRITE.md`: every screen, every setting (with its key and default), every feature, every permission, every notification, widget and shortcut, every import and export format, everything it syncs, and where it keeps its data on the phone. This list is the definition of done.
2. **The outline for Declan:** the inventory, anything that needs the shell, anything `plenty-ui` lacks, how long, how much effort. Wait for go.
3. **Records and store.** Rust types that read and write exactly the records the old app syncs (compare with real records from the server).
4. **The takeover reader** for the old app's local data, with tests against real old databases.
5. **Logic,** ported with the old app's unit tests ported alongside.
6. **Screens** from `plenty-ui`, checked side by side against the old app's screenshots in all six variants.
7. **Same identity:** the same app ID, signing key, name and icon; a higher version code; and the same oldest Android it runs on (today's apps: Android 8.0, API 26, which plenty-shell supports from 0.10.2; `phone::sdk` tells Rust the phone's version). Also the old class names of its main activity (an `activity-alias`), widget and tile (one-line stubs extending `PlentyWidget` and `PlentyTile`), its shortcut ids, and the old extra name for where to open (`widget::opened_at`): Android drops a placed widget, an added tile or a home-screen icon whose class has gone.
8. **The takeover test** (plan §9): install the last Kotlin release, fill it, update to the Rust build, compare everything. Old data is left untouched for 30 days.
9. **Mixed household check:** this app in Rust with the family still on Kotlin, and the server old and new.
10. **Backups cross-restore:** the old release's backup opens in the Rust app, and the Rust app's backup opens in the old release.
11. **Tick every line of the inventory.** Anything missing is finished or agreed with Declan before release.
12. **Release** as a normal beta. Note: "Rewritten in Rust on Plenty Core. Everything is where it was."
13. **Keep the last Kotlin release published** as the way back.

## 18. iPhone

- The same app crate builds for iPhone with the iPhone shell (`apple/`).
- The key lives in the Keychain; scheduling uses `BGTaskScheduler`.
- The family door between apps is Android-only. On iPhone each app joins with its own QR code or code.
- **Android first.** An app's iPhone version comes only once its Android app is working well and at **1.0.0 or later**, and Declan gives a separate go. iPhone-only documentation is written then, when it's needed. Plenty Flow and Restock are the exceptions (already on iPhone).

## 19. Restock, Mail, Maps and other special cases

- **Restock** is rewritten as one Rust app for Android and iPhone. No feature is ever removed (themes and holiday animations included): they are moved to the right place and made to look right. Its own server conversation (`/api/v3`) is ported as it is, and the Restock server is rewritten in Rust after.
- **Mail** gets **our own email engine** (Declan, 12 December 2026): accounts, IMAP, SMTP, message storage, search and sync written by us, on Rust email crates for the protocols and message parsing (§6). Nothing is taken from Thunderbird or K-9 except as a guide to what they do. This is its own research and outline, and never starts without Declan's go.
- **Maps** keeps the CoMaps map engine (C++), called from Rust (Declan, 12 December 2026). Everything around it, every screen included, is our own Rust code; Organic Maps' Android app code is not copied.
- **Voice Recorder, Camera, Plants, Recipes and Budget** use existing Rust crates for transcription, text reading and image models (§6).
- **Talk** needs the system roles for the default phone and messaging app in the shell.
- **Camera** and **Music** lean on system features (the camera, playback, Android Auto) through the shell.

## 20. The server on Plenty Core

See `HANDOVER-PLENTY-CONNECT.md`. In short: the server uses `plenty-model` (collections, ids, shares, rights), `plenty-crypto` (the box's server half, checking signatures, sealing it must check) and `plenty-protocol` (the request and answer types, and errors). Because both sides use the same types, a mismatch becomes a compile error instead of a phone that won't sync.

---

# Part D: Look things up

## 21. Old Kotlin class to new Rust home

All paths are under `plenty-apps/commons/src/main/kotlin/org/plentysoftware/`.

| Kotlin today | Rust home | Left for the shell |
|---|---|---|
| `connect/ConnectProtocol.kt` | `plenty-protocol` | nothing |
| `connect/ConnectBox.kt` | `plenty-crypto::boxv1` | nothing |
| `connect/ConnectKeys.kt` | `plenty-crypto` (signature strings) | the Keystore key, behind `DeviceKey` |
| `connect/ConnectTrust.kt` | `plenty-crypto` | nothing |
| `connect/ConnectClient.kt` | `plenty-sync::client` | nothing |
| `connect/ConnectPush.kt`, `ConnectPull.kt`, `ConnectRestore.kt`, `ConnectPieces.kt` | `plenty-sync` | nothing |
| `connect/ConnectSync.kt` | `plenty-sync` (what and when) | WorkManager scheduling |
| `connect/ConnectSettingsCopy.kt` | `plenty-sync::settings_copy` | reading the settings file |
| `connect/ConnectProblem.kt` | `plenty-protocol::Problem` | nothing (`plenty-ui` shows it) |
| `connect/ConnectFamily.kt`, `family/PlentyFamily.kt` | `plenty-shell` (the door's logic in Rust) | the content provider itself |
| `connect/ConnectJoinActivity.kt`, `ConnectAutoJoinActivity.kt`, `ConnectWelcomeBack.kt` | `plenty-ui` | nothing |
| `connect/PlentyCalendarBridge.kt`, `FamilyContacts.kt` | `plenty-shell` | the content providers |
| `sync/SyncCore.kt`, `SyncLedger.kt`, `PhoneSync.kt`, `FolderSync.kt`, `SyncFolderFile.kt`, `SyncCrypto.kt`, `FileRef.kt` | `plenty-sync::local` | finding the other phone (Wi-Fi, the camera) |
| `sync/PlentySyncSource.kt`, `SettingsSource.kt` | the `SyncSource` trait, done by `plenty-store` | nothing |
| `share/PlentyBackups.kt` | `plenty-backup` (what to keep, the file) | WorkManager, the folder picker |
| `share/PlentyBackupLock.kt`, `PlentyProtect.kt` | `plenty-crypto::lock` | nothing |
| `share/PlentyEverything.kt`, `PlentyEverythingZip.kt`, `PlentyData.kt`, `PlentyChunks.kt`, `PlentyFiles.kt` | `plenty-backup` | file pickers |
| `share/PlentyLan.kt`, `PlentyTransferActivity.kt` | `plenty-backup::transfer` (the exchange) | finding the other phone |
| `share/SendOnce.kt`, `ShareSheet.kt`, `Sharing.kt`, `PlentyVCard.kt` | `plenty-backup` (formats), `plenty-ui` (screens) | the share sheet |
| `security/PlentyZip.kt`, `PlentyInbound.kt` | `plenty-backup` (safe zip reading, import checks) | intent checks |
| `settings/PlentySettingsFile.kt`, `PlentySettingsRules.kt` | rules in `plenty-backup::settings` | nothing (settings live in `plenty-store`; the takeover reader reads the old file) |
| `settings/*` (pages), `ui/*`, `theme/*`, `bin/*` | `plenty-ui`, `plenty-store` (the bin) | nothing |

## 22. Checklists

**Before any push to plenty-core**
- [ ] `cargo fmt --all`, `cargo clippy ... -D warnings`, `cargo test --workspace` all pass here.
- [ ] No `unwrap`, `expect`, `panic!` or `unsafe` outside tests and `plenty-shell`'s reviewed system calls.
- [ ] New outside-data parser? It has a property test and a fuzz target.
- [ ] Must match old code? It has a vector written by the old code.
- [ ] Nothing personal can reach a log.
- [ ] Commit is by Declan Plenty, with no credit lines.

**Before a Plenty Core release**
- [ ] Every check green, including the Android test app syncing with the real server code.
- [ ] `docs/API.md` lists what apps may use; changes are in the release note.
- [ ] Version raised; release note in plain words; `docs/STATUS.md` updated (under 40 lines).

**Before a rewritten app's first release**
- [ ] Every line of `docs/REWRITE.md` ticked.
- [ ] Takeover test passed, including on a copy of real data.
- [ ] Mixed household check passed both ways.
- [ ] Backups cross-restore with the last Kotlin release.
- [ ] Screens match side by side in all six variants; accessibility checked with TalkBack.
- [ ] The last Kotlin release is still published.

## 23. Things that go wrong, and what to do

| What you see | Likely cause | Do this |
|---|---|---|
| The server answers 401 `auth` to Core but not to the old code | The signed string differs by one character (often the path's query order, or the box header's spacing) | Print both strings in a test, compare with the `signing/` vectors |
| 400 `box` | The request wasn't encrypted, or the header format is off | Compare with the `box/` vectors |
| The answer can't be opened | Wrong HKDF salt order or `info` text | Salt is phone SPKI then server SPKI; `info` is exact (§8) |
| 401 `clock` | The phone's time is more than 10 minutes out | Show the server's words; nothing to fix in Core |
| A field disappears after a round trip | A typed struct dropped unknown fields | Keep `data` as JSON; never rebuild it from a struct |
| `UnsatisfiedLinkError` on Android | The build lacks that processor type | Check all four ABIs are in the package |
| The app freezes on sync | Sync ran on the screen's thread | Run it on a background thread |
| TalkBack skips a control | A custom-drawn piece with no label or role | Use the `plenty-ui` piece; never draw your own |
| A backup from the new build won't open in the old one | A format changed | Stop. That breaks rule 5. Fix Core to write the old format |
| `cargo deny` fails | A new dependency's licence or an advisory | Replace the crate or pin a fixed version; say why in the pull request |

## 24. End of every piece of work

1. Update `docs/STATUS.md` (under 40 lines): version, what's released, Held, Next, open questions.
2. Wrap-up for Declan: what was released (version and changes), what's held, what to click-test first, and the lists for other chats (Plenty Connect chat, app chats), even if empty.

---

## 25. Where the work happens: design chats, then Claude Code on Fedora

### 25.1 The three steps

Every piece of the Rust move (Plenty Core, the server, each app's rewrite, each new app) goes through the same three steps.

| Step | Where | What happens there | What comes out |
|---|---|---|---|
| **1. Plan and design** | A normal Claude chat (the Claude app or claude.ai) | Every screen, mock-up, colour, icon and word on screen. The outline (what, research, time, effort). Research. Questions for Declan. No code except mock-ups | Designs and an outline Declan is happy with |
| **2. Handover** | The same chat | Once Declan says he's happy with the whole plan and every design, the chat writes one handover document | The handover: the only thing the next step needs |
| **3. Build** | **Claude Code**, on Declan's computer (Fedora Linux) | All the code: writing, testing, building, pushing, releasing, STATUS and wrap-ups | Released software |

**The handover is the source of truth.** Claude Code can't see the chat, the past chats or Claude's memory. Anything not in the handover, the repo's `CLAUDE.md` or these documents doesn't exist for it. So a handover holds: what to build; every design (described in words, with the mock-up files attached or saved into the repo's `docs/designs/`); every decision and the reason; the research already done; the order of work; the checks; and the questions still open.

**What Claude Code may decide on its own:** anything that follows an approved design and the Standard (a spacing fix, a missing label, a plain-words problem message). **What goes back to a chat:** a new screen, a changed design, a new setting, anything the handover doesn't cover. Claude Code stops, writes the question in `docs/STATUS.md` under Open questions, and tells Declan to take it to a design chat. The answer comes back as an addition to the handover.

### 25.2 The first Claude Code session is setup

Before any code, the first Claude Code session sets up Declan's computer. Do this once; later sessions check `docs/SETUP-FEDORA.md` and only fill gaps.

**How to guide Declan (rules for the AI agent):**

1. **Tell Declan exactly what to do, one step at a time.** Exact copy-paste commands for Fedora, with real values. If a value is missing, ask for that one value.
2. **Check before installing.** Run the version checks first (`git --version`, `rustc --version`, and so on) and skip anything already there and new enough.
3. **Before every download or install, say:** what it is, why it's needed, roughly how big it is, and where it comes from. Wait for his yes. Prefer Fedora's own packages (`sudo dnf install …`), then the tool's official installer. Never a script from anywhere else.
4. **Never run `sudo` yourself** (the `plentydev` account can't anyway). Anything that needs the administrator password is given to Declan to run, with one line on why it needs it.
5. **Explain every permission.** When Claude Code asks to read a folder, run a command or reach the internet, say in plain words what it's for. Suggest which ones to allow every time and which to keep asking about. Check Anthropic's current Claude Code docs for the exact setting names; never guess them.
6. **Say what will happen on the computer:** disk space used, anything that runs in the background, anything that changes how the computer starts or connects.
7. **Leave Fedora's protections on.** SELinux stays on, the firewall stays as it is. If something fails because of them, find the proper fix.
8. **Keep a record.** Write `docs/SETUP-FEDORA.md` in `plenty-core`: what was installed, which version, from where, and the folder layout. Update it whenever setup changes.

**What setup covers (in this order):**

| # | What | Why | Notes |
|---|---|---|---|
| 1 | Claude Code itself, and its own account | The tool everything is built in | Installed from Anthropic's signed dnf repository. Claude Code runs as its own Linux account, `plentydev`, with no admin rights, so it can't see Declan's own files. Anything that needs `sudo` is run by Declan in his own account |
| 2 | **Turn off Claude's credit on commits and pull requests** | Rule 1: no Claude credit anywhere. Claude Code adds a credit line to commits by default | Two layers, both for every project on the computer: `"attribution": {"commit": "", "pr": ""}` in `~/.claude/settings.json` (check the docs for the current name), and a global git `commit-msg` hook in `~/.config/git/hooks` that deletes any `Co-Authored-By` line naming Claude or anthropic.com, any "Generated with Claude Code" line and any `Claude-Session` line. Then make a test commit and show Declan `git log -1` |
| 3 | `git` and the GitHub CLI (`gh`); `gh auth login` | Cloning, pushing, releases | Git name and email set to `Declan Plenty <support@plentysoftware.org>`; default branch `main` |
| 4 | A folder for everything: `~/plenty/` (in `plentydev`'s home); handovers arrive in `/srv/plenty-inbox` (shared with Declan's account) | One place for every repo | Clone each repo when its work starts, with submodules (`--recurse-submodules`). Mail and Maps are big: clone them shallow |
| 5 | Rust through `rustup` | Plenty Core, the apps, the server | `rust-toolchain.toml` in each repo picks the version |
| 6 | Android: a JDK, the Android SDK command-line tools, the NDK, `cargo-ndk`, the four Android targets | Building and running apps on this computer | Several gigabytes: say how many before starting |
| 7 | `adb` (`android-tools`) and the Pixel 9a (stock Android), Declan's test phone | Installing builds on the phone, reading its logs | Declan turns on Developer options and USB debugging on the phone; explain each tap |
| 8 | The Android emulator (optional) | Checks without the phone | Needs KVM; check it's available first |
| 9 | Node 22 | The old server's tests, and the test vectors written from today's Node and Kotlin | Fedora's package if it's version 22, otherwise the official one |
| 10 | Podman (Fedora's Docker) with `podman-docker` | Building and running the server image locally | Rootless; no Docker daemon needed |
| 11 | The screen toolkit for the trial | Phase 0 | Only once the Plenty Core design chat has picked the candidates |

**Things that stay as they are:**

- **Releases and signing stay in GitHub Actions.** The signing keys never come onto this computer. Local builds are debug builds for testing.
- **iPhone builds can't be made on Linux.** Apple's tools only run on a Mac, so iPhone builds run on GitHub's Mac runners. Say so plainly when it comes up; never try to work around it.
- **Builds can run locally now.** The old "this workspace can't reach Maven or Google" lines in each `CLAUDE.md` are about the cloud workspace. On Fedora, build and test locally before pushing, so GitHub Actions runs once per batch.

### 25.3 Every session after setup

1. Start in the right repo folder (`~/plenty/<repo>`). Claude Code reads its `CLAUDE.md` by itself.
2. Check `/srv/plenty-inbox` for anything new (§25.4): `Inbox-log.md`, the app's folder (`2-New-Apps/` or `4-Apps/`) and the newest file in its `Handovers/`. Then read the repo's `docs/STATUS.md`.
5. At the end, keep the inbox tidy (§25.4) and name every document you hand over `YYYYMMDD Title X.Y.Z`.
3. All the standing rules apply exactly as in a chat: no Claude credit, commits as Declan, hold until "go", outline first, plain Australian English, batch pushes, STATUS under 40 lines, the wrap-up.
4. If anything new needs installing or a new permission, follow §25.2's rules: say what, why, how big, and wait for a yes.

### 25.4 The inbox: where Declan puts handovers and files

**`/srv/plenty-inbox`** is the one folder Declan publishes everything into for Claude Code. It's shared between his account and `plentydev` (owner `plentydev`, group `declan`, mode 2775), with a shortcut on his Desktop. It's laid out the same way every time:

```
/srv/plenty-inbox/
  README.md               start here: the map, and the rules for agents
  Inbox-log.md            what changed in the inbox, newest at the bottom
  0-My-guides/            Declan's own how-to sheets (Claude Code, starting a new app chat)
  1-Standards/            the files at the top are what every new chat gets: the Standard,
                          the app layout sheet and the new-app starter.
                          Logos/, Layout-pictures/ and Public/ (the public Standard) sit below
  2-New-Apps/<App>/       apps not yet released (being designed or built), App-folder-template/
  3-Plenty-Core/          the Rust plan, this guide, Plenty Core in plain words
  4-Apps/<App>/           released apps, one folder each
      README.md           the app card: what it is, repo, colours, bars, where it's at, its turn in Rust
      Handovers/          handovers, named "YYYYMMDD Title X.Y.Z.md"; the newest one is the current job
      Designs/            mock-ups, screenshots and design exports for this app
  9-Old/                  finished or replaced documents: history only, never follow these
```

- **Reading order for a session on an app:** `README.md` at the top, the Standard's §2 (then only the section a task needs), the app's card (`2-New-Apps/<App>/README.md` before its first release, `4-Apps/<App>/README.md` after), then the newest file in its `Handovers/`. For Plenty Core or the Rust move, `3-Plenty-Core/` too.
- **Look here first** at the start of every session, and whenever Declan says he's "put something in the inbox" or names a file without a path.
- **Copy before you build.** Copy the handover into the repo (`docs/handovers/`, same file name) and any designs into `docs/designs/`, then commit them.

**Naming every document.** Anything given to Declan or put in the inbox is named `YYYYMMDD Title X.Y.Z.ext`, for example `20261210 Plenty Connect in Rust handover 1.0.0.md`.
- **Date:** the day this version was written. **Title:** plain words, the same title for every version of that document. **Version:** 1.0.0 for the first; the last number for a small fix (a typo, a wrong path); the middle number when content is added or changed; the first number when it's rewritten or becomes a new job.
- **The first line inside says the same:** `20261210 · Plenty Connect in Rust handover · 1.0.0`.
- **The newest** is the latest date; on the same date, the highest version. Only the newest version stays in its folder; older ones go to `9-Old/`.
- **Never change a document someone has been given.** A correction is a new version with a new name.
- **Kept as they are:** `README.md` pages and `Inbox-log.md` (living pages, with a "Last updated YYYYMMDD" line instead), pictures (logos, screenshots), and documents inside a repo, which keep their fixed names (`docs/PLAN.md`) but carry the same first line.

**Keeping the inbox tidy** is the job of whoever finishes a piece of work in Claude Code. At the end of every piece of work:
1. Update the app's card (`README.md` in its folder): Where it's at, Next, and its "Last updated" line.
2. Save anything written for Declan or another chat (a handover, a "For the Plenty Connect chat" list, a report) into the right folder, named as above.
3. Move anything finished or replaced into `9-Old/`, and add a row to `9-Old/README.md`: what it is, why it's there, what to use instead.
4. A new app: copy `2-New-Apps/App-folder-template/` to `2-New-Apps/<App>/`. When it releases 0.1.0, move its folder to `4-Apps/<App>/`.
5. Update the root `README.md` if an app was added, renamed or moved.
6. Add a line to `Inbox-log.md`: the date, what changed and why.
7. Say in the wrap-up what changed in the inbox.

Never delete anything (move it to `9-Old/`), never put anything personal in, and never edit a handover's content (a correction is a new version). Design chats can't reach the inbox: they give Declan each file already named this way and say which folder it goes in.

- **Nothing private goes in a repo from here.** If a file holds anything personal (a screenshot with messages, an address, a key), ask Declan before committing it.
- **Everything else on the computer outside `/home/plentydev` and `/srv/plenty-inbox` is not yours to read**, even where the system would allow it.
