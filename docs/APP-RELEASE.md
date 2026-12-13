20261214 · Plenty app release checklist · 1.0.0

# Releasing an app rewritten on Plenty Core

Declan's word, 14 December 2026. For every app, starting with Plenty Calculator. It goes with the rewrite's inventory (`docs/REWRITE.md` in the app's repo).

1. **All in Rust:** the app's own Kotlin and Fossify code is gone; the repo builds the Rust app (plenty-ui, plenty-shell) and every check is green.
2. **Merge and release** only with Declan's go (merging into `main`; a 1.x release).
3. **GitHub updated throughout:** the README (what it does, the features, how to get it, help questions, credits for every crate), the help page (`#help`), the links, What's new, and the release note, so nothing still describes the Kotlin app.
4. **Screenshots on the Pixel 9a:** every screen the listing shows, plus Settings, in the true black theme. Only the app, never anything personal: a screenshot is taken only while the app is in front, and only of test data. Put them in the repo (where its README and listing take them from) and in the inbox: `4-Apps/<App>/Screenshots/`, named `YYYYMMDD <App> <screen>.png`, with the app's card saying where they are.
5. **The inbox kept tidy:** the card's Where it's at, the log, older screenshots and handovers to `9-Old/`.
6. **The GitHub standard:** once the Standard has one (proposed to the Plenty Connect chat, see `docs/UI-CHANGES.md`), each repo's page follows it: the same layout, links, help questions, screenshot style and wording.
