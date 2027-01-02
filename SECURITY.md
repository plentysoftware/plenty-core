# Security

To report a security problem privately, use GitHub's private vulnerability reporting: the **Report a vulnerability** button on this repo's [Security tab](https://github.com/plentysoftware/plenty-core/security/advisories/new) (only the maintainers can see it). Or email support@plentysoftware.org. Please don't open a public issue for it. A fix goes out in a Core release, and in each Plenty app as it moves to it.

## Which apps have these safeguards

The safeguards below are in Plenty Core **from 0.34.2**, and an app has them once it's built on that Core or newer. Today that's **Plenty Talk, Phone, Messages and Contacts** (0.24.8 and newer) and **Plenty Connect** (the server and the app, 0.35.6 and newer). The other apps are still on Core 0.33.0 (Plenty Health on 0.31.2), so they don't all have them yet: for one, Android's own backup isn't switched off in every one of them, and not every one checks its permissions list or its libraries in its Build. Each gets them as it moves to the current Core, one or two apps at a time.

## What Plenty Core holds

Plenty Core holds the family's encryption and sync code. It never holds a phone's private key (that stays in the Android Keystore; Core asks it to sign), and never logs anything personal. Every crate forbids `unsafe` code (`unsafe_code = "forbid"`) except `plenty-shell`, the bridge to Android's system: it denies `unsafe` code instead (`unsafe_code = "deny"`) and allows only its reviewed system calls (the entry points Android calls, and the NDK and JNI calls behind them), one at a time, each with the reason beside it ([docs/SHELL.md](docs/SHELL.md)). An app's own crate does the same for the functions Android calls into it.

- **The encrypted link to Plenty Connect** (`plenty-crypto::boxv1`): a new P-256 key for every request, ECDH with the server's key, HKDF-SHA256 and AES-256-GCM. The server's key is pinned from the join code, so a certificate authority, a proxy or anyone on the network can't read or change the data, even over plain http at home.
- **Sealing** (`plenty-crypto`): AES-256-GCM throughout. `boxv1::seal`, `atrest::seal` and `atrest::seal_text` return an error when a seal fails, never empty bytes (0.34.2).
- **Android's own backup and device transfer are off** for every app (the shell's manifest: `allowBackup`, `fullBackupContent` and `dataExtractionRules`, 0.34.2). A person's data leaves the phone only the family's ways: Plenty Connect, Transfer between devices and Bring in.
- **Only the permissions an app needs:** each app lists its permissions with a reason (`android/permissions.txt`), and its Build fails on any other.

## What's sealed on the phone

From Plenty Core **0.35.5**, everything an app keeps on the phone is sealed by default, for everyone: its records, its database file (SQLCipher, whole), its kept files and its thumbnails (AES-256-GCM, `plenty-store::sealing`). The key is 32 random bytes made on the phone at the first open, wrapped by an Android Keystore key (AES-256-GCM, in the phone's TEE; StrongBox isn't needed). It asks for no passphrase and no unlock of its own, and it never leaves the phone: not to Plenty Connect, not in a backup. The person can turn it off in Settings › Privacy and security, after a question.

- **What it protects against:** someone who gets a copy of the app's files without the phone's Keystore: a file copied or pulled off the phone, storage taken out or read another way, a backup image, or a copy restored onto another phone. None of them can read anything.
- **What it doesn't:** someone using the phone while it's unlocked, or anything running as the app itself. The key opens the first time the phone is unlocked after a restart and stays open until it next restarts, so reminders and syncing keep working while the phone is locked. App lock (a PIN, a pattern or the phone's own unlock) is what keeps another person out of the app on an unlocked phone.
- **A key lost for good** (a new phone, a restore, a factory reset) never loses or damages data: the old copy is kept whole, still sealed, beside the store until the person removes it in Settings › Your data. The app starts again empty and gets everything back from Plenty Connect, or from a backup when it isn't joined. A Keystore that's only failing for the moment changes nothing.
- **What it costs:** little. Measured by Check's "How long a store takes to open, plain and sealed" step (0.35.5, a release build on GitHub's x86-64 runner; a phone is slower, in proportion), opening a store and reading a whole collection took:

  | Records | Plain | Sealed | Sealing it once |
  | --- | --- | --- | --- |
  | 0 | 0 ms | 0 ms | 8 ms |
  | 1,000 | 2 ms | 3 ms | 22 ms |
  | 10,000 | 20 ms | 28 ms | 140 ms |

  Sealing an existing store happens once, off the screen's thread.

## What other apps can reach

Reviewed one by one in Plenty Core 0.35.3 (the outside review's ENG-04). Everything else in the shell's manifest is not exported: only the app itself, or its own notifications and widgets, can reach it.

- **The family door** (`PlentyFamily`, `content://<app>.plentyconnect`): exported, so the Plenty apps and Restock can ask. Rust answers only a caller whose package matches Android's uid for it and that is signed with this app's key (Restock with its pinned key).
- **The family door's sign, join once and pairing** (`PlentyFamilyDoor`, `PlentyJoinOnce`, `PlentyPair`): behind the Plenty apps' own `signature` permissions, and Rust checks the caller's key again.
- **Instant sync** (`PlentyPush`): exported, as UnifiedPush needs. Rust drops anything not sent with this app's own token, a ping carries nothing but "sync", and a ping is acknowledged only once Rust has taken it as this app's (0.35.3).
- **Widgets** (`PlentyWidget` and an app's own): exported, as Android's widget host needs. A tap on a widget's button counts only with this install's random check, which only the app's own widgets carry (0.35.3), so another app can't press it. Setting up a widget (`PlentyWidgetSetup`) takes only a widget placed for this app (0.35.3).
- **The Plenty account** (`PlentyAuthService`): only Android's account system, which alone holds `ACCOUNT_MANAGER`; it hands out nothing.
- **An app's own:** its launcher screen takes links and shared files, and refuses any that point into its own storage (`plenty_shell::inbound`); its Quick Settings tile and screen saver are bound only by Android (`BIND_QUICK_SETTINGS_TILE`, `BIND_DREAM_SERVICE`); a table another app reads (To Do's today door) is behind a `signature` permission.

## How it's kept

- **Libraries:** `cargo deny` checks every crate on every push and every week (`deny.toml`, `tools/deny.sh`): a RustSec vulnerability or a yanked crate fails the check, as does an unmaintained crate Core uses directly; an ignored advisory needs a reason and a review date. 0.34.2 raised `p256` to 0.14 (`crypto-bigint` 0.7, RUSTSEC-2026-0387), `rusqlite` to 0.41 (`libsqlite3-sys` 0.39, RUSTSEC-2026-0459) and `quick-xml` to 0.41 (RUSTSEC-2026-0194 and -0195).
- **Workflows:** every action is pinned to a full commit id (`tools/pins.sh`, in Core's Check and every app's Build); Dependabot offers newer ones monthly.
- **Releases:** an app's APKs are built with no secrets, then signed in a job of their own that runs nothing but the Android SDK's `zipalign` and `apksigner`, with the key from a protected environment, and checked for the Plenty Apps key's fingerprint before they're published (`.github/workflows/app-release.yml`).

## Plenty Connect over https

Plenty Core trusts the certificate authorities built into the app (`webpki-roots`), not the phone's own store. A Plenty Connect server on https needs a certificate from a public authority (Let's Encrypt, for one). At home, plain http on your own network is safe too: Plenty's own encryption, with the server's key pinned from the join code, protects everything either way. A self-signed or home authority's certificate isn't accepted yet; using the phone's own store is planned.
