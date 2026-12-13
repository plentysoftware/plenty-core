20261214 · Plenty app release checklist · 1.2.0

# Releasing an app rewritten on Plenty Core

Declan's word, 14 December 2026. For every app, starting with Plenty Calculator. It goes with the rewrite's inventory (`docs/REWRITE.md` in the app's repo).

1. **All in Rust:** the app's own Kotlin and Fossify code is gone; the repo builds the Rust app (plenty-ui, plenty-shell) and every check is green.
2. **Merge and release** only with Declan's go (merging into `main`; a 1.x release).
3. **GitHub updated throughout:** the README (what it does, the features, how to get it, help questions, credits for every crate), the help page (`#help`), the links, What's new, and the release note, so nothing still describes the Kotlin app.
4. **Screenshots on the Pixel 9a:** every screen the listing shows, plus Settings, in the true black theme. Only the app, never anything personal: a screenshot is taken only while the app is in front, and only of test data. Put them in the repo (where its README and listing take them from) and in the inbox: `4-Apps/<App>/Screenshots/`, named `YYYYMMDD <App> <screen>.png`, with the app's card saying where they are.
5. **The inbox kept tidy:** the card's Where it's at, the log, older screenshots and handovers to `9-Old/`.
6. **The GitHub standard:** once the Standard has one (proposed to the Plenty Connect chat, see `docs/UI-CHANGES.md`), each repo's page follows it: the same layout, links, help questions, screenshot style and wording.
7. **F-Droid updated:** the release reaches the Plenty Apps F-Droid repo (`plentysoftware/plenty-fdroid`). Its own schedule runs only every 9 to 15 hours (GitHub throttles it), so either the app's release workflow tells it straight away (its last step, with the repo secret `PLENTY_FDROID_DISPATCH`: a fine-grained token for plenty-fdroid, Contents read and write), or run its workflow by hand (`gh workflow run repo.yml --repo plentysoftware/plenty-fdroid`). Check the live index lists the new version (`https://apps.plentysoftware.org/repo/index-v1.json`).
8. **One APK per phone processor** for a Rust app (arm64, armv7, x86_64), version codes × 10 + 1/2/3 with arm64 highest (Calculator's `android/app/build.gradle.kts`), so each download is about a third the size; run the app's **Update test** workflow after release.
9. **Only one fallback kept** (Declan, 14 December 2026, the standard protocol): once the new release is live and its APK downloads, delete every older GitHub release except the one just before it (its APK and notes stay as the fallback). Tags stay. Write what was deleted in the app's STATUS.
