# accesskit_android 0.9.1, with five changes by Plenty Software

AccessKit's Android adapter (MIT or Apache-2.0, https://github.com/AccessKit/accesskit), exactly as published on
crates.io at 0.9.1 (the version Slint's screen-reader branch uses), with changes in `src/node.rs`, `src/filters.rs` and
a new `src/clip.rs`:

- a node that can be clicked also calls `AccessibilityNodeInfo.setClickable(true)`, so Voice Access and Switch Access
  offer Plenty apps' buttons (they read `isClickable`; AccessKit only added the click action);
- a switch (`Role::Switch`) is given Android's class `android.widget.Switch`, as Android's own switches are, rather
  than `android.widget.ToggleButton`, the class of a checkable button (Plenty Core 0.34.1: TalkBack says "switch", and
  the screens check tells an on/off switch, which must change when tapped, from a chosen choice tapped again);
- a page that still shows under a menu or a dialog leaves the tree (Plenty Core 0.34.7, the Standard §6.7b point 12):
  a node whose `accessible-id` (AccessKit's author id) is `plenty-covered` is left out with everything inside it, and
  one whose id is `plenty-screens` is left out itself with its insides kept. Plenty Core's `PlentyWindow` gives the
  app's screens, the choose page, the join page and the menu one or the other, so TalkBack and the screens walk read
  only what's on top, while the page under it stays drawn, dimmed;
- a node whose author id starts with `plenty-text:` (a piece's drawn size, `plenty-text:<needed>:<given>:<align>`,
  Plenty Core 0.34.7) gives it to Android as its view id (`setViewIdResourceName`), so the screens walk's layout rules
  (`tools/layout_rules.py`) see words cut short or running over the next button, which the bounds alone don't show.
- a node inside a scroller marked `plenty-clip` (Plenty Core's menu, quick panel and dialog lists; the scroller itself
  is left out of the tree, its insides kept) is given only the part of its box that shows, and when it's scrolled right
  out of sight it isn't visible to the user (`setVisibleToUser(false)`; AccessKit always said visible). Slint gives a
  row scrolled out of a list its whole box: sideways, the sound chooser's fourth choice was told to TalkBack and the
  screens walk as on screen over the dialog's Cancel row (Plenty Core 0.34.7, Screens 51788736902). The trimming is
  plain numbers in `src/clip.rs`, tested on its own by Plenty Core's Check (`rustc --test`).

Apps use it through `[patch.crates-io]` (Plenty Core guide §6). Remove this folder once AccessKit releases the same
fixes.
