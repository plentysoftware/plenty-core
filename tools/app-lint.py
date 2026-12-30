#!/usr/bin/env python3
"""
The app template's lint (Plenty Core 0.34.1): checks an app's repo for what the Standard says every app takes from
Plenty Core and never draws itself. Run from the app's Check, beside its own tests:

  python3 plenty-core/tools/app-lint.py .

It fails (exit 1, each finding a line) when:
- the app ships its own Settings icon (Standard §5.4, look-book answer 2: Core's gear.svg is the one Settings cog in
  every app, always last in the top bar; Camera's cam_settings.svg was the last of its own): a picture file whose name
  says settings, gear or cog, or a .slint file that loads one.
- `docs/STATUS.md` is over 40 lines (Plenty Core 0.35.2, outside review DOC-04): STATUS says where the app is now;
  its history goes in `docs/HISTORY.md`.

Plenty Core's own folder (the plenty-core submodule), build output and `docs` (screenshots) are never looked at.
"""
import os
import re
import sys

PICTURE = re.compile(r"\.(svg|png|webp|xml)$", re.I)
SETTINGS_ICON = re.compile(r"(^|[^a-z])(settings?|gear|cog)([^a-z]|$)", re.I)
LOADS = re.compile(r"@image-url\(\s*\"([^\"]+)\"\s*\)")
# `docs`: pictures of the app's own screens there (a Settings page's screenshot, "settings.png") aren't icons
SKIP_DIRS = {".git", "plenty-core", "target", "build", ".gradle", "node_modules", "jniLibs", "docs"}
# docs/STATUS.md's most lines (DOC-04)
STATUS_MOST = 40


def status_findings(top):
    path = os.path.join(top, "docs", "STATUS.md")
    try:
        with open(path, encoding="utf-8") as fh:
            lines = sum(1 for _ in fh)
    except OSError:
        return []
    if lines <= STATUS_MOST:
        return []
    return [f"docs/STATUS.md: {lines} lines, over {STATUS_MOST} (it says where the app is now; move its history "
            f"to docs/HISTORY.md)"]


def findings(top):
    out = []
    for here, dirs, files in os.walk(top):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for name in sorted(files):
            path = os.path.join(here, name)
            shown = os.path.relpath(path, top)
            if PICTURE.search(name) and SETTINGS_ICON.search(os.path.splitext(name)[0]):
                if name.endswith(".xml") and "drawable" not in here:
                    continue
                out.append(f"{shown}: the app's own Settings icon (Core's gear.svg is the one Settings cog, "
                           f"Standard §5.4)")
            elif name.endswith(".slint"):
                try:
                    with open(path, encoding="utf-8") as fh:
                        text = fh.read()
                except OSError:
                    continue
                for url in LOADS.findall(text):
                    stem = os.path.splitext(os.path.basename(url))[0]
                    if SETTINGS_ICON.search(stem) and "plenty-core" not in url:
                        out.append(f"{shown}: loads its own Settings icon {url} (TopBar's settings action draws "
                                   f"Core's gear, Standard §5.4)")
    return out + status_findings(top)


def main():
    if len(sys.argv) != 2 or not os.path.isdir(sys.argv[1]):
        print(__doc__.strip().splitlines()[3].strip())
        return 2
    found = findings(sys.argv[1])
    for f in found:
        print(f"app-lint: {f}")
    print(f"app-lint: {'FAILED' if found else 'passed'} ({len(found)} finding{'' if len(found) == 1 else 's'})")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
