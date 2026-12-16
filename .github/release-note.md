# Plenty Core 0.24.0 (beta)

Plenty Camera's pieces, shared by the family.

- **The camera** (the shell's own camera library, on CameraX): the live picture under the app's screen (its sizing is still wrong on the Pixel 9a, squashed with black bars: a known problem, to be fixed in a later version); photos and video saved straight into the camera folder; the torch, zoom, focus and brightness; manual ISO, shutter, focus and white balance; the phone maker's Night and Portrait; the camera's own face finding; small grey frames for reading codes and pages; and what each of the phone's cameras can do. Only apps that use the camera carry it.
- **More from the camera:** a flash that stays on (the torch, before and while taking, off when the app goes to the background); slow motion at 120 or 240 a second; time-lapse made on the phone as it films; a RAW (DNG) file beside each photo where the phone can; HEIC photos from Android 9; and a clear word when a video is filmed without sound.
- **Reading codes** (plenty-codes, a new crate): QR codes and barcodes in a camera frame or a picture, in pure Rust.
- **The quick panel and the action card:** a panel that rises from the bottom with chips and switches, and a card for what a scan found, with its buttons.
- **A see-through screen:** an app's window can let the live camera picture show through where it draws nothing. (Not yet right on a phone: see above.)
- **Saving any file into Documents or Download** through Android's media store, such as a scanned PDF into Documents/Scans.
- **Widget style** in Make it yours shows only for apps with a home-screen widget.
- **Long words in rows:** a long file name with no spaces now breaks onto the next line instead of making the whole page wider than the screen.

Everything in 0.23.0 still holds.
