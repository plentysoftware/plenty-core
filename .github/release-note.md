# Plenty Core 0.35.1 (beta)

**What Plenty Talk was waiting on, and the pieces for its Messages update: voice messages, link previews, reactions with any emoji, suggestion chips, swipe rows, the media grid, text size by pinch and a look for one person. Also dialogs that read well sideways, and Settings rows that always fit.**

## What you'll notice in the apps

- **Voice messages** fit under your carrier's picture-message limit. The phone records in its own format, stops by itself at the longest length that will send, and can turn the message into words on the phone.
- **Reactions:**
  - six quick reactions and a + for any emoji;
  - a sheet of about 440 emoji with search, groups and Used lately first;
  - each emoji has a spoken name for screen readers;
  - the reactions under a message show their counts.
- **Link previews** don't load by themselves for unknown senders. Tap to load one once, and the blue ⓘ says why it's off. Nothing is fetched until you tap.
- **Suggestion chips** under a message: Add to Calendar for a day or time, Open in Maps for an address, Add to To Do, Copy and Save to Notes for a one-time code. They're found on the phone and never sent anywhere.
- **Swipe rows:** swipe right to archive. Swipe left only shows Delete, which asks first. No swiping (in Accessibility) turns swiping off, and everything a swipe does is also in the hold bar and ⋮.
- **The media grid** shows a conversation's photos and videos by month. Hold to choose several.
- **Text size by pinch:** two fingers make a conversation's words bigger or smaller, snapping to the app's Text sizes, and the size is kept.
- **A look for one person** (off by default): their bubbles and yours in colours you choose, with a soft glow of their colour. The words on the bubbles are always easy to read.
- **Dialogs held sideways** show the whole question with the buttons under it, and the title always stays in view. A long list scrolls between the title and the buttons, and the dialog keeps more room when the keyboard is up.
- **Settings rows always fit:** at large text, a row's value goes under its title, and no page is wider than the phone.
- **Hide from screenshots,** once switched off, stays off after the app restarts.
- **Asking twice works:** a question asked from inside another question's answer ("Are you sure?") opens properly, and no longer closes the app.
- **Casting finds TVs** on more Wi-Fi networks. It stays hidden until it's proven on real receivers.

## For app makers

Everything each app changes when it moves from 0.35.0 is in `CHANGES.md` under 0.35.1. That includes:
- `plenty_shell::voice_message`;
- `telecom::Sim::sub`;
- `conversation::Message::bubble`;
- `rows::Op::yield_allowed` and `rows::batch_done`;
- `first_frame::new_window`;
- `lock::check`, for checking App lock's PIN alone;
- the Messages pieces in `pieces/messages.slint`, with `plenty_ui::emoji`, `suggest`, `person_look` and `pinch`.

An app that writes out every field of `rows::Op` adds `yield_allowed`, or ends with `..Op::default()`.
