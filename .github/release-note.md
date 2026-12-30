# Plenty Core 0.35.2 (beta)

**The data lock now covers the whole of an app's data on the phone, and new pieces for the next app updates: widgets in the new look, Send my settings, the scanner frame, a lost phone that rings, I'm OK, one My card across the apps, the emergency sheet and the admin's letter, and the safety page. Also lists with room under the last row, and stricter checks.**

## What you'll notice in the apps

- **Lock the data on this phone covers everything:** while it's on, the whole database is encrypted, and so are kept files and thumbnails. Turning it on or off copies the data into a new file, swapped in only once it's whole, so a phone that stops part-way keeps the old one. Any copy made for another app is removed when the lock goes on.
- **Widgets in the new look:** Solid, Tinted, Glass or Clear, in the app's colours, the theme's, the wallpaper's or one colour, with round, soft or square corners. A live preview shows each widget before you add it, and the words are always easy to read.
- **Widgets, tiles and shortcuts** in one page in Make it yours, each with how to add it.
- **Send my settings:** copy an app's settings, group by group, to another of your phones, to someone at home, or to a file. Privacy groups start unticked. Secrets and this phone's own settings never go. The other side chooses which groups to use.
- **The scanner frame** outlines each line the text reader found, with a row of chips under the picture to choose one. Text is read on the phone, and nothing is sent anywhere.
- **A lost phone that rings:** rung from another phone, it rings at full volume over the lock screen with the finder's line ("Found it? Ring Alex on 0491 570 006") and one big Stop ringing. It stops by itself after 5 minutes.
- **I'm OK** opens full screen, in large text. Its buttons ask for the phone's unlock first, and once you answer it can't be tapped again.
- **One My card:** the other Plenty apps read your My card from Contacts instead of keeping their own.
- **The emergency sheet and the admin's letter** look the same on screen as they print, and save as A4 PDFs.
- **Statistics** show big numbers, a week strip and bars, counted on the phone.
- **Lists leave room under the last row**, so the round + never covers one.
- **The safety page** in Settings › About, for apps that give health, child-care or safety information, shows their warnings and where their facts come from.
- **Forms** have a round × to remove a value, and a ring around one read from a picture.

## For app makers

Everything each app changes when it moves from 0.35.1 is in `CHANGES.md` under 0.35.2. That includes:
- Open the store, then apply the lock, before reading anything (`StoreError::Locked` until then, `StoreError::Damaged` for the wrong key).
- `Store::open_kept` gives a `KeptFile`. Hand other apps `Store::plain_copy(hash, &files::shared_folder(phone)?)`.
- `notify::Notice::unlock_first` and `alarm::Ring::look` are new fields (`..Default::default()` is enough).
- The app's `docs/STATUS.md` must be 40 lines or fewer (app-lint), with its history in `docs/HISTORY.md`.
- cargo deny: copy the template's `deny.toml` exception for `sqlcipher-src`.
- `CardList`, `PeopleRow` and `ArrangeGrid` look different without a change.
- There are two `Found` types, `plenty_ocr`'s and `plenty_ui::viewfinder`'s.
- rusqlite 0.43 (one SQLite in the build).
- Builds are bigger and longer, because OpenSSL is built for each phone type.
