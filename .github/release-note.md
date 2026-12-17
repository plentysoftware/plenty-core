# Plenty Core 0.30.1 (beta)

Two fixes for small phones at large text, found by Plenty Wallet's Looks check on a 720 × 1280 phone.

## What's in it

- **Nothing sits under the gesture bar any more.** The shared screens that scroll (Settings pages, chooser screens such as Wallet's Add › "Another wallet app", the recycle bin, the mode picker, the list picker) used to scroll their content behind the gesture bar. The room for the bar is now taken once, below the scrolling part, so the list stops above the bar. The join screen and the receipt viewer had no room for the bar at all; they now have it too.
- **Rows grow with their words.** At large text on a small phone, a row whose name or line wraps onto more lines is now as tall as its words need, instead of being drawn over the next row. This covers the rows with a colour or an ⓘ in Settings, the rows in "Needs you", and ticked lists. Ordinary rows and switch rows already did this since 0.17.0.
- **The screens check finishes the new apps' first opens** (`tools/screens.py`, from Plenty Core's `screens-tool` branch, used by the seven new apps): it presses a last step named for the app ("Start using Little Joey"), a last step that is a form with Save (Refuel's Your car), and the plain choice of an app made for a server ("Use Find on this phone only"), so the check reaches the main screen; and it doesn't press "Scan the QR code" on the emulator, which has no camera.
- **The screens check** can join variants with "+" (`small-phone+large-text`), and opens Settings rows the walk may not reach (`PLENTY_SCREENS_ALSO`), pictured at their top and scrolled to their end. Plenty Core's own Screens run now checks the small phone at large text too, and the sample's chooser screen.

## What each app changes when it updates to 0.30.1

Nothing. Apps pick these fixes up at their next update to Plenty Core. An app that draws its own scrolling screen should take the bottom inset the same way: `padding-bottom: PlentyTheme.inset-bottom` on the screen's own layout, outside the `ScrollView`, never inside the scrolled content.

Everything in 0.30.0 still holds.
