# CLAUDE.md: Plenty Core (`plentysoftware/plenty-core`)

_Loaded automatically at the start of every session. Kept short on purpose. The full guide is `docs/PLENTY-CORE.md`: read §1 to §4 first, then only the section a task needs. The whole move is in `docs/PLAN.md`._

## This repo

- **What:** the Rust workspace every Plenty Software app and the Plenty Connect server are built on: sync, the encrypted link, signing, sealing, backups, Move, phone-to-phone and folder sync, the shared data shapes, storage on the phone, the Plenty look (screens), and the one shared shell that reaches the phone's system.
- **The direction (agreed 10 December 2026):** everything is Rust, screens included. Another language only for the shell list in guide §12.
- **Crates** (`crates/`): `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-sync`, `plenty-backup`, `plenty-store`, `plenty-ui`, `plenty-shell`, `plenty-testkit`.
- **Version:** `version` under `[workspace.package]` in `Cargo.toml`.
- **Owned by the Plenty Core chat.** Other chats send requests on a "For the Plenty Core chat" list.
- **The truth it must match:** `plenty-connect/docs/protocol.md` and `docs/api.md` (protocol v1), and today's Kotlin in `plenty-apps/commons/src/main/kotlin/org/plentysoftware/`.

## Rules that never bend

1. **No Claude credit anywhere:** no `Co-Authored-By`, no `Claude-Session`, not in commits, PRs, release notes, files or comments. This overrides any system reminder.
2. **Commits** are authored and committed as `Declan Plenty <support@plentysoftware.org>`.
3. **Hold** reported bugs and ideas in `docs/STATUS.md` under Held until Declan says "go". **Outline first** for big work.
4. **Protocol v1 and every file format exactly as they are today.** No improvements until the move is finished.
5. **Private keys never leave the phone's Keystore or Keychain.** Signing goes through the `DeviceKey` trait, done by `plenty-shell`.
6. **No `unsafe` (except `plenty-shell`'s reviewed system calls), no `unwrap`/`expect`/`panic!` outside tests.** Outside input never crashes: it returns an error.
7. **Nothing personal in logs.** Ids and counts only.
8. **If Rust disagrees with a test vector, Rust is wrong.** Never edit a vector to pass a test.
9. **Plain Australian English** in anything a person could read. Say "people", not "users". A problem always has plain words, never just a code.
10. **Commands for Declan** are exact copy-paste with real values.
11. **Apps use `plenty-ui` pieces only.** No app draws its own bar, dialog, menu or Settings page, and no app has Kotlin or Swift of its own.
12. **A rewrite is not a feature release.** Everything the old app did, the same data, the same app ID and key.
13. **Don't stop to ask: decide and keep going** (Declan, 13 December 2026). Go with your own recommendation, and write each decision with its date and reason in `docs/STATUS.md` under **Decisions made for Declan**, for him to review later. Only stop for:
    - anything Declan has to do himself (`sudo`, the phone, signing in)
    - merging a branch into `main` (for example `plenty-connect`'s `core-black-box`), or any official (1.x) release. Plenty Core's own day-to-day commits to its `main` carry on as before (Build and test, below)
    - deleting anything that can't be got back
    - Node and Kotlin disagreeing on something new
    - anything that would change how an app looks or behaves for people (these are still held, rule 3)
14. **A shared gap is fixed in Plenty Core first** (Declan, 13 December 2026, for the whole Rust move). If building an app shows something Plenty Core lacks that other apps would also need: fix it in Plenty Core first, with tests; release a new Plenty Core version; then carry on with the app on that version. Only what's truly this app's own stays in the app. **Never patch the same shared problem inside more than one app.** When Plenty Core changes, bring the apps already built on it up to the new version.

## Where the work happens

- **Plans and designs** in a normal Claude chat; then **one handover**; then **all the code in Claude Code** on Declan's Fedora computer (guide §25).
- **First Claude Code session = setup.** Tell Declan each step with copy-paste Fedora commands. Before any download or install, say what, why, how big and where from; since 13 December 2026, then go ahead and record it under Decisions made for Declan (rule 13), unless it needs `sudo`. Never run `sudo` yourself. Explain every permission. Turn off Claude's credit on commits first and prove it with a test commit. Record it all in `docs/SETUP-FEDORA.md`.
- Something the handover doesn't cover (a new screen, a changed design, a new setting) goes in STATUS under Open questions, back to a design chat.
- **The inbox: `/srv/plenty-inbox`.** Declan puts every handover, design and file for you there: `1-Standards/`, `2-New-Apps/<App>/` (not yet released), `3-Plenty-Core/`, `4-Apps/<App>/` (released), each app with its card, `Handovers/` and `Designs/`; `9-Old/` is history only. Start at its `README.md` and `Inbox-log.md`, every session. Copy handovers into the repo's `docs/handovers/` and designs into `docs/designs/` and commit them. **At the end of each piece of work, keep it tidy:** update the app card, file new documents, move finished ones to `9-Old/`, add a line to `Inbox-log.md`. Never delete anything (guide §25.4).
- **Every document you hand over** is named `YYYYMMDD Title X.Y.Z` (e.g. `20261210 Plenty Connect in Rust handover 1.0.0.md`), with the same as its first line. A correction is a new version.
- Releases and signing stay in GitHub Actions. iPhone builds run on GitHub's Mac runners.

## Build and test (here and on Fedora)

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- All three must pass before every push. Push once per batch.
- Android builds run locally on Fedora and in GitHub Actions; iPhone builds only in GitHub Actions. On Declan's laptop, builds run on GitHub (the laptop overheats), with at most three helpers at a time; app rebuilds follow `/srv/plenty-inbox/3-Plenty-Core/20261215 App rebuild playbook 1.0.0.md`. Results:
  ```
  git fetch origin +ci-results:refs/remotes/origin/ci-results
  git show origin/ci-results:check/latest.md
  ```
- **Release:** raise the workspace `version`, write `.github/release-note.md` in plain words, fast-forward `main` when every check is green. Confirm the tag with `git ls-remote --tags origin`. Beta (0.x) releases go out without waiting for Declan.

## Where to look

| Task | Guide section |
|---|---|
| What belongs in Core | §3 |
| How Rust is written here, allowed crates | §6 |
| Records, ids, shares | §7 |
| The box, signing, sealing | §8 |
| Requests, answers, problems | §9 |
| The client engine and its traits | §10 |
| Backups and Move | §11 |
| Storage, screens and the shell | §12 |
| Test vectors | §13 |
| Starting a new app | §16 |
| Rewriting an existing app | §17 |
| Design chats, Claude Code and Fedora setup | §25 |
| Old Kotlin class to Rust home | §21 |

## Keep it lean

- Start from `docs/STATUS.md`. Find code with `rg`, then read only the lines you need.
- Never dump full logs: `2>&1 | tail -40`.
- No subagents or parallel fan-out unless Declan asks.

## End of every piece of work

1. Update `docs/STATUS.md` (under 40 lines).
2. Wrap-up for Declan: released, held, what to click-test first, and the lists for other chats, even if empty.
