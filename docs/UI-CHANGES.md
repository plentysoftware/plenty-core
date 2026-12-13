20261214 · Plenty Core look and behaviour changes · 1.0.0

# What Plenty Core's screens do differently, and what the documents need

Plenty Core's screens (`plenty-ui`) follow the Plenty Software Standard 2.4.0 and the app layout sheet 1.0.0. Where they now do something those documents don't say, or differ from today's Kotlin apps, it's listed here: what changed, when, why, and what each document or chat needs. Plenty Core keeps this list current. The Standard and the layout sheet belong to the Plenty Connect chat, so they're never edited here.

## Changes

| Date | What | Why | Where |
|---|---|---|---|
| 13 Dec | **Back** goes back a page or closes a dialog; on the main screen it closes the app | As today's apps | `PlentyWindow` |
| 13 Dec | **Messages show over Settings pages** ("Saved", "Paired with…") | Today's toasts show over any page | `SettingsPage` |
| 13 Dec | **The ⋮ menu**: a card under the ⋮, a tick on the current choice, red for the dangerous one; a tap outside or Back closes it | Kotlin `PlentyMenu` | `PlentyMenu` |
| 14 Dec | **Recycle bin** in the Settings sub-page style: header card, **Bring it back** on each item, **Empty bin** in red at the bottom behind a dialog | Calculator handover §4 #10. "Bring it back" is the Kotlin's word for the handover's "Put back" | `RecycleBin` |
| 14 Dec | **Make it yours**: Theme (Light, Dark, True black; True black for new installs; Follow phone shown only while it's carried over from a Kotlin app), App colour, Accent, Same colours in every Plenty app; **Widgets** at the top for apps with widgets, with **Widget style**: Match the app, Light, Dark; Style, Corners and Spacing kept; Names under the tabs only in apps with a bottom bar | Standard 2.4.0 §5, layout sheet page 5, Calculator handover §4 #13. Widget style's choices were given nowhere, so Plenty Core chose these three | `settings::make_it_yours` |
| 14 Dec | **"Switch to"**: a full-screen picker from the title, with search ("Search tools"), up to three recent ones, then groups two to a row; the one on screen outlined with a tick | Calculator handover §5.3 | `ModePicker`, `picker.rs` |
| 14 Dec | **Settings rows show their icons**, tinted in the accent, as today's apps do | Declan, on the phone | `SettingsList`, `icons.rs` |
| 14 Dec | **Icons Plenty Core draws its own way**: Send feedback as an outline (it was the one filled icon); a paintbrush for Make it yours (the palette read as a face); a ruler for Format (it had the same globe as Language and region); a one-colour Plenty Connect logo for its row, tinted in the person's accent; a plainer six-tooth gear for Settings (the old one looked like a sun) | Declan, on the phone, 14 December 2026 | `ui/icons/README.md` |

Also 14 Dec, the tool-screen pieces (Calculator handover §5.6): `TopBar` can make its title open Switch to (a ⏷ after the title, spoken "Basic. Switch to"); `AnswersCard` (rows of label and value, the main answer bigger in the accent, "—" when there's nothing yet, tap to copy); `Stepper` (−, the number, +; 48dp buttons, spoken "Fewer: People sharing"); number boxes are `TextBox` with the decimal keyboard, read by `tools::number` (the region's decimal mark, a point always works too, thousands marks only before exactly three digits). The shell copies a tapped answer with `files::copy_text`. Checked on the Pixel 9a with the sample's "Tool screen: Pay" (Settings, Sample checks): the handover's example gives $1,235.00 a week and $64,220.00 a year.

## For the Plenty Connect chat (the Standard and the layout sheet)

1. **Settings row icons** (Standard §8, layout sheet page 4): every main-page row has an accent icon. Plenty Connect's row uses the one-colour Plenty Connect logo; Make it yours a paintbrush; Format a ruler; Language and region a globe; Send feedback an outline speech bubble with "!".
2. **The Settings gear** (Standard §5.1, "always a gear"): it's now a plain six-tooth gear. The Standard could show it, so no app draws a spiky one.
3. **Widget style** (layout sheet page 5): its choices are Match the app, Light, Dark.
4. **Recycle bin** (layout sheet): the sub-page style above, and the word **Bring it back**.
5. **A GitHub standard** (Declan, 14 December 2026): every app's GitHub page looking the same: the README's layout, the links, the help questions, the screenshots (Pixel 9a, true black, the same screens in the same order) and the wording. Plenty Core will draft a proposal from today's repos for the Standard's next version. Each release's own steps are in `docs/APP-RELEASE.md`.
6. The Calculator handover's own list (its §12) still stands: an app's own top-bar icons (like History); Notifications hidden when an app has none, Permissions "hidden when the app needs none"; Calculator's exception in §19.6; Calculator's picker in §18; the listing's new tools at release.

## For the Plenty Apps chat (today's Kotlin apps)

Today's apps still have the filled Send feedback icon, the palette for Make it yours, the globe for Format, and the spiky gear. If they should match the Rust apps before their rewrites, those four icons change in `plenty-apps` (`res/drawable/plenty_ic_feedback.xml`, `plenty_ic_palette.xml`, Format's row, and the gear). Nothing is needed otherwise: each app gets the new look when it's rewritten.
