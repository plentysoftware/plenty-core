# Plenty Core 0.31.2 (beta)

Three fixes to the screens check (`tools/screens.py`), the walk every app's Screens check takes through its own screens. Nothing in the apps themselves changes.

## What's fixed

- **A choice of one is put back as it was.** The walk taps every switch and choice and then puts it back. A second tap on a choice of one (Petrol · Diesel · Electric · Plug-in hybrid, Female · Male, a list's All · Dropped · On sale) doesn't undo it, so the walk's last choice stayed, and a form's Save then kept it: Refuel's Hatchback became a plug-in hybrid and the walk couldn't find it again. Now the choice that was on before is tapped again.
- **A row whose words change with a Save is still found.** After a form's Save the walk opens the form again from its list to walk the rest. A row whose words changed (the car's fuel in "Hatchback, Main car. Petrol · U91 · 50 L") is now found by its name, its words up to the first comma or full stop, when only one row has it.
- **Never "Stop watching".** Like Delete and Remove, buttons that send a thing out of its list (Stop watching, Stop sharing, Stop following, Unsubscribe and the like) are never tapped: Price Tracker's walk stopped watching the coffee machine and then couldn't open it again.
- **"Save your changes?" is answered.** Back from a form the walk changed asks before leaving; the walk now chooses Don't save (or an older app's Throw away) and carries on. Health's walk stopped at About you there.

## What each app changes

- **Nothing in its code.** Each app's Screens check picks the fixes up at its next Plenty Core update (the `plenty-core` submodule at `v0.31.2`).

Everything in 0.31.1 still holds.
