#!/usr/bin/env python3
"""
The Plenty row icons: today's apps' own (plenty-apps commons res/drawable/plenty_ic_*.xml, Android vector drawables
drawn for Plenty), converted to SVG for plenty-ui (crates/plenty-ui/ui/icons/<name>.svg, the prefix dropped).
Never edited by hand: run this again when the Kotlin's change.

Usage: convert.py <plenty-apps folder> <plenty-ui icons folder> [--check]
--check: only says whether every SVG is still what the Kotlin's would give (a test runs this).
"""
import os
import sys
import xml.etree.ElementTree as ET

A = "{http://schemas.android.com/apk/res/android}"
src, out = sys.argv[1], sys.argv[2]
check = "--check" in sys.argv
drawables = os.path.join(src, "commons/src/main/res/drawable")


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


stale = []
for f in sorted(os.listdir(drawables)):
    if not (f.startswith("plenty_ic_") and f.endswith(".xml")):
        continue
    name = f[len("plenty_ic_"):-4] + ".svg"
    text = svg(os.path.join(drawables, f))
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
