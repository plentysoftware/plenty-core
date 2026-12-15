# Plenty Core 0.21.0 (beta)

Plenty Voice Recorder's pieces, shared by the family.

- **Sound** (plenty-audio, a new crate): WAV written as it goes and repaired after a crash, FLAC and MP3 (LAME) of our own, M4A and 3GP through the phone; decoding, trim and cut, playback at 0.75× to 2× with the pitch kept, and skip silence.
- **Writing down speech on the phone** (plenty-transcribe, a new crate): whisper.cpp with FUTO's English models pinned by SHA-256, a queue on disk, and lines that end with their piece. Builds for 64-bit and 32-bit ARM phones (`tools/android-bindgen.sh`).
- **The recorder service** (PlentyRecorder): the foreground service with a three-button notification (Pause, Mark, Save). It loads the app's Rust library first, so the sound reaches Rust.
- **The waveform:** live, seekable, with markers and trim handles, read aloud as a slider. A tap away from a handle moves where it plays from.
- **Message buttons** take their own word (such as Name it beside Undo), and the shell can stream to a picked file (`open_write`).

Everything in 0.20.0 still holds.
