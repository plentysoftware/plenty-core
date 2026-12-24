#!/usr/bin/env python3
"""
The screens check's self-test judge (PLENTY_SCREENS_SELFTEST=1; Plenty Core 0.34.5), shared by tools/screens.py (one
shard: it judges its own walk) and tools/screens-merge.py (several shards: each writes what it found to
<out>/selftest.json, and the join judges them all together, so the self-test can be split into shards with the same
coverage: every planted problem must still be found by one of them).

It passes only when, between them, the walks listed each planted problem as PROBLEM, were brought back at least
twice (each planted row that leaves the app), reached Recovery self-test's row after the planted one, saw the
read-only note's boxes as read only, walked every Cut-off rows self-test row, and found no other problem.
"""
import json
import os

# the sample's planted problems (samples/plenty-sample/src/settings.rs, the `selftest` feature)
PLANTED = ("Self-test: open Android's settings and stay away", "Self-test: stay away from this page too",
           "Recovery self-test: a button with no words",
           "Recovery self-test › Self-test: a row that drops out: seen, never walked",
           "Recovery self-test › Self-test: a button that does nothing: did nothing twice",
           "Recovery self-test › Self-test: a switch that won't switch: did nothing twice",
           "Recovery self-test › Self-test: a switch stuck on: did nothing twice")

# the sample's Cut-off rows self-test page: this many rows, longer than the screen, so one sits cut off at its bottom
CUT_OFF_ROWS = 16

# what each shard writes for the join
FILE = "selftest.json"


def unplanted(problems):
    """The problems that weren't planted."""
    return [x for x in problems if not any(p in x for p in PLANTED)]


def judge(problems, recovered, walked, read_only):
    """(passed, the lines to print) for what the walks found between them."""
    out, ok = [], True
    for p in PLANTED:
        if not any(p in x for x in problems):
            out.append(f"SELFTEST: the planted problem \"{p}\" wasn't listed")
            ok = False
    others = unplanted(problems)
    for x in others:
        out.append(f"SELFTEST: a problem that wasn't planted: {x}")
    if recovered < 2:
        out.append(f"SELFTEST: the walk was brought back {recovered} times, not 2")
        ok = False
    if not any(w.endswith("Recovery self-test › Self-test: the row after") for w in walked):
        out.append("SELFTEST: the walk never reached Recovery self-test's row after the planted one")
        ok = False
    # the shared note's boxes read only to Android (Notes pieces, Show formatted: Tent and Torch), so never tapped
    if not any(d.endswith(" › Tent (ticked)") for d in read_only) or not any(d.endswith(" › Torch") for d in read_only):
        out.append("SELFTEST: the read-only note's boxes (Tent, Torch) weren't seen as read only")
        ok = False
    # every row of the page longer than the screen walked, none by a tap below its list (plan 4.2's proof)
    cut = [f"Cut-off rows self-test › Cut-off row {i}" for i in range(1, CUT_OFF_ROWS + 1)]
    never = [c for c in cut if not any(w.endswith(c) for w in walked)]
    if never:
        out.append(f"SELFTEST: {len(never)} of the {CUT_OFF_ROWS} cut-off rows were never walked: "
                   f"{', '.join(never[:4])}")
        ok = False
    ok = ok and not others
    found = sum(1 for p in PLANTED if any(p in x for x in problems))
    out.append(f"SELFTEST: {'passed' if ok else 'FAILED'}: {len(problems)} problems listed ({found} of the "
               f"{len(PLANTED)} planted), brought back {recovered} times, {len(walked)} rows walked")
    return ok, out


def write(out_dir, problems, recovered, walked, read_only):
    """A shard's findings, for the join."""
    with open(os.path.join(out_dir, FILE), "w", encoding="utf-8") as fh:
        json.dump({"problems": list(problems), "recovered": recovered, "walked": list(walked),
                   "read_only": sorted(read_only)}, fh, ensure_ascii=False, indent=1)


def join(shard_dirs):
    """(passed, the lines to print) for every shard's selftest.json together; a shard without one fails it."""
    problems, recovered, walked, read_only, missing = [], 0, [], [], []
    for d in shard_dirs:
        try:
            with open(os.path.join(d, FILE), encoding="utf-8") as fh:
                got = json.load(fh)
        except (OSError, ValueError):
            missing.append(os.path.basename(d))
            continue
        problems += got.get("problems", [])
        recovered += int(got.get("recovered", 0))
        walked += got.get("walked", [])
        read_only += got.get("read_only", [])
    ok, out = judge(problems, recovered, walked, read_only)
    if missing:
        out.insert(0, f"SELFTEST: no {FILE} from {', '.join(missing)} (the shard didn't finish)")
        ok = False
        out[-1] = out[-1].replace("SELFTEST: passed", "SELFTEST: FAILED", 1)
    return ok, out
