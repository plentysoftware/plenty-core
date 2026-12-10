# Plenty Core: status

## Version

0.1.0 (not released), 10 December 2026. A workspace of nine empty crates that builds and tests.

## What's here

- `docs/PLAN.md`: the whole move to Rust, screens included. Agreed by Declan on 10 December 2026.
- `docs/PLENTY-CORE.md`: the guide. `docs/PLENTY-CORE-PLAIN.md`: the same idea in plain words.
- `docs/HANDOVER-PLENTY-CONNECT.md`: the server rewrite, for the Plenty Connect chat.
- `docs/PLENTY-SOFTWARE-STANDARD-EDITION-2.md`: the standard, edition 2 (also to go in `plenty-apps/docs/`).
- Crates: `plenty-model`, `-crypto`, `-protocol`, `-sync`, `-backup`, `-store`, `-ui`, `-shell`, `-testkit`.

## Declan's computer (done 10 December 2026)

- Fedora 44. the build session 2.1.332 from the vendor's dnf repo, running as `plentydev` (no admin rights, can't read Declan's home).
- the build session's credit off (settings + global commit-msg hook), tested. `gh` signed in. Handovers go in `the inbox`.
- Still to set up: Rust, the Android tools, the Pixel 6a over USB, Node 22, Podman (guide §25.2, rows 5 to 11).

## Held (waiting for Declan's go)

- Nothing reported yet.

## Next

1. An outline for Phase 0, for Declan's go: test vectors from the Kotlin and Node code, the server's tests made black-box, and the screen toolkit trial.
2. Phase 1: `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-testkit`.

## Open questions

- Which screen toolkit: decided by the Phase 0 trial, with Declan judging it on his Pixel 6a.
- This workspace has stable Rust only and can't download a pinned toolchain; CI will pin the exact version.
