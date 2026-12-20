#!/usr/bin/env python3
"""
The Plenty row icons: the Kotlin apps' own (plenty-apps commons res/drawable/plenty_ic_*.xml, Android vector drawables
drawn for Plenty), converted to SVG for plenty-ui (crates/plenty-ui/ui/icons/<name>.svg, the prefix dropped).
Never edited by hand: run this again when the Kotlin's change.

Usage: convert.py <plenty-apps folder> <plenty-ui icons folder> [--check]
       convert.py --from <an app's res/drawable folder> <prefix> <the app's icons folder> [--check]
--check: only says whether every SVG is still what the Kotlin's would give (a test runs this).
--from: an app's own icons (a rewrite's: "calc_ic_" from plenty-calculator), the prefix dropped from each name.
"""
import os
import sys
import xml.etree.ElementTree as ET

A = "{http://schemas.android.com/apk/res/android}"
check = "--check" in sys.argv
if sys.argv[1] == "--from":
    drawables, prefix, out = sys.argv[2], sys.argv[3], sys.argv[4]
    shared = False
else:
    src, out = sys.argv[1], sys.argv[2]
    drawables = os.path.join(src, "commons/src/main/res/drawable")
    prefix, shared = "plenty_ic_", True


def colour(v):
    # #AARRGGBB or #RRGGBB; fully see-through is none; any other colour is white (plenty-ui colours them in)
    if not v:
        return "none"
    v = v.lstrip("#")
    if len(v) == 8 and v[:2] == "00":
        return "none"
    return "#FFFFFF"


def svg(path):
    root = ET.parse(path).getroot()
    w, h = root.get(A + "viewportWidth", "24"), root.get(A + "viewportHeight", "24")
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 {w} {h}">']
    for p in root.iter("path"):
        attrs = [f'd="{p.get(A + "pathData", "")}"', f'fill="{colour(p.get(A + "fillColor"))}"']
        stroke = colour(p.get(A + "strokeColor"))
        if stroke != "none":
            attrs.append(f'stroke="{stroke}"')
            attrs.append(f'stroke-width="{p.get(A + "strokeWidth", "1")}"')
            for k, s in (("strokeLineCap", "stroke-linecap"), ("strokeLineJoin", "stroke-linejoin")):
                if p.get(A + k):
                    attrs.append(f'{s}="{p.get(A + k)}"')
        parts.append("  <path " + " ".join(attrs) + "/>")
    parts.append("</svg>")
    return "\n".join(parts) + "\n"


# Plenty Core's own versions, kept (Declan, 14 December 2026): the Kotlin's Send feedback icon is the one filled icon
# among outlines, so plenty-ui draws it as an outline like the rest. (plenty-connect.svg is Core's own too, a one-colour
# Plenty Connect logo; it has no Kotlin twin, so the converter never touches it.)
# Also (Declan, 14 December 2026): Make it yours's palette read as a face at this size, so it's a paintbrush; and Format
# had the same globe as Language and region, so Format has a ruler (format.svg, no Kotlin twin) and Language keeps the
# Kotlin's globe.
OWN = {"feedback.svg", "palette.svg"} if shared else set()

stale = []
for f in sorted(os.listdir(drawables)):
    if not (f.startswith(prefix) and f.endswith(".xml")):
        continue
    name = f[len(prefix):-4] + ".svg"
    text = svg(os.path.join(drawables, f))
    if name in OWN:
        continue
    target = os.path.join(out, name)
    if check:
        if not os.path.exists(target) or open(target).read() != text:
            stale.append(name)
    else:
        open(target, "w").write(text)
if check:
    print("stale: " + ", ".join(stale) if stale else "every icon is the Kotlin's")
    sys.exit(1 if stale else 0)
print("written")
