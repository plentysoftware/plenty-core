20261212 · Plenty Core Fedora setup · 1.0.0

# Declan's Fedora computer: setup record

_Living record (guide §25.2). Last updated 20261212._

## The computer

- Fedora 44, kernel 7.3, 16 cores, 14 GB memory, 287 GB free on `/home` (12 December 2026).
- SELinux enforcing, firewall unchanged. Both stay that way.
- KVM available (`/dev/kvm`), so the Android emulator can run fast.

## Folders

| Where | What |
|---|---|
| `/home/plentydev/plenty/<repo>` | Every repo, cloned when its work starts |
| `/srv/plenty-inbox` | Handovers and files from Declan (owner `plentydev`, group `declan`, mode 2775) |

## What's installed

| # | What | Version | From | Notes |
|---|---|---|---|---|
| 1 | Claude Code | 2.1.332 | Anthropic's signed dnf repo | Runs as `plentydev`, no admin rights |
| 2 | Claude's credit off | | | `attribution` blank in `~/.claude/settings.json`; global `commit-msg` hook in `~/.config/git/hooks`. Tested 10 December 2026 |
| 3 | git, `gh` | | Fedora | Name and email `Declan Plenty <support@plentysoftware.org>`; `gh` signed in |
| 4 | Folders | | | As above |
| 5 | Rust (`rustup`) | rustup 1.29.3; stable Rust 1.100.1 with rustfmt and clippy (minimal profile) | `rustup` from Fedora; Rust from `static.rust-lang.org` | In `~/.rustup` and `~/.cargo`; `~/.cargo/env` added to `plentydev`'s shell start-up. Workspace fmt, clippy and tests pass (12 December 2026) |
| 6 | Java | Temurin 17.0.21.1+2 | Adoptium's GitHub releases, SHA-256 checked | `~/opt/jdk-17` (a link to `~/opt/jdk-17.0.21.1+2`). Same Java as the Android CI; Fedora 44 only packages 25 and 27 |
| 6 | Android command-line tools | 17093898 (Android CLI 1.1.17123800) | `dl.google.com`, SHA-1 checked | `~/Android/Sdk/cmdline-tools/latest`. **`sdkmanager` now hands off to Google's "Android CLI", which sends usage reports unless every call has `--no-metrics`.** So that folder is kept off `PATH`, and `~/.local/bin/android` is a two-line wrapper that always adds the flag. Use `android sdk install …`, never `sdkmanager`. Queued reports live in `~/.android/cli/analytics/metrics/spool` (should stay empty). Never run `android init` (it installs files for AI agents) |
| 6 | Android 36 platform, build tools 36.1.0, NDK r30 (30.0.16248370), platform-tools 37.0.3 | | `dl.google.com` | Declan accepted Google's Android SDK licence on 12 December 2026. Rust built a test library for all four Android types. `platform-tools` is there only because the emulator needs it; Fedora's `adb` is the one on `PATH`. `~/Android/Sdk` is about 8 GB with the emulator |
| 6 | Rust Android targets | `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, `i686-linux-android` | `rustup` | |
| 6 | `cargo-ndk` | 4.1.2 | `crates.io`, built here | `~/.cargo/bin` |
| 6 | Shell start-up | | | `~/.bashrc`: `JAVA_HOME`, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `ANDROID_NDK_HOME`, and `~/.local/bin`, Java and the emulator on `PATH` |
| 7 | `adb` and the Pixel 9a | Fedora `android-tools` 37.0.0 | Fedora | The test phone is a **Pixel 9a** on stock Android (not the 6a the plan names). `/etc/udev/rules.d/51-plenty-android.rules` (added by Declan) gives the `plentydev` group USB access to Google devices (maker ID `18d1`). The phone's "Allow USB debugging" approval is for `plentydev`'s key in `~/.android/adbkey`. Working 12 December 2026: Android 17 (API 37), arm64-v8a, 1080 × 2424 at 420 dpi. A charge-only cable hides the phone completely (nothing in `lsusb`) |
| 8 | Android emulator | 37.3.10; image `system-images;android-36;google_apis;x86_64` | `dl.google.com` | Virtual phone `plenty-pixel-9a` (Android 16), made with `avdmanager`. Always start it with `-no-metrics`. Boot-tested 12 December 2026 |
| 9 | Node 22 | Fedora `nodejs22` 22.23.1 | Fedora | Already installed |
| — | `openssl-devel` | Fedora 3.5.9 | Fedora (installed by Declan, 13 December 2026) | Needed to build Dioxus's `dx` tool |
| — | `dx` (Dioxus's build tool) | 0.7.10 | `crates.io`, built here (`cargo install dioxus-cli --version 0.7.10 --locked`) | `~/.cargo/bin/dx`, 82 MB. Must match the `dioxus` library's version (0.7.12 was newer than any released library and warned). It brings its own Gradle setup (about 1 GB in `~/.gradle`) |
| 10 | Podman | Fedora `podman` 5.8.9, rootless works | Fedora | Already installed. Docker's own engine (`moby-engine`, `docker-cli` 29.9.3) is also installed and running as root; `podman-docker` clashes with it, so it isn't installed. `plentydev` isn't in the `docker` group |
| — | Headless Chromium | Fedora `chromium-headless` 159.0.8154.58 | Fedora (installed by Declan, 12 December 2026) | `/usr/lib64/chromium-browser/headless_shell`. Prints documents to PDF in the Plenty look: `node tools/docs-pdf/make-pdf.mjs <doc.md> <out.pdf>`. Started only for that, with no profile kept |
| 11 | Screen toolkits | Slint 1.19.1, egui (eframe) 0.38.0, Dioxus 0.7.10 with `dx` 0.7.10 (12–13 December 2026) | `crates.io` | Packaging: `cargo-ndk` + Gradle (both maintained; Slint documents it; Plenty Core guide §5), so no extra packaging tool. Slint's Android build needs `ANDROID_JAR=$HOME/Android/Sdk/platforms/android-36/android.jar` (cargo-ndk sets `ANDROID_PLATFORM` to the lowest API, which has no android.jar here). Trial code in `trial/<toolkit>` (each its own workspace) and `trial/android-<toolkit>` (Gradle wrappers, no code of their own). egui runs under Google's GameActivity (`androidx.games:games-activity:4.4.0`, plus `androidx.appcompat:appcompat:1.7.1` it needs), because AccessKit's Android adapter only works with GameActivity; `accesskit_winit` is added with `accesskit_android` on, which egui leaves off |
