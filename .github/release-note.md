# Plenty Core 0.22.0 (beta)

Plenty Gallery's pieces, shared by the family.

- **Photos** (plenty-photo, a new crate): the photo and video kinds, a photo's details from its EXIF, taking out where it was taken in place (nothing else in the photo moves), turning a JPEG by its orientation entry alone, and an edited copy that keeps the original's EXIF upright.
- **Parcels** (`plenty_sync::parcels`): the sealed-parcel calls Gallery and Files share, for sending photos and files to family through the inbox.
- **Photos and videos on the phone** (the shell's media, PlentyMedia and PlentyVideo): Android's media index, thumbnails, pictures decoded by the phone, saving into a folder (Pictures › Shared with me holds videos too), free space, the wallpaper, and Android's video player; a video's details, a frame from it, and trimming it by copying its samples (no encoding).
- **Answering another app** (the shell's reply, PlentyReply, shared with Files): when an app asks to choose one or more files, make one, or pick a ringtone, the files go back to it, or nothing.
- **A widget's photo:** a widget can show a picture, such as a folder's newest photo.

Everything in 0.21.0 still holds.
