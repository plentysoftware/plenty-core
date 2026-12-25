# Plenty Core 0.34.8: the new look

**Every Plenty app gets the approved redesign's look.** This is the Plenty Core the apps move to in the new-look round. Here's what changes for the people using them.

## What you'll notice

- **Dialogs and menus are one width**, centred, never edge to edge, over a soft blur, with Cancel at the bottom right.
- **Sharing is roomier**: each way to share has its icon and a line saying what it does.
- **Allow screenshot once**: when a screenshot is blocked, you can let that one through. It's taken and saved for you, and nothing else changes.
- **QR codes carry the logo of the app you're sharing from.**
- **Calmer screens**: softer surfaces and corners, icons in soft tiles, fainter lines between rows, tonal second buttons, and no word left alone on a line.
- **Notifications line up**: the icon, the title and the first line sit on one grid.
- **New pieces** the apps use: call history by day, message bubbles, a compact dial pad with Call in thumb reach, sheets from the bottom, and progress cards.
- **Times and counts read as people say them**: "2 h 18 min", "29 August", "2,500".

## For app makers

What each app changes when it moves from 0.34.7 is in `CHANGES.md` under 0.34.8, "What each app must do": handle `Answer::once`, set the QR logo, use `PlentyTheme.line` and the new corners, and pass `key-size: 64px` to `DialKeys` on a call.
