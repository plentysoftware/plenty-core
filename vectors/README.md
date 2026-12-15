# Test vectors

Known-good examples written by **today's** code: the Node server (`plenty-connect`) and the Kotlin shared code (`plenty-apps`). Plenty Core's Rust must produce exactly the same bytes, or accept exactly the same input (guide §13).

**Never edit a vector by hand.** If Rust disagrees with a vector, Rust is wrong. If Node and Kotlin disagree with each other, that's held for Declan, not settled here.

## Layout

| Path | What |
|---|---|
| `keys.json` | Made-up P-256 keys used by every vector. Never used anywhere real |
| `<folder>/node.json` | Written by `tools/make-vectors/node/make.mjs` from `plenty-connect`'s own functions |
| `<folder>/kotlin.json` | Written by `CoreVectorsTest` in `plenty-apps` (`commons/src/test/…/connect/`) from the shared code's own functions |

Every file has `about` (what it covers, in a line) and `source` (the writer, and the exact commit of the old code it came from). Bytes are base64url without padding. Text is UTF-8.

| Folder | What | Written so far |
|---|---|---|
| `box/` | The encrypted link: keys, sealed request and answer bodies, headers, tampered blobs | Node, Kotlin |
| `signing/` | Signing strings v1 and v2, signatures, `Authorization` headers | Node, Kotlin |
| `errors/` | Every problem the server gives (status, code, words, where), real error answers, and the words phones show for each code | Node, Kotlin |
| `share/` | Share strings: how each is read, its tidy form, its view-only form, and what each person may do | Node, Kotlin. **4 cases differ; decided: Rust follows Node** (`share/known-differences.json`) |
| `rights/` | Who can see a record: owner, admins for the household's own, and the share | Node (server-only rule) |
| `ids/` | Which record ids each kind of person may make, from a real server driven like phones | Node (server-only rule) |
| `sealing/` | Password-locked files (`PLNTYLK1`, and `PLNTYLK2` a piece at a time) and folder-sync files (`PLSF`) | Kotlin (phone-only formats), checked by an independent Node reader written from the format descriptions (`tools/make-vectors/node/formats.mjs`) |
| `phone-sync/` | Phone-to-phone pairing, the six-digit check code, each round's keys, and sealed frames | Kotlin, checked by the same independent reader |
| `backup/` | A real server backup (`plenty.db` and `keys.json`) with made-up people and records, and what's in it | Node (server-only) |
| `parcels/` | Files sent through Plenty Connect: wrapped file keys, sealed names, sealed bodies (`PLP1`), safe names | Plenty Files' own `Parcel.kt` (built by `tools/make-vectors/kotlin-apps`), checked by the independent Node reader |
| `mail-settings/` | Plenty Mail's settings backup record (`mailsettings`) | Plenty Mail's own `MailBackupFormat` (same harness), checked by the independent Node reader |
| `notelock/` | Plenty Notes' locked notes (`plenty-lock v1` lines) and their sealed photos and files (`PNLOCK1`) | Plenty Notes 0.20.4's own `NoteLock.kt` (`tools/make-vectors/kotlin-notelock`) |
| `applock/` | App lock: a PIN or pattern as SHA-1 hex, then today's `PlentyHash` stretch (`p2:`) | Kotlin (`tools/make-vectors/kotlin-applock`, the apps' real `PlentyHash.kt`) |
| `atrest/` | The server's sealing at rest under its data key: AES-256-GCM with a label as AAD, sealed text `s1:…`, sealed `meta` values (`plenty-connect` `server/docs/DATA.md`) | Node (server-only), from `store.mjs`'s own functions (`make.mjs --only atrest`) |
| `protocol/` | Real calls a phone makes (method, path, request, status, the opened answer), recorded from the Node server's black-box tests with `PLENTY_RECORD` (`plenty-connect` branch `core-black-box`, `test/blackbox/lib.mjs`); Rust must understand every answer | Node |

Not yet: **Move files and phone backups** are each app's own export inside a zip: real ones come from the apps themselves (Phase 2, `plenty-backup`). **Protocol** (real requests and answers) comes from the black-box suite.

A blob too big to sit in JSON comfortably is a binary file beside it, named by `file_path` (for example `sealing/kotlin-pieces.locked`): long base64 of random bytes trips GitHub's secret scanning by chance.

Random values are recorded as they came out. A sealed blob carries its own IV (its first 12 bytes), so Rust can rebuild the exact bytes. ECDSA signatures are random by design: check them, never expect the same bytes.

## How both sides are checked

```
# Node writes its vectors, then checks every file (its own and Kotlin's) against today's Node code
node --disable-warning=ExperimentalWarning tools/make-vectors/node/make.mjs ../plenty-connect
node --disable-warning=ExperimentalWarning tools/make-vectors/node/make.mjs ../plenty-connect --check

# Kotlin checks Node's vectors with the shared code, and (with WRITE=1) writes its own (in plenty-apps)
PLENTY_CORE_VECTORS=../plenty-core/vectors PLENTY_CORE_VECTORS_WRITE=1 \
  ./gradlew :commons:testDebugUnitTest --tests '*CoreVectorsTest*'
```

Rust loads them with `plenty-testkit` (`plenty_testkit::load("box", Writer::Node)`).
