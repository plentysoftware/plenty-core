# Plenty Core 0.23.0 (beta)

Plenty Music's pieces, shared by the family.

- **Playing music** (plenty-player, a new crate): a queue played on its own thread through the phone's speaker (AAudio), gapless from each song's own delay and padding (LAME, iTunSMPB, MP4 edit lists), crossfade that never cuts inside an album, an equaliser, levelling, the sleep timer's fade, and wake-up music that fades in.
- **More formats and streaming** (plenty-audio's `music` feature): Ogg Vorbis, ALAC, Matroska and WebM, AIFF and ID3v2, and songs read while they download, so a streamed song starts at once and a skipped one stops downloading.
- **What's playing, for the phone** (the shell's `playing`, PlentyPlaying): Android's own media session and media browser in one foreground service, with the notification, the lock screen, Bluetooth and car buttons, Android Auto's browsing, audio focus, what's playing out of (phone, headphones, USB or a Bluetooth device), the phone's own songs, and Plenty Clock's wake-up hooks.
- **A notice with a progress bar** (`notify::show_progress`), for downloads.
- **Fixed:** a speaker write that took frames is a success (ndk 0.9 reports AAudio's frame count as an error, so the speaker was reopened again and again and no sound came out).
- The shell's what's-playing piece is named `playing` so it sits beside Gallery's `media` (photos and videos).

Everything in 0.22.0 still holds.
