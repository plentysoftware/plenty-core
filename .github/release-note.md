# Plenty Core 0.29.0 (beta)

Plenty Bookmarks 0.1.0's pieces, shared by the family.

- **Links** (`plenty-links`, a new crate, pure Rust): tracking keys taken out of addresses (and nothing else changed), match keys for links saved twice, page details (title, site, pictures, icons), readable page copies (`libreadability` with `ammonia`; pages with no article are refused) and their Markdown for the reader, link checks with every redirect hop checked, and browser bookmarks: Netscape HTML from Firefox, Chrome, Edge, Brave, Vivaldi, Safari, Pocket and linkding, and XBEL from floccus, both ways.
- **Tags** (`plenty_ui::tags`, `TagChips`, `TagPicker`): chips that wrap onto more lines, the picker with suggestions as you type and "Add 'cooking'"; case and accents don't make a new tag. A tag too long for the line ends in "…".
- **The reader** (`plenty_ui::reader`, `ReaderView`, `ReaderPanel`): an article in its own size, spacing, theme and font, saying where you're up to; the Text and theme panel.
- **A row with a progress bar** (`ProgressRow`), for reading lists.
- **Locked containers** (`plenty_crypto::container`, `plenty_ui::locked`): folders sealed end to end with a key from a password typed once on each phone, opened after that with the fingerprint, face or PIN; they lock again after a set time.
- **Folder icons and colours** (`plenty_ui::folders`), new icons, and `widget::opened_component`.
- **`bookmarks`** in Core's collections, and Plenty Bookmarks in the family's packages.
- **Region:** Australia's week starts on Monday in every app (the table, made on a computer, said Sunday). A first day chosen in Format, or the phone's own, still wins.

Everything in 0.28.0 still holds.
