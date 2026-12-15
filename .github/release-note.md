# Plenty Core 0.17.0 (beta)

Plenty Budget's pieces, shared by the family.

- **Reading text in pictures** (plenty-ocr): on the phone, in pure Rust (ocrs), with nothing sent anywhere. The models are fetched by `tools/ocr-models.sh` and pinned by SHA-256. They are CC BY-SA 4.0 (from the HierText dataset) and credited as their author asks. First used by Budget's receipts; Recipes and Camera come next.
- **First open's setup steps:** StepScreen, radio cards, a tick-box list and "Write your own". First open can draw an app's full-colour icon whole (`whole-icon`).
- **Money and charts:** the period switcher, a donut chart and bar rows with spoken summaries, a chart palette with 3:1 contrast, a progress bar (also in widgets).
- **Settings:** a colour swatch picker, a time row, and rows whose wrapped second line no longer overlaps the next row.
- **Icons:** account, goal, export.
- **Backups:** `plenty_backup::csv`, the shared formula guard and quoting for spreadsheet exports (Standard §4.4). `files::asset` reads files shipped in the app.
- `PlentyWindow::take-back-focus()`, so a screen change that keeps Back's depth doesn't leave focus in an old text box.

Everything in 0.16.1 still holds.
