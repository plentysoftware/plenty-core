#!/usr/bin/env python3
"""The layout dump's rules (Plenty Core 0.34.7, plan D.8), read from Android's look at the screen.

Android's bounds are a piece's box, not what's drawn: Talk's Select all was given 48 px, its words ran over the next
icon, and the box said nothing was wrong (Pixel 3a, 25 Dec 2026). So each Plenty Core piece whose words can be cut
or run over (a bar's button with words, `BarAction`) gives its drawn size as its view id (Android's `resource-id`):
"plenty-text:<needed>:<given>:<align>", in the screen's pixels, the width its words need on one line and the width
they're given, and how they sit (l, c or r). Plenty Core's AccessKit for Android passes it on
(vendor/accesskit_android-0.9.1).

The rules, for every look the screens walk pictures (tools/screens.py):
- **Cut short:** words that need more than they're given (by more than 2 px) are cut to "…" or run past their box.
- **Running over:** words drawn past their own box onto another piece with words (the next icon, the count).
- **At the screen's edge:** words (Android's TextView, a Slint Text) whose box touches the screen's left or right edge,
  outside the page's margins (Talk's call details: "Tap a call to add or change its note" started at x 0; Declan,
  25 Dec 2026). A button's or a row's words are inside their own padding, so only plain words are read.

`dump(root, pkg)` gives each sized piece's line for the run's layout.txt (the drawn sizes); `problems(root, pkg)`
gives each rule broken, in words. Unit tests: tools/test_layout_rules.py (run by Check), on made-up looks.
"""

import re

SIZED = re.compile(r"^plenty-text:(\d+):(\d+):([lcr])$")
# rounding: Slint's words and boxes are rounded to whole pixels each
SLACK = 2
# words this close to the screen's edge touch it (px)
EDGE = 2


def bounds(n):
    m = re.findall(r"-?\d+", n.get("bounds") or "")
    return tuple(int(v) for v in m) if len(m) == 4 else None


def label(n):
    return (n.get("text") or n.get("content-desc") or "").strip()


def sized(root, pkg):
    """Every piece that gives its drawn size: (words, node, box, needed, given, align)."""
    out = []
    for n in root.iter("node"):
        if pkg and n.get("package") != pkg:
            continue
        m = SIZED.match(n.get("resource-id") or "")
        b = bounds(n)
        if m and b:
            out.append((label(n), n, b, int(m.group(1)), int(m.group(2)), m.group(3)))
    return out


def drawn(box, needed, given, align):
    """Where the words are drawn, left to right: the words' own box is the piece's, less the same on each side (a
    BarAction's 10 px), and words wider than it grow from where they sit (from the middle when centred)."""
    x0, _, x1, _ = box
    inset = max(0, ((x1 - x0) - given) // 2)
    left, right = x0 + inset, x1 - inset
    if needed <= right - left:
        return left, right
    if align == "l":
        return left, left + needed
    if align == "r":
        return right - needed, right
    middle = (left + right) // 2
    return middle - needed // 2, middle - needed // 2 + needed


def inside(a, b):
    """Whether box a is inside box b (or the same)."""
    return b[0] <= a[0] and b[1] <= a[1] and a[2] <= b[2] and a[3] <= b[3]


def problems(root, pkg):
    """Each layout rule broken on this look, in words."""
    out = []
    pieces = [(label(n), bounds(n)) for n in root.iter("node")
              if (not pkg or n.get("package") == pkg) and label(n) and bounds(n)]
    for words, _, box, needed, given, align in sized(root, pkg):
        name = words or "a button"
        if needed > given + SLACK:
            out.append(f"{name}: its words need {needed} px and are given {given} px, so they're cut short or run "
                       f"past the button")
        left, right = drawn(box, needed, given, align)
        if left >= box[0] - SLACK and right <= box[2] + SLACK:
            continue
        over = sorted({other for other, b in pieces
                       if b != box and not inside(b, box) and not inside(box, b)
                       and b[1] < box[3] and box[1] < b[3]
                       and ((left < box[0] and left < b[2] and b[0] < box[0])
                            or (right > box[2] and b[0] < right and box[2] < b[2]))})
        if over:
            out.append(f"{name}: its words run over {', '.join(repr(o) for o in over)}")
    for words, b, sides in at_edge(root, pkg):
        out.append(f"{short(words)}: its words touch the screen's {sides} (x {b[0]} to {b[2]}), outside the "
                   f"page's margins")
    return out


def screen_width(root):
    """The screen's width: the widest box on the look."""
    return max((b[2] for b in (bounds(n) for n in root.iter("node")) if b), default=0)


def at_edge(root, pkg):
    """Plain words touching the screen's left or right edge: (words, box, which edge)."""
    width = screen_width(root)
    out = []
    for n in root.iter("node"):
        if pkg and n.get("package") != pkg:
            continue
        if n.get("class") != "android.widget.TextView" or n.get("clickable") == "true":
            continue
        b, words = bounds(n), label(n)
        if not words or not b or b[2] <= b[0] or b[3] <= b[1]:
            continue
        sides = [side for side, near in (("left", b[0] <= EDGE), ("right", b[2] >= width - EDGE)) if near]
        if sides and width:
            out.append((words, b, "left and right edges" if len(sides) == 2 else f"{sides[0]} edge"))
    return out


def short(words, most=50):
    return words if len(words) <= most else words[:most - 1].rstrip() + "…"


def dump(root, pkg):
    """The drawn sizes on this look, one line each: "Select all: needs 96 px, given 96 px"."""
    return [f"{words or 'a button'}: needs {needed} px, given {given} px"
            for words, _, _, needed, given, _ in sized(root, pkg)]
