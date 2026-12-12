# Plenty Core: status

## Version

0.1.0 (not released). A workspace of nine crates; only `plenty-testkit` has code (the vectors loader).

## What's here

- `docs/PLAN.md`, `docs/PLENTY-CORE.md`, `docs/PLENTY-CORE-PLAIN.md` (plan and plain words 1.3.0, guide 1.4.0), `docs/HANDOVER-PLENTY-CONNECT.md`, the Standard (2.4.0), `docs/SETUP-FEDORA.md`.
- `docs/outlines/20261212 Plenty Core Phase 0 outline 1.0.0.md` (go, 12 December 2026); `docs/reports/20261213 Screen toolkit trial report 1.0.0.md`.
- Computer: Fedora 44, Rust 1.100.1, Java 17, Android SDK 36 and NDK r30, Node 22, Podman, headless Chromium; test phone **Pixel 9a** (Android 17). Use `~/.local/bin/android`, never `sdkmanager` (usage reports).

## Phase 0 progress

- Vectors: 11 folders, 1,186 checks agree; 4 known share differences (Rust follows Node). Still to come: `protocol/` (from the black-box suite). Kotlin writer on `plenty-apps` branch `core-vectors`.
- Black-box: `plenty-connect` draft PR #2 (`core-black-box`, not merged until Declan reviews). 17 of 29 files moved; fixtures: reset, restart (with settings), clock, pretend web, work, tidy, logs, data-file; CI job runs it against one external server. 12 files left.
- Trial: done (report 1.1.0). Slint chosen; see Decisions.

## Decisions made for Declan

_Rule 13 in the working notes (Declan, 13 December 2026): I decide and keep going; each decision is here with its reason, for review._

- 13 Dec 2026: Slint's branch is downloaded as one pinned tarball (fidderr/slint@a7e3398, 14 MB, checksum kept beside it in `~/plenty/trial-deps`), not cloned by Cargo. Why: much smaller, and it can't move under us.
- 13 Dec 2026: Black-box conversions paused at 17 of 29 files (12 heavy ones left, listed in plenty-connect PR #2) to build Plenty Core's Rust crates overnight. Why: the suite already passes both ways (291; 290 + 1 Node-only against one external server), and the crates are Plenty Core itself. Draft PR #2 opened (not merged) so CI runs both ways and Declan can review there.
- 13 Dec 2026: **The screen toolkit is Slint**, pinned to its screen-reader changes (fidderr/slint@a7e3398) until they're released. Why: with them Android sees every control, labelled, with states; it already fitted the plan best (own drawing in Rust, text size, status bar, icons, smooth scrolling). Report 1.1.0. Open: bold text, dialogs hiding the page for screen readers (Slint parts 3–4), dialogs above the keyboard, Back (shell).
- 13 Dec 2026: Declan's shared-gap rule is in the working notes (rule 14) and Standard 2.4.0 (§17 rule 9) as asked; I also brought guide 1.4.0 §3, §12 and §15 into line, and starter 2.4.0 now points to "the newest guide". Why: the guide said "apps change nothing until they raise their pin" with no rule to raise it, and the starter's named link had gone stale.
- 13 Dec 2026: Rule 13's "merging into main" covers merging any branch into `main`; Plenty Core's own day-to-day commits to its `main` carry on as before. Why: that's how this repo has always worked, and Declan's earlier go covered it.

## Held (waiting for Declan's go)

- Idea (after the move, protocol frozen till then): the server's `not-yours` and `gone` answers to a phone renaming its records carry no words, so phones show the general "Your Plenty Connect server didn't keep this." (found writing `vectors/errors/`).

## Next

1. Phase 1 crates against the vectors; then Plenty Core 0.1.0. Later: the 12 remaining black-box files; `protocol/` vectors.
2. Phase 1: `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-testkit`.

## Open questions

- None.
