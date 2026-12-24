#!/usr/bin/env python3
"""
Joins the shards of one screens walk (tools/screens.py with PLENTY_SCREENS_SHARD=k/n) into one report, and checks
that between them they walked all of Settings.

Usage: screens-merge.py <shards dir> <n> <report.md out> [--selftest]

<shards dir> holds shard-1 … shard-n, each a shard's out folder: report.md, rows.txt and top-walked-rows.txt (Settings'
top-level rows it saw and walked), seen-rows.txt and walked-rows.txt (every row it saw on each page it walked, and
every row it walked: "<screen>: Settings › … › row", a row left on purpose ending "(left: why)"), and exit.txt
(screens.py's exit code). The joined report has every shard's problems (each marked with its shard) and every
shard's walk, then a Coverage section: each top-level Settings row any shard saw, and the shard that walked it, and
how many rows were seen and walked on every page.

It fails (exit 1) when:
- a shard is missing or didn't finish (no exit.txt: its job was stopped, or the emulator never started);
- a shard's walk found a problem (its exit code wasn't 0);
- a row some shard saw on Settings was walked by no shard (the shards didn't agree on Settings' rows), so nothing
  can drop out of the check unseen;
- a row seen on any page was neither walked by a shard nor left for a stated reason ("seen, never walked"; since
  Plenty Core 0.34.1, faster checks 6.6: a row two levels deep dropped out with nothing said);
- with --selftest (the screens check's self-test in shards, Plenty Core 0.34.5): the shards' selftest.json files,
  judged together (tools/screens_selftest.py), don't list every planted problem, or list one that wasn't planted.
"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import screens_selftest  # noqa: E402  (tools/screens_selftest.py, beside this file, even under python3 -I)


def read(path):
    try:
        with open(path, encoding="utf-8") as fh:
            return fh.read()
    except OSError:
        return None


def lines(path):
    text = read(path)
    return [] if text is None else [line for line in text.splitlines() if line.strip()]


def split_report(text):
    """(package, problem lines, the walk) from a screens.py report.md."""
    pkg = ""
    m = re.match(r"# Screens check: (.*)\n", text)
    if m:
        pkg = m.group(1).strip()
    problems, body = [], ""
    m = re.search(r"^## Problems\n\n(.*?)(?=^## |\Z)", text, re.S | re.M)
    if m:
        problems = [p[2:] for p in m.group(1).splitlines() if p.startswith("- ")]
        body = text[m.end():]
    return pkg, problems, body


LEFT = re.compile(r" \(left: [^)]*\)$")


def merge(shards_dir, n, selftest=False):
    """(report text, failed); with `selftest`, the self-test's shards judged together too."""
    pkg, problems, bodies, failed = "", [], [], False
    seen, walked_by = [], {}
    deep_seen, deep_walked = [], set()
    for k in range(1, n + 1):
        d = os.path.join(shards_dir, f"shard-{k}")
        code = read(os.path.join(d, "exit.txt"))
        text = read(os.path.join(d, "report.md"))
        if code is None or text is None:
            problems.append(f"shard {k} of {n} didn't finish (no {'exit.txt' if code is None else 'report.md'}: "
                            f"its job was stopped or its emulator never started)")
            failed = True
            if text is None:
                continue
        elif code.strip() != "0":
            failed = True
        p, probs, body = split_report(text)
        pkg = pkg or p
        problems += [f"{x} (shard {k})" for x in probs]
        bodies.append(f"\n# Shard {k} of {n}\n{body}")
        for row in lines(os.path.join(d, "rows.txt")):
            if row not in seen:
                seen.append(row)
        for row in lines(os.path.join(d, "top-walked-rows.txt")):
            walked_by.setdefault(row, []).append(k)
            if row not in seen:
                seen.append(row)
        for row in lines(os.path.join(d, "seen-rows.txt")):
            if row not in deep_seen:
                deep_seen.append(row)
        deep_walked.update(lines(os.path.join(d, "walked-rows.txt")))
    missing = [row for row in seen if row not in walked_by]
    for row in missing:
        problems.append(f"Settings › {row}: walked by no shard (the shards saw different Settings rows)")
        failed = True
    for row in deep_seen:
        if LEFT.search(row) or row in deep_walked:
            continue
        line = f"{row}: seen, never walked"
        # a shard that already said so has judged it (its exit fails the check unless the self-test planted it:
        # the self-test's "a row that drops out" failed the join though its walk passed, self-test 50995224286)
        if not any(p.startswith(line) for p in problems):
            problems.append(line)
            failed = True
    coverage = ["\n# Coverage\n", f"{len(seen)} top-level Settings rows, walked by {n} shard{'s' if n > 1 else ''}:\n"]
    coverage += [f"- {row}: shard {', '.join(map(str, walked_by.get(row, []))) or 'none'}" for row in seen]
    pages = {}
    for row in deep_seen:
        page = LEFT.sub("", row).rsplit(" › ", 1)[0]
        count = pages.setdefault(page, [0, 0, 0])
        count[0] += 1
        count[1] += 1 if LEFT.sub("", row) in deep_walked else 0
        count[2] += 1 if LEFT.search(row) else 0
    coverage += ["", f"Every page walked ({len(pages)}): rows seen, walked, left on purpose:", ""]
    coverage += [f"- {page}: {c[0]} seen, {c[1]} walked, {c[2]} left" for page, c in pages.items()]
    out = [f"# Screens check: {pkg}\n", "## Problems\n", "\n".join(f"- {p}" for p in problems) or "None.", ""]
    if selftest:
        passed, said = screens_selftest.join([os.path.join(shards_dir, f"shard-{k}") for k in range(1, n + 1)])
        failed = failed or not passed
        out += ["## Self-test\n", "\n".join(f"- {line}" for line in said), ""]
    return "\n".join(out) + "".join(bodies) + "\n".join(coverage) + "\n", failed


def main():
    args = [a for a in sys.argv[1:] if a != "--selftest"]
    if len(args) != 3 or not args[1].isdigit() or int(args[1]) < 1:
        print(__doc__.strip().splitlines()[3])
        return 2
    text, failed = merge(args[0], int(args[1]), "--selftest" in sys.argv[1:])
    with open(args[2], "w", encoding="utf-8") as fh:
        fh.write(text)
    head = text.split("\n#", 3)
    print(head[0] + ("\n#" + head[1] if len(head) > 1 else ""))
    for line in text.splitlines():
        if line.startswith("- SELFTEST:"):
            print(line[2:])
    print(f"screens-merge: {'FAILED' if failed else 'passed'}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
