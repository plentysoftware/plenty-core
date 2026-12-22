# Security

To report a security problem, email support@plentysoftware.org. Please don't open a public issue for it. A fix goes out in a Core release, and in each Plenty app as it moves to it.

## What Plenty Core holds

Plenty Core holds the family's encryption and sync code. It never holds a phone's private key (that stays in the Android Keystore; Core asks it to sign), never logs anything personal, and has no `unsafe` code of its own (`unsafe_code = "forbid"` for every crate).

- **The encrypted link to Plenty Connect** (`plenty-crypto::boxv1`): a new P-256 key for every request, ECDH with the server's key, HKDF-SHA256 and AES-256-GCM. The server's key is pinned from the join code, so a certificate authority, a proxy or anyone on the network can't read or change the data, even over plain http at home.
- **Sealing** (`plenty-crypto`): AES-256-GCM throughout. `boxv1::seal`, `atrest::seal` and `atrest::seal_text` return an error when a seal fails, never empty bytes (0.34.2).
- **Android's own backup and device transfer are off** for every app (the shell's manifest: `allowBackup`, `fullBackupContent` and `dataExtractionRules`, 0.34.2). A person's data leaves the phone only the family's ways: Plenty Connect, Transfer between devices and Bring in.
- **Only the permissions an app needs:** each app lists its permissions with a reason (`android/permissions.txt`), and its Build fails on any other.

## How it's kept

- **Libraries:** `cargo deny` checks every crate on every push and every week (`deny.toml`, `tools/deny.sh`): a RustSec vulnerability or a yanked crate fails the check, as does an unmaintained crate Core uses directly; an ignored advisory needs a reason and a review date. 0.34.2 raised `p256` to 0.14 (`crypto-bigint` 0.7, RUSTSEC-2026-0387), `rusqlite` to 0.41 (`libsqlite3-sys` 0.39, RUSTSEC-2026-0459) and `quick-xml` to 0.41 (RUSTSEC-2026-0194 and -0195).
- **Workflows:** every action is pinned to a full commit id (`tools/pins.sh`, in Core's Check and every app's Build); Dependabot offers newer ones monthly.
- **Releases:** an app's APKs are built with no secrets, then signed in a job of their own that runs nothing but the Android SDK's `zipalign` and `apksigner`, with the key from a protected environment, and checked for the Plenty Apps key's fingerprint before they're published (`.github/workflows/app-release.yml`).

## Plenty Connect over https

Plenty Core trusts the certificate authorities built into the app (`webpki-roots`), not the phone's own store. A Plenty Connect server on https needs a certificate from a public authority (Let's Encrypt, for one). At home, plain http on your own network is safe too: Plenty's own encryption, with the server's key pinned from the join code, protects everything either way. A self-signed or home authority's certificate isn't accepted yet; using the phone's own store is planned.
