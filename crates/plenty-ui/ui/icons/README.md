# plenty-ui icons

White line icons on a 24 × 24 grid, 2 wide with round ends, tinted in the accent by the pieces. Never edited by hand
unless listed under "Plenty Core's own". `crates/plenty-ui/src/icons.rs` hands them out by name.

## Today's Settings row icons (from the Kotlin)

Converted from plenty-apps commons `res/drawable/plenty_ic_*.xml` by `tools/icons/convert.py` (which also converts a rewritten app's own icons with `--from <drawable folder> <prefix>`) (a test checks they're
still the Kotlin's): about, accessibility, archive, backup, bell, bin, block, call, checklist, data, filter, globe,
help, home, import, info, key, language, lock, message, person, send, shield, sort, sync.

## Plenty Core's own (Declan, 14 December 2026)

| Icon | Used for | Why |
|---|---|---|
| `feedback.svg` | Send feedback | The Kotlin's was the one filled icon among outlines; this is an outline like the rest |
| `palette.svg` | Make it yours | A paintbrush: the Kotlin's palette read as a face at this size |
| `format.svg` | Format | A ruler: Format had the same globe as Language and region |
| `plenty-connect.svg` | Plenty Connect | A one-colour Plenty Connect logo (a shield inside two sync arrows), tinted like the rest so it follows the person's colours |
| `gear.svg` | The Settings cog, every top bar | A plain six-tooth gear: the stand-in's thin spikes looked like a sun from a distance |
| `pin.svg`, `pin-filled.svg` | A card's pin in `ArrangeGrid` (unpinned, pinned) | From Plenty To Do's design (14 December 2026), for every app with pinned cards |
| `minus.svg` | Zoom out on the map picker and the zoomable picture | The partner of `plus` (branch `weather-core`) |
| `place.svg` | The map picker's pin | A plain map pin (branch `weather-core`) |
| `play.svg`, `pause.svg` | The timeline's Play and Pause | Plenty Weather's radar playback (branch `weather-core`) |
| `backspace.svg` | The number keypad's delete key | Calculator's own delete key, moved here when Clock's keypad needed it too (Standard 3.1.0 §5.4) |

## Stand-ins

back, chevron, clock, more, plus, close, check, search: plain drawings of our own, until a design chat draws the rest of
the Plenty icon set (STATUS, Open questions).
