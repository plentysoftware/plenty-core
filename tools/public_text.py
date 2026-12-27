#!/usr/bin/env python3
"""The public-text check (Plenty Core 0.35.0; the outside review's WEATHE-02): nothing in the repo names a real place
that isn't a capital city. Public pictures and tests use a capital city (Canberra, Hobart, London); a real town people
live in is someone's home. Every file git tracks is read (pictures and other files that aren't text are passed), and
each line naming one of PLACES fails the check with its file and line.

Usage: public_text.py [folder]     (the repo's top by default)
"""
import os
import re
import subprocess
import sys

# real places named in Plenty's tests or pictures before (Weather's and Refuel's, Plenty Connect's), never to come back
PLACES = ("Townsville", "Werribee")
# this check and its test name them on purpose
OWN = ("tools/public_text.py", "tools/test_public_text.py")
FOUND = re.compile(r"\b(" + "|".join(PLACES) + r")\b", re.I)


def files(top):
    """The files git tracks under `top` (every file there when it isn't a git checkout)."""
    try:
        out = subprocess.run(["git", "-C", top, "ls-files", "-z"], capture_output=True, check=True).stdout
        return [p for p in out.decode().split("\0") if p]
    except (OSError, subprocess.CalledProcessError):
        found = []
        for root, dirs, names in os.walk(top):
            dirs[:] = [d for d in dirs if d not in (".git", "target", "build")]
            found += [os.path.relpath(os.path.join(root, n), top) for n in names]
        return found


def problems(top):
    """One line for each line of a tracked text file that names a real place."""
    out = []
    for rel in sorted(files(top)):
        if rel.replace(os.sep, "/") in OWN:
            continue
        try:
            with open(os.path.join(top, rel), "rb") as fh:
                data = fh.read()
        except OSError:
            continue
        if b"\0" in data[:8192]:
            continue
        for i, line in enumerate(data.decode("utf-8", "replace").splitlines(), 1):
            m = FOUND.search(line)
            if m:
                out.append(f"{rel}:{i}: names {m.group(1)}, a real place: use a capital city (WEATHE-02)")
    return out


def main():
    top = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    found = problems(top)
    for f in found:
        print(f"::error::{f}")
    if found:
        sys.exit(1)
    print(f"No real places named ({', '.join(PLACES)} looked for).")


if __name__ == "__main__":
    main()
