# The app template

What every Plenty app copies from Plenty Core (Plenty Core 0.34.2, plan 5.3 and 5.4). Apps carry Core as the
`plenty-core` submodule, so the shared checks read these files from the Core commit the app pins.

| File | What it is | What an app changes |
|---|---|---|
| `.github/workflows/build.yml` | Calls the shared Build (`app-build.yml`): tests, clippy, `cargo deny` advisories and licences, every action pinned, the app lint, the debug APKs and their permissions | The commit (the app's `plenty-core` commit) and the artifact's name |
| `.github/workflows/screens.yml` | Calls the shared Screens (`app-screens.yml`) on the seven screens | The commit, the app's name and debug package |
| `.github/workflows/household.yml` | Calls the shared Household (`app-household.yml`, Plenty Core 0.34.7): joins a test Plenty Connect household and walks every screen joined, then again after a reinstall | The commit, the package, the build inputs if the app needs more (whisper.cpp); the app's `tools/screens-household.mjs` |
| `tools/screens-household.mjs` | Makes the Household check's test household with the app turned on, keeps the web page's sign-in, prints the join link (Plenty Talk's) | The app's key in Plenty Connect (`APP`) |
| `rust-toolchain.toml` | One exact Rust (Plenty Core 0.34.7: 1.101.0, as Core's own), so a new stable's lints can't fail a round midway | Nothing; it's raised on purpose, in a round of its own |
| `.github/workflows/restore.yml` | Calls the shared Restore (`app-restore.yml`, Plenty Core 0.34.7): a fresh install joined to a test household with nothing given, then its roles and permissions, everything in once with its flags, each role asked in turn on first open | The commit, the package, the work branches; the app's `tools/restore-seed.mjs` and `tools/restore.json` |
| `tools/restore.json` | The Restore check's spec (below), here Plenty Talk's | Everything: the app's roles, permissions, waiting words and stores |
| `.github/workflows/release.yml` | Calls the shared release (`app-release.yml`): build unsigned, sign in a job of its own, publish, tell F-Droid | The commit, `app-name` and `apk-name` |
| `deny.toml` | `cargo deny`'s advisories and licences | Nothing; an ignore needs a reason ending "(review by YYYY-MM-DD)" |
| `android/gradle.properties` | 4 GB for Gradle on GitHub | Nothing |
| `android/permissions.txt` | The permissions the APKs may ask for, each with why | Keep what the app uses; add its own, each with why |
| `android/manifest-lines.xml` | The `tools:node="remove"` lines for the shell's permissions an app doesn't use | Copy the lines that apply into the app's manifest |

## Moving an app onto it

1. **Pins.** Every `uses:` in the app's workflows names a full commit id, with the version in a comment
   (`actions/checkout@<40 hex> # v4`). The shared workflows are pinned to the app's `plenty-core` commit (the zeros
   in the template stand for it); the Build fails if the two differ.
2. **Release.** Replace the app's `release.yml` with the template's, with its two names. Delete the signing block from
   `android/app/build.gradle.kts` (the `SIGNING_*` environment reads and the `release` signing config): Gradle builds the
   release unsigned and the sign job signs it. Release APKs are named `<apk-name>-<version>-arm64.apk`, `-armv7`,
   `-x86_64` (one APK: no ending). An app that releases several apps at once (Talk, Phone, Messages and Contacts)
   passes its own `build-apk` and `apks`, or keeps its own three jobs held to the same shape.
3. **The `plenty-release` environment.** The coordinator makes it in the app's repo, open only to `main` and `v*` tags
   (one `gh api` call, no secrets involved). Later the three signing secrets move from the organisation into it
   (by hand, with the tested command in Plenty Software's signing keys document; a helper never handles the values), so no other job can read them.
4. **Permissions.** Copy `android/permissions.txt`; keep what the app uses and remove the rest from its manifest
   (`manifest-lines.xml`). Calculator, Camera and Code Scanner (no syncing) remove WorkManager's four unless a feature
   works in the background.
5. **Backup.** Remove the app's own `android:allowBackup` and `android:fullBackupContent` lines (or leave identical
   ones): the shell sets backup and device transfer off. Plenty's Transfer between devices and Bring in are unaffected.
6. **deny.toml.** Copy it (the six apps without one: Calculator, Clock, To Do, Wallet, Warranty, Weather), or add its
   `[advisories]` part to the app's own. Raise the crates the advisories name in the app's own lock (`cargo update`
   on GitHub), as Core did in 0.34.2.

7. **Restore (every synced app).** Copy `.github/workflows/restore.yml` and `tools/restore.json`, and write
   `tools/restore-seed.mjs` (Plenty Talk's is the example): it makes a household on plenty-connect's test server
   (`test/blackbox/lib.mjs`), has another phone of the same person send made-up records with `sync`, prints the
   emulator's join link (the server at `10.0.2.2`) and writes what it sent to `PLENTY_RESTORE_SENT` as
   `{"<list>": [{"id", "data"}]}`. The spec says what Core's `tools/restore_check.py` looks for:
   - `roles` and `permissions`: what the app is given after the waiting words (`[]` when it needs none);
   - `waiting`: the words of the waiting line (`words`, all of them) and the kinds it must count (`counts`), or `null`
     when nothing waits;
   - `stores`: one a kind, with `sent` (its list in the seed's file), `uri` and `projection` for `content query`,
     `match` (each `{"column", "field", "how"}`, how being `equal`, `number`, the last 9 digits, or `time`, within a
     second), `flags` (each `{"column", "field", "on", "off"}`: pins and stars kept) and `empty_before` (nothing of it
     may be written before the roles);
   - `first_open`: `{"start", "step", "ask"}` (Talk: Start fresh, Make it my…, Set as default), each role asked in turn
     on first open, or `null` for an app with no roles.
   Fields are dotted paths into a record's data (`name.display`). A release's commit has Restore green first.
8. **The release note.** Each release writes its own `.github/release-note.md`, naming the version being published
   (`0.24.6`): the shared release stops before building when the note is there and names another (Talk 0.24.5 went
   out with 0.24.2's note).
9. **Household.** Replace the app's own `household.yml` with the template's (it calls the shared
   `app-household.yml`), with the package and the build inputs its own had (Talk: `extra-apt: cmake libclang-dev`,
   `rust-env: GGML_NATIVE=OFF`, `--link-libcxx-shared` in `build-lib`, its own `build-apk` leaving `household.apk`).
   `tools/screens-household.mjs` stays the app's.
10. **Rust.** Copy `rust-toolchain.toml` to the repo's top (the shared workflows install the version it names; without
    it they use the newest stable).

## The rules behind it

- The signing key is only ever in the sign job: no permissions, the `plenty-release` environment, nothing but
  `actions/download-artifact`, `actions/upload-artifact` and the runner's own `zipalign` and `apksigner`. The
  passwords reach `apksigner` through its environment. Every APK must carry the Plenty Apps key's SHA-256
  (`1a5e1a45…d83b`) or the job fails. Plenty Core's Check holds this shape (`tools/release_check.py`) and its release
  dry run proves it on the sample with a throwaway key.
- Pins are checked by `tools/pins.sh`, in Core's Check and in every app's Build. Dependabot offers newer pins in Core
  each month; apps take them with each Core release.
