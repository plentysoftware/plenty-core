# Plenty Core 0.11.0 (beta)

The family look and the shared Settings, as the Plenty Software Standard 3.1.0 and the app layout sheet 2.1.0 now say (Declan's answers, 14 December 2026). Apps pick it up when they move to this version; nothing changes for today's apps until then.

**The look**
- **The bottom bar:** the tab you're on has a pill in a lighter shade of the bar, with a white icon and its name in bold. The accent no longer goes on a bar. An action tab (Voice Recorder's Record) keeps an accent pill.
- **Chips in the top bar:** the chosen one filled white with the bar colour's words, the others outlined.
- **Section labels** are small and grey.
- **Every Settings page's header card shows an icon:** the app's own on the main page, the page's icon on an app-colour tile on the others. The Recycle bin row now shows › like every row that opens a page.
- **Accent words read better:** wherever the accent is too faint as text on the page or a card, a lighter (or darker) shade is used, so it reads at 4.5:1. Buttons keep the accent.

**Settings**
- **Backups:** once a day keeps the newest 7, once a week the newest 4, and you can choose how many to keep. On a Plenty Connect server that takes them, the copy there has no size limit of its own: it counts towards your storage.
- **Screenshots are off to start with in every app.** Android blanks a screenshot; then the app says "Blocked for privacy" and asks once whether to allow them in this app. Android 14 and newer tell the app when a screenshot is tried; on older phones the question comes the first time Privacy and security opens.
- **Going online:** Privacy and security lists every website or service the app reaches, each with its own switch.
- **The recycle bin** can be turned off (things then go straight away, after one question), and has **Export the bin**. New words for deleting something for good, and for something another service holds (a Jellyfin playlist, a cloud file).
- **Money** shows with or without marks between the thousands ($1,234.00 or $1234.00), set in Format.
- **Settings › Plenty Connect** gains a "Stays on this phone" note under What this app sends; **Notifications** says when the household's settings are in use.
- **"device" instead of "phone"** in pairing, Transfer between devices and sending ("Pair a device", "Send to a device nearby").

**First open**
- One screen for an app that syncs, with **Join Plenty Connect** as a third button; **Use Plenty Connect?** lists what the app syncs.

**For people who use Voice Access or Switch Access:** buttons are now marked clickable, so both offer them (a one-line fix to AccessKit, carried in Plenty Core until AccessKit has it).

**Also in this version:** the pieces the Plenty Connect server and phone app (0.30) were built with, now on `main` for every app: the server's sealing at rest (`plenty-crypto::atrest`), the comparison tool (`tools/compare`), number cards, Needs you, big choices, a first-open footer link, Row summaries and initials, a menu on Settings pages, another app's name and icon, opening another app, and the phone's 12 or 24-hour setting.
