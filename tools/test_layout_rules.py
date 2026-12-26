#!/usr/bin/env python3
"""tools/layout_rules.py on made-up looks at the screen (Plenty Core 0.34.7, plan D.8): a bar whose Select all fits,
one whose words were given 48 px and run over the next icon (Talk on the Pixel 3a), and pieces with no size given."""

import os
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import layout_rules  # noqa: E402  (beside this file, even under python3 -I)

PKG = "org.plentysoftware.sample"


def look(*nodes):
    inner = "".join(
        f'<node package="{PKG}" content-desc="{w}" bounds="{b}" resource-id="{r}" clickable="true"/>'
        for w, b, r in nodes)
    return ET.fromstring(f"<hierarchy><node package=\"{PKG}\" bounds=\"[0,0][1080,2400]\">{inner}</node></hierarchy>")


failed = []


def check(what, got, want):
    if got != want:
        failed.append(f"{what}: got {got!r}, wanted {want!r}")


# a bar that fits: Close, the count, Select all as wide as its words, Archive
fits = look(("Close", "[12,100][144,232]", ""),
            ("3 selected", "[156,100][560,232]", ""),
            ("Select all", "[572,100][860,232]", "plenty-text:228:228:c"),
            ("Archive", "[872,100][1004,232]", ""))
check("a bar that fits has no problems", layout_rules.problems(fits, PKG), [])
check("its drawn sizes", layout_rules.dump(fits, PKG), ["Select all: needs 228 px, given 228 px"])

# Select all given 48 dp (132 px at 2.75): its words, 228 px, centred, run over Archive and the count
spills = look(("Close", "[12,100][144,232]", ""),
              ("3 selected", "[156,100][560,232]", ""),
              ("Select all", "[740,100][872,232]", "plenty-text:228:77:c"),
              ("Archive", "[884,100][1016,232]", ""))
got = layout_rules.problems(spills, PKG)
check("the spill is two problems", len(got), 2)
check("cut short", got[0] if got else "",
      "Select all: its words need 228 px and are given 77 px, so they're cut short or run past the button")
check("running over", got[1] if len(got) > 1 else "", "Select all: its words run over 'Archive'")

# words a little wider than their box from rounding aren't a problem
check("rounding", layout_rules.problems(look(("OK", "[0,0][100,100]", "plenty-text:82:80:c")), PKG), [])

# left-aligned words run only to the right
check("left words", layout_rules.drawn((100, 0, 200, 50), 150, 100, "l"), (100, 250))
check("centred words", layout_rules.drawn((100, 0, 200, 50), 150, 100, "c"), (75, 225))
check("words that fit", layout_rules.drawn((100, 0, 220, 50), 80, 100, "c"), (110, 210))

# another app's pieces, and pieces with no size, are left alone
other = ET.fromstring('<hierarchy><node package="com.other" content-desc="Select all" bounds="[0,0][10,10]" '
                      'resource-id="plenty-text:900:10:c"/></hierarchy>')
check("another app", layout_rules.problems(other, PKG), [])
check("no size given", layout_rules.dump(look(("Row", "[0,0][10,10]", "android:id/title")), PKG), [])

# words at the screen's edge: Talk's call details' hint started at x 0 (Declan, 25 Dec 2026); a row that's clickable,
# and words inside the margins, are left alone
def page(*texts):
    inner = "".join(f'<node package="{PKG}" class="android.widget.TextView" text="{w}" bounds="{b}" '
                    f'clickable="{c}"/>' for w, b, c in texts)
    return ET.fromstring(f'<hierarchy><node package="{PKG}" bounds="[0,0][1080,2400]">{inner}</node></hierarchy>')


hint = page(("Tap a call to add or change its note", "[0,900][1080,960]", "false"),
            ("Calls", "[44,700][1036,760]", "false"),
            ("Ann, mobile", "[0,1000][1080,1150]", "true"))
got = layout_rules.problems(hint, PKG)
check("the hint at the edge is one problem", got,
      ["Tap a call to add or change its note: its words touch the screen's left and right edges (x 0 to 1080), "
       "outside the page's margins"])
check("one edge", layout_rules.problems(page(("Total", "[600,10][1080,60]", "false")), PKG),
      ["Total: its words touch the screen's right edge (x 600 to 1080), outside the page's margins"])
long = "A very long line of words that goes on and on past fifty letters"
check("long words are shortened", layout_rules.problems(page((long, "[0,10][500,60]", "false")), PKG)[0][:50],
      "A very long line of words that goes on and on pas…")

# a word alone on a line (Plenty Core 0.34.8; Declan's feedback 23): "Bring in from another app" given a little less
# than it needs on one line wraps as "Bring in from another / app"; kept together with a no-break space it's fine
def wraps(words, rid):
    return ET.fromstring(f'<hierarchy><node package="{PKG}" bounds="[0,0][1080,2400]"><node package="{PKG}" '
                         f'class="android.widget.TextView" text="{words}" bounds="[100,100][700,200]" '
                         f'resource-id="{rid}" clickable="false"/></node></hierarchy>')


lone = layout_rules.problems(wraps("Bring in from another app", "plenty-wrap:625:580"), PKG)
check("a lone word is one problem", len(lone), 1)
check("its words", lone[0][:60] if lone else "", "Bring in from another app: its last line is one word alone (")
check("kept together", layout_rules.problems(wraps("Bring in from another\u00a0app", "plenty-wrap:625:580"), PKG),
      [])
check("one line", layout_rules.problems(wraps("Bring in from another app", "plenty-wrap:625:640"), PKG), [])
check("two words may wrap", layout_rules.problems(wraps("Keep blocked", "plenty-wrap:300:200"), PKG), [])
check("an even wrap", layout_rules.problems(wraps("Turn screenshots on for this app", "plenty-wrap:800:500"), PKG), [])
check("the lines", layout_rules.lines("aa bb cc", 80, 50), [["aa", "bb"], ["cc"]])
check("the label reads a no-break space as a space",
      layout_rules.label(ET.fromstring('<node text="Allow screenshot\u00a0once"/>')), "Allow screenshot once")

if failed:
    print("\n".join(failed))
    sys.exit(1)
print("layout rules: all good")
