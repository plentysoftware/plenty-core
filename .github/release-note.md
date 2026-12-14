# Plenty Core 0.12.0 (beta)

Everything Plenty Clock's rewrite needs, for any app that rings, reads aloud or works before the phone is first unlocked. Apps that don't use these pieces gain no permissions and look the same.

**Alarms that always ring**
- Exact alarm-clock alarms, set again by themselves after a restart (even before the first unlock), a change of time or time zone, and an app update. The plan of rings lives in storage that can be read before the first unlock.
- A ringing service on the alarm stream that rings through Do Not Disturb, fades in without ever starting silent, falls back to the phone's alarm sound (and then a beep) so it's never silent, vibrates in a pattern, and shows a plain ringing screen over the lock screen. "Stop ringing after" stops the sound only.
- Whether exact alarms, full-screen alarms, the ringing notifications and battery saving would stop an alarm, and the Android page to fix each.

**More from the phone**
- Reading aloud (voices, speed, a "Stop reading" notification), the phone's sound picker, reading the phone's calendars (read-only), the screen saver, keeping the screen on and screen brightness, notification channels with their existing ids.

**New screen pieces**
- Group chips in the top bar that scroll sideways, pinned lines under the bar, a group label with its switch, a warning card with Fix it, a two-way choice, day circles that start on your first day of the week, a slider, a number keypad, tonal buttons, and Plenty time and date pickers.
- Settings: an "Always on" notification kind, a reason under each Permissions row, and the Stays on this phone note as its own card ("never sent").

**Also:** the Plenty Software row at the bottom of Help and About (0.11.1).
