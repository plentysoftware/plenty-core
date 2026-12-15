# Plenty Core 0.18.0 (beta)

Plenty Notes' pieces, shared by the family.

- **Writing with formatting** (plenty_ui::markdown): the Markdown editor with the 13 formatting tools working on the selection, the formatted view (headings, lists, tick boxes you can tap, links, photos in place, tables), Find, and FormatRow, MarkdownEditor, MarkdownView, FindBar and GroupedMenu (the grouped ⋮ menu with Sort by and Show as).
- **Locked notes** (plenty_crypto::notelock): the `plenty-lock v1` format and sealed files exactly as Plenty Notes 0.20.4 wrote them (AES-GCM, PBKDF2-SHA256), checked against 0.20.4's own code.
- **Picked folders** (plenty_store::tree, DirTree, and the shell's DocTree through Android's document provider), with a check that the folder can be written.
- **Printing and A4 PDFs** (plenty_shell::print, plenty_pdf::document: a note on A4 pages with photos and page numbers).
- The screen turning off (`screen::listen_off`, `off_count`), a share's subject (`widget::opened_subject`), back to the home screen after a widget's setup (`widget::done_setting_up`), and search boxes that take the focus (`search-focus`).
- **A fix for every app with a help page:** Help opened a page that doesn't exist; it now opens the app's help page.

Everything in 0.17.0 still holds.
