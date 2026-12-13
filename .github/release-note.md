# Plenty Core 0.10.0 (beta)

Everything Plenty Calculator needs from the shared pieces, so it can be the first app rebuilt in Rust. Nothing changes for anyone using the apps yet: no app uses it so far.

**What's new**
- **Make it yours, as the Standard says**: Theme (Light, Dark, True black, which new installs start on), App colour, Accent, Same colours in every Plenty app, and a Widgets section with Widget style (Match the app, Light, Dark).
- **Settings rows have their icons**, in your accent colour. A few are simpler than today's: a plain gear, a paintbrush for Make it yours, a ruler for Format, Send feedback as an outline, and a one-colour Plenty Connect logo.
- **Clearer words**: "Sync with another device", "Transfer between devices" and "Bring in a copy", because it isn't always a phone.
- **The recycle bin** as a Settings page: Bring it back on each item, and Empty bin at the bottom.
- **"Switch to"**: tap an app's title to pick a tool or mode, with search and your recent ones.
- **Tool screens**: number boxes that read numbers the way your region writes them, answers you tap to copy, and − and + buttons.
- **Home-screen widgets, a Quick Settings tile and shortcuts**, and a rebuilt app keeps the ones you've already placed.
- **Your settings and recycle bin come across** when an app is rebuilt in Rust: the old app's files are read, never changed.
- **Apps without Plenty Connect** never ask about it when you bring in a copy from another device.
- **The screens check** now goes through every screen on six screens: normal, large text, a small phone, a tablet, sideways, and dark.

- **For the apps' own code**: the Settings every app shares now runs from one place (pages, search, choices, the Kotlin apps' setting keys), so each app only adds its own pages; lists can be grouped by Today, Yesterday and Earlier this week; first open can be one screen for an app with nothing to set up; Paste, and a small tap you can feel on each key.

**Not yet:** the contacts shared between Talk, Contacts, Phone and Messages (it arrives with the first app that needs it).
