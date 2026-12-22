# accesskit_android 0.9.1, with two changes by Plenty Software

AccessKit's Android adapter (MIT or Apache-2.0, https://github.com/AccessKit/accesskit), exactly as published on
crates.io at 0.9.1 (the version Slint's screen-reader branch uses), with two changes in `src/node.rs`:

- a node that can be clicked also calls `AccessibilityNodeInfo.setClickable(true)`, so Voice Access and Switch Access
  offer Plenty apps' buttons (they read `isClickable`; AccessKit only added the click action);
- a switch (`Role::Switch`) is given Android's class `android.widget.Switch`, as Android's own switches are, rather
  than `android.widget.ToggleButton`, the class of a checkable button (Plenty Core 0.34.1: TalkBack says "switch", and
  the screens check tells an on/off switch, which must change when tapped, from a chosen choice tapped again).

Apps use it through `[patch.crates-io]` (Plenty Core guide §6). Remove this folder once AccessKit releases the same
fixes.
