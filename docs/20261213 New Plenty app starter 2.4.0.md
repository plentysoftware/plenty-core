20261213 · New Plenty app starter · 2.4.0

# Starting a new Plenty Software app

10 December 2026 · replaces the 9 December new-chat starter. It sits in `1-Standards/` with the Plenty Software Standard and the app layout sheet: Declan attaches all three to a new chat, with the app's card.

A new app goes through three steps, in two places:

| Step | Where | What happens | What comes out |
|---|---|---|---|
| 1. Plan and design | A normal Claude chat | The outline, research, every screen, the icon, the colours, every word on screen | Designs and an outline Declan is happy with |
| 2. Handover | The same chat | One handover document holding everything Claude Code needs | `2-New-Apps/<App>/Handovers/YYYYMMDD <App> handover X.Y.Z.md` |
| 3. Build | Claude Code on Declan's Fedora computer | The code, tests, checks, releases, STATUS and wrap-ups | Released software |

## For the design chat (steps 1 and 2)

**Read first:** the Standard's §1 (what Plenty Software is), §2 (working with Declan), §4 (starting a new app), §5 (the look) and §18 (the family at a glance). Then the layout sheet (`1-Standards/20261210 Plenty App Layout 1.0.0.pdf`): every new app looks like it. Check memory and past chats for the app's name and any earlier names. **If an earlier chat already designed the app or wrote a handover, start from that:** ask Declan to attach it, check it against this starter and the Standard, and give him an updated version rather than starting again.

**The order of work**
1. **Outline:** what the app does, what you'll research, how long it'll take, how much effort. Wait for "go".
2. **Designs** on a design canvas (Android): concept screens first, then icon options, then colours (an app colour for the bars and icon, an accent for things you press). Every screen follows the layout sheet. Wait for approval.
3. **Ask Declan to create the repo**, with the exact name (`plentysoftware/plenty-<app>`, or the brand's own name). Give him the exact command.
4. **Write the handover** once he says he's happy with everything, named `YYYYMMDD <App> handover 1.0.0.md` with the same as its first line (Standard §2). Claude Code can't see the chat, past chats, memory or the design canvas, so the handover must hold:
   - what the app is for and who uses it
   - every screen, described in words, with the mock-ups exported as pictures for `2-New-Apps/<App>/Designs/`
   - the app colour, accent, icon, bottom bar tabs and Settings sections
   - every decision and why
   - the research already done (sources, other apps looked at, Rust crates it may use and their licences (never another app's code: Standard §17 "Our own code"))
   - what syncs with Plenty Connect, and the "For the Plenty Connect chat" list (below)
   - the order of work, the checks, and the questions still open
5. **Tell Declan where each file goes:** the handover in `2-New-Apps/<App>/Handovers/` (apps stay in `2-New-Apps/` until their first release), the mock-ups in `Designs/`. If the app has no folder yet, give him its filled-in card too (from `2-New-Apps/App-folder-template/README.md`). Claude Code files and tidies from there.

## For Claude Code (step 3)

**Read in this order:** `/srv/plenty-inbox/README.md`, the Standard §2, `2-New-Apps/<App>/README.md`, then the newest handover in its `Handovers/`.

**Android first.** Build the Android app only. An iPhone version comes once the Android app is working well and at 1.0.0 or later, with Declan's go (Standard §17); no iPhone designs, work or documents before then.

**Rust or Kotlin?**
- Once Plenty Core has released its first app in Rust (see `plenty-core/docs/STATUS.md`), every new app is **Rust** from the start: the Plenty Core guide §16 (the newest Plenty Core guide in `3-Plenty-Core/`).
- Until then, stop and ask Declan: wait for Plenty Core, or build now on the Kotlin shared code (as Little Joey does) and rewrite later.

**Building on the Kotlin shared code (until Plenty Core is ready)**
1. Start from the newest Plenty app's structure (Budget, To Do or Wallet), on the newest `plenty-apps` main, with the four workflows (build, screens, household, release), `CLAUDE.md` and `docs/STATUS.md`.
2. **Signing:** give Declan exact commands for the secrets `PLENTY_KEYSTORE_B64`, `PLENTY_KEYSTORE_PASSWORD` and `PLENTY_KEY_ALIAS` (the family's one release key, Standard §4).
3. **Checks:** unit tests, build, screens (read every screenshot before a first release) and household, in debug and release.
4. **Release 0.1.0 (beta)** as soon as every check is green, without waiting for Declan.

## What the Plenty Connect chat does for a new app

App sessions never change `plenty-apps`, `plenty-connect`, `plenty-fdroid`, the websites or F-Droid. Write a **"For the Plenty Connect chat"** list instead, precisely (file, function, API shape, why). For a new app it usually holds:

- **Server:** the collection (one per app, named `^[a-z][a-z0-9]{0,30}$`, no dots, with a `kind` field for different records), its label, an entry in `src/apps.mjs` so an admin can turn it on, record shapes, share rules, any endpoints, the web page view, delete and download rules, tests, and the `hello.features` name to detect.
- **Shared code:** `PlentyApps.kt` and `SYNCING`, the join-screen line, `<queries>`, the household check, and the family door (`status`, `code`, `join`, `leave`, `sync`, `resync`).
- **Listings:** an `apps.py` entry (website, F-Droid listing, README row), or the brand's own F-Droid repo and website page.

Settings already travel by themselves (`ConnectSettingsCopy`, Plenty Connect 0.21.3): register the settings file and mark this phone's own keys `phoneOnly`. Scheduled backups come from `PlentyBackups`.

## Things new apps often get wrong

- `Co-Authored-By` or `Claude-Session` lines. Never, in anything.
- Building a reported bug or idea straight away. Hold it until "go".
- Their own dialogs, menus or settings pages instead of the shared ones. Settings in any order but the fixed one.
- Settings as a bottom tab, or the cog anywhere but top right and last.
- Comparing server version numbers instead of checking `hello.features`.
- Words: "users", "diaper", "color", marketing words, raw error codes (Standard §6).
- Pushing after every small change. Batch fixes; the GitHub runners are shared.
- Placeholder commands. Every command for Declan has real values; ask for a missing one.

## Wrap-up after every piece of work

Keep the inbox tidy first (the root `README.md`, "Keeping the inbox tidy"). Then: What was released (version and changes), what's held, what to click-test first on Declan's Pixel 9a, and the "For the Plenty Connect chat" list, even if it's empty. Keep `docs/STATUS.md` under 40 lines.
