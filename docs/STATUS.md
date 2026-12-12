# Plenty Core: status

## Version

0.1.0 (not released), 12 December 2026. A workspace of nine empty crates that builds and tests.

## What's here

- `docs/PLAN.md`, `docs/PLENTY-CORE.md`, `docs/PLENTY-CORE-PLAIN.md` (1.3.0), `docs/HANDOVER-PLENTY-CONNECT.md`, the Standard (2.3.0).
- `docs/SETUP-FEDORA.md`: the computer's setup record.
- `docs/outlines/20261212 Plenty Core Phase 0 outline 1.0.0.md`: Declan said go on 12 December 2026.

## Declan's computer (done 12 December 2026)

- Fedora 44; the build session as `plentydev`; the build session's credit off; `gh` signed in.
- Rust 1.100.1, Temurin Java 17, Android SDK 36, NDK r30, `cargo-ndk`, four Android targets, emulator (`plenty-pixel-9a`), Node 22, Podman.
- Test phone: **Pixel 9a**, Android 17, over USB. Google's Android tools send usage reports unless `--no-metrics`: use `~/.local/bin/android`, never `sdkmanager`.
- Screen toolkits: set up inside the Phase 0 trial.

## Phase 0 progress

- Vectors: 9 folders (`box`, `signing`, `errors`, `share`, `rights`, `ids`, `sealing`, `phone-sync`, `backup`); 1,003 checks agree; 4 share checks disagree (Held). Still to come: parcels and the Mail settings box (need those app repos), protocol (from the black-box suite). Loader in `plenty-testkit`. Kotlin writer on `plenty-apps` branch `core-vectors` (pushed, not merged).
- Black-box: `plenty-connect` branch `core-black-box` (pushed; not merged until Declan reviews). Fixtures: reset, restart, clock, pretend web, work, logs, data-file. Moved: allday, box, core, hacontrol, v022; webpage labelled (checks the page's files). 23 to go; 291/291 pass.
- Trial: not started. **Declan, 12 December 2026:** if a toolkit falls short, the report says what design changes would let it pass before any non-Rust option; non-Rust only with his say-so.

## Held (waiting for Declan's go)

- **Node and Kotlin disagree on share strings** (4 of 170 checks, `vectors/share/`): a share naming a person id not in the server's form (a space, a dot, `ë`, over 64 characters) is "private" to Node but kept as written by Kotlin. Real person ids (`per_` and 8) agree everywhere. Which should Rust follow? Suggest Node's (stricter; a phone would show such a share as "Only you").
- Idea (after the move, protocol frozen till then): the server's `not-yours` and `gone` answers to a phone renaming its records carry no words, so phones show the general "Your Plenty Connect server didn't keep this." (found writing `vectors/errors/`).

## Next

1. Phase 0 (go, 12 December 2026). Declan's answers: the black-box suite here on a `plenty-connect` branch, not merged until he reviews it, with a note for the Plenty Connect chat; the Kotlin vector test on a `plenty-apps` branch; the test-only switch only by environment variable, and the server refuses to start with it in the Docker image or production; Dioxus in the trial.
2. Phase 1: `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-testkit`.

## Open questions

- Which screen toolkit: decided by the Phase 0 trial, with Declan judging it on his Pixel 9a.
