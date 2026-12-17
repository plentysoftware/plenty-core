# Plenty Core 0.31.1 (beta)

A fix for every app's forms: a text box now opens the keyboard only when it's tapped.

## What's fixed

- **Scrolling or dragging over a text box no longer brings up the keyboard.** On Android, a text box took the focus when the finger lifted, so a swipe that started on a box (or a drag on a page with nothing to scroll) opened the keyboard as if the box had been tapped. Back then only closed the keyboard, so it looked as if Back didn't work (found in Little Joey's Add a child). Now a finger that moves is only a drag: the box stays as it was, and the page scrolls when there's something to scroll. A tap still opens the box, with the cursor where the finger landed. Once a box is open, dragging inside it moves the cursor and selects words as before.
- **The same for every box in Plenty Core:** the form's text box (names, dates, numbers, notes, web addresses), the password boxes, the search bar, Write your own, Find in note and the note's text box.

## What each app changes

- **Nothing in its code.** Each app picks the fix up at its next Plenty Core update (the `plenty-core` submodule at `v0.31.1`).
- **Little Joey** can then drop its own workaround on Add a child's step 1 (the SwipeGestureHandler around that page's ScrollView, rust 6a3251c).

Everything in 0.31.0 still holds.
