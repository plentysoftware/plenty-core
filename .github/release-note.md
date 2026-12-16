# Plenty Core 0.27.0 (beta)

Plenty Camera 0.21.1's pieces, shared by the family.

- **The live camera picture in its true shape** (the shell's `camera`): the picture now sits in a view of its own, sized to the camera's real shape. Full and Video cover the screen (centre crop), 4:3, 16:9 and 1:1 fit their box, never stretched, even for a frame while the camera starts. Its sizes are logged as `PlentyCamLayout`.
- **Faster photos:** the flash mode is given to the camera only when it changes, and as soon as it's chosen (`camera::flash`), which saves about 0.3 s a photo. Photo and Scan's live picture holds 24 to 30 frames a second in dim light. Changing tab or mode keeps the last picture on screen until the new one arrives. Timings are logged as `PlentyCamTime`.
- **Four flash icons** in plenty-ui: Auto, On when taking a photo, Always on and Off.
- `files::click` for a photo just taken.
- **Also in:** the working notes are no longer in the public repo, and the docs are in neutral words.

Everything in 0.26.0 still holds.
