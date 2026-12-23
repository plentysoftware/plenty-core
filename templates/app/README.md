# The app template

What every Plenty app copies from Plenty Core (Plenty Core 0.34.2, plan 5.3 and 5.4). Apps carry Core as the
`plenty-core` submodule, so the shared checks read these files from the Core commit the app pins.

| File | What it is | What an app changes |
|---|---|---|
| `.github/workflows/build.yml` | Calls the shared Build (`app-build.yml`): tests, clippy, `cargo deny` advisories and licences, every action pinned, the app lint, the debug APKs and their permissions | The commit (the app's `plenty-core` commit) and the artifact's name |
| `.github/workflows/screens.yml` | Calls the shared Screens (`app-screens.yml`) on the seven screens | The commit, the app's name and debug package |
| `.github/workflows/household.yml` | Joins a test Plenty Connect household and walks every screen joined, then after a reinstall | `PKG`, and the build steps if the app needs more (whisper.cpp) |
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

## The rules behind it

- The signing key is only ever in the sign job: no permissions, the `plenty-release` environment, nothing but
  `actions/download-artifact`, `actions/upload-artifact` and the runner's own `zipalign` and `apksigner`. The
  passwords reach `apksigner` through its environment. Every APK must carry the Plenty Apps key's SHA-256
  (`1a5e1a45…d83b`) or the job fails. Plenty Core's Check holds this shape (`tools/release_check.py`) and its release
  dry run proves it on the sample with a throwaway key.
- Pins are checked by `tools/pins.sh`, in Core's Check and in every app's Build. Dependabot offers newer pins in Core
  each month; apps take them with each Core release.
