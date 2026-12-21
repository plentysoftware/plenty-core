# Plenty Core 0.34.0 (beta)

**Your things stay in step, and every Plenty app looks and asks the same way.** This is the Plenty Core every Plenty app moves to in the UI round, released as 0.23.0. Here's what changes for the people using them.

## What you'll notice

- **Syncing you can trust.** Every app syncs the same way now. It brings your own things back first after a reinstall or on a new phone, then sends and fetches. If bringing them back fails, you still see what's on the server, and nothing is sent under the wrong name until it works.
- **Every 15 minutes, in every app,** unless you chose something else. An app that was left on its old default of an hour moves to 15 minutes; a time you picked yourself stays.
- **Sync's status tells the truth.** Settings › Plenty Connect says when the last sync worked, what's waiting, and one problem at a time in plain words. "Syncing…" shows only while a sync is really running, and the Plenty Connect app sees the same.
- **Joining shows what it's doing.** After you join, a loading bar runs while your things come down, then "Got it". If an app on the phone is already joined, the next one joins through it (the Plenty Connect app first). If a phone was removed from the household, one tap joins it again.
- **Bring in a backup from Plenty Connect** when you join, where your household keeps them.
- **Leaving always works,** even when the server can't be reached. "Can't reach the server" now says which address it tried.
- **One permission at a time.** Each app asks at setup only for what it needs from the start (with Not now), and for the rest when you first use that feature. When Android needs a switch turned on, it opens that switch's own page and brings you back to the app when it's on.
- **Menus look the same everywhere.** Sort, add, Share and filter menus open in the middle of the screen over a soft blur, with Cancel at the bottom right; tap outside to close. The ⋮ menu opens beside the ⋮.
- **The top bar is in one order** in every app: search, refresh, filter, sort, the app's own, ⋮, Settings.
- **Search you can see.** The search box keeps its words and your keyboard, has a × that clears it, and stays open while it holds words. A search with no matches says so, with Clear search.
- **A loading bar and spinners** whenever an app is busy, and pull to refresh without white corners.
- **Sliders, wheels and maps hold the page still** while you drag them, so the page no longer scrolls under your finger.
- **Pictures fit** when they open, and double-tap to zoom.
- **Lists and tiles** have the same spacing in every app, and icons line up.
- **Calls** (Plenty Talk): one call screen for ringing and talking, round dial keys of one size, and the same row for every person.
- **Camera:** white balance in Kelvin, exposure lock, and the real exposure a photo used.

## For app makers

What each app changes when it moves from 0.33.0 is in `CHANGES.md` under 0.34.0, "What each app must do". In short: the round (`SyncApp`, `sync:` and `door: plenty_shell::family::core_door` in `app_hooks!`), the join runner, top-bar actions by kind, the one menu, Core's search rule, `permission::fix`, and `PlentySlider` without `height` or `min-height`.

## Coming in 0.34.1

Newer libraries and the security advisory check, the layout check in the screens walk, the shared app workflows and signing template, and faster checks. It slots in under the apps without redoing their 0.34.0 work.
