# Plenty Core: status

## Version

0.1.0 (not released), 12 December 2026. A workspace of nine empty crates that builds and tests.

## What's here

- `docs/PLAN.md`, `docs/PLENTY-CORE.md`, `docs/PLENTY-CORE-PLAIN.md` (1.2.0), `docs/HANDOVER-PLENTY-CONNECT.md`, the Standard (edition 2).
- `docs/SETUP-FEDORA.md`: the computer's setup record.
- `docs/outlines/20261212 Plenty Core Phase 0 outline 1.0.0.md`: waiting for Declan's go.

## Declan's computer (done 12 December 2026)

- Fedora 44; the build session as `plentydev`; the build session's credit off; `gh` signed in.
- Rust 1.100.1, Temurin Java 17, Android SDK 36, NDK r30, `cargo-ndk`, four Android targets, emulator (`plenty-pixel-9a`), Node 22, Podman.
- Test phone: **Pixel 9a**, Android 17, over USB. Google's Android tools send usage reports unless `--no-metrics`: use `~/.local/bin/android`, never `sdkmanager`.
- Screen toolkits: set up inside the Phase 0 trial.

## Held (waiting for Declan's go)

- Nothing reported yet.

## Next

1. Phase 0, once Declan says go: vectors, the black-box server suite, the screen toolkit trial (see the outline).
2. Phase 1: `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-testkit`.

## Open questions

- The four questions in the Phase 0 outline §8 (who does the black-box suite; the Kotlin writer in `plenty-apps`; the test-only switch in the Node server; Dioxus in a web view).
- For the design chat: the plan and guide say Pixel 6a; the test phone is a Pixel 9a.
- Which screen toolkit: decided by the Phase 0 trial, with Declan judging it on his Pixel 9a.
