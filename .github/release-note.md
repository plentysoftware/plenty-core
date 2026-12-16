# Plenty Core 0.25.0 (beta)

Plenty Calendar's pieces, shared by the family.

- **Calendar pieces for screens** (plenty-ui's `calendar`): the month grid with each day's events, the week and day time grid with event blocks and the line for now, the year of small months, an event card, and the bar of actions with a raised + in the middle.
- **Android's calendar store, both ways** (the shell's `calstore`): the phone's own calendar accounts (DAVx⁵, Google and others) read and written through their own sync, and an app's own read-only account, so other apps (Plenty Clock, widgets) can see a copy of its calendars.
- **Contacts' birthdays and anniversaries** (the shell's `contacts`), read only, after asking with a plain reason. Names are never logged.
- **Reminder sounds as Calendar had them** (the shell's `calnotify`): each calendar's reminders play on the stream chosen in "Plays as" (alarm, ringtone, notifications or system), through Do Not Disturb, with or without vibration; "Keep ringing" makes a reminder sound until it's dismissed; channels left from older choices are tidied away.
- **Fixed:** the time grid scrolls with the newer content size, as Slint asks.

Everything in 0.24.0 still holds.
