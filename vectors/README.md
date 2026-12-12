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
| `share/` | Share strings: how each is read, its tidy form, its view-only form, and what each person may do | Node, Kotlin (**4 cases disagree: held for Declan**, see `docs/STATUS.md`) |
| `rights/` | Who can see a record: owner, admins for the household's own, and the share | Node (server-only rule) |
| `ids/` | Which record ids each kind of person may make, from a real server driven like phones | Node (server-only rule) |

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
