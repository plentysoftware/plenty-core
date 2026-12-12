# Plenty Core: status

## Version

0.1.0 (not released), 12 December 2026. A workspace of nine empty crates that builds and tests.

## What's here

- `docs/PLAN.md`, `docs/PLENTY-CORE.md`, `docs/PLENTY-CORE-PLAIN.md` (1.3.0), `docs/HANDOVER-PLENTY-CONNECT.md`, the Standard (edition 2).
- `docs/SETUP-FEDORA.md`: the computer's setup record.
- `docs/outlines/20261212 Plenty Core Phase 0 outline 1.0.0.md`: Declan said go on 12 December 2026.

## Declan's computer (done 12 December 2026)

- Fedora 44; the build session as `plentydev`; the build session's credit off; `gh` signed in.
- Rust 1.100.1, Temurin Java 17, Android SDK 36, NDK r30, `cargo-ndk`, four Android targets, emulator (`plenty-pixel-9a`), Node 22, Podman.
- Test phone: **Pixel 9a**, Android 17, over USB. Google's Android tools send usage reports unless `--no-metrics`: use `~/.local/bin/android`, never `sdkmanager`.
- Screen toolkits: set up inside the Phase 0 trial.

## Phase 0 progress

- Vectors: `box/` and `signing/` from Node and Kotlin; all 111 checks agree. Loader in `plenty-testkit`. Kotlin writer on `plenty-apps` branch `core-vectors` (pushed, not merged).
- Black-box: `plenty-connect` branch `core-black-box` (pushed; not merged until Declan reviews): test server, helpers, `/__test/` fixtures, guard; 289/289 pass. Next: move the 30 test files onto the helpers.
- Trial: not started. **Declan, 12 December 2026:** if a toolkit falls short, the report says what design changes would let it pass before any non-Rust option; non-Rust only with his say-so.

## Held (waiting for Declan's go)

- Nothing reported yet.

## Next

1. Phase 0 (go, 12 December 2026). Declan's answers: the black-box suite here on a `plenty-connect` branch, not merged until he reviews it, with a note for the Plenty Connect chat; the Kotlin vector test on a `plenty-apps` branch; the test-only switch only by environment variable, and the server refuses to start with it in the Docker image or production; Dioxus in the trial.
2. Phase 1: `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-testkit`.

## Open questions

- Still saying Pixel 6a (not changed; Declan asked only for the plan, guide and plain words, now 1.3.0): the Standard 2.2.0, the new-app starter 2.2.0, the build session quick start 1.1.0, the Little Joey handover 2.1.1, and the Camera, Maps and Plants rewrite handovers 1.1.0.
- Which screen toolkit: decided by the Phase 0 trial, with Declan judging it on his Pixel 9a.
