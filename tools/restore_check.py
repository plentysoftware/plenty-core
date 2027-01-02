#!/usr/bin/env python3
"""The fresh-install restore check, shared by every synced app (Plenty Core 0.34.7, from Talk 0.24.6's; the Carry to
every app list, rows 27 and 30). Run by .github/workflows/app-restore.yml on an emulator with the app just installed:

1. the app joins a test household with its join link (the app's seed script put another phone's records there, and
   wrote what it sent to sent.json), holding none of the spec's roles and permissions;
2. the waiting words show on the joined screen (with Got it) and on Settings › Plenty Connect, and nothing is in the
   stores the spec marks `empty_before` (Standard §6.7b point 5);
3. the roles are given (cmd role add-role-holder) and the permissions granted;
4. within one round every sent record is in its store, each once, and each flag (a pin, a star) kept;
5. after another round (the app stopped and opened again), still each once;
6. the app didn't crash;
7. with `first_open` in the spec: first open again (data cleared, the roles back with the old apps), its start button,
   then its default-app step asks Android for each role in turn, and every role is held once each question is
   answered yes (Talk 0.24.6 asked only the first).

Usage: restore_check.py <package> <join link> <sent.json> <out folder> <spec.json>
Screenshots and report.md go to the folder. Exits 1 with every problem listed.

The spec (the app's tools/restore.json; Talk's is templates/app/tools/restore.json):

  roles          Android roles to give after the waiting words ("android.app.role.SMS"), [] for none
  permissions    plain permission names granted with them (READ_CONTACTS)
  waiting        the words the waiting line holds, all of them (["from Plenty Connect", "waiting"]), and `counts`, a
                 word for each kind it must count (["call", "text"]); null when nothing waits (no role or permission
                 is needed to write), which leaves out steps 2's words
  activity       the activity to open (default the shell's PlentyActivity)
  round_seconds  how long one round may take to bring everything in (default 180)
  stores         one a kind: `name`; `sent`, the list in sent.json; `uri` and `projection` for `content query`;
                 `match`, how a sent record is found in a row: each {"column", "field", "how"} with how one of
                 "equal" (the same words), "number" (the row's number ends with the sent number's last 9 digits) or
                 "time" (within 1000 ms); `flags`, each {"column", "field", "on", "off"} (default "1" and "0"):
                 every row matched must carry the sent flag; `empty_before`: nothing of this kind may be written
                 before the roles are given
                 A store the app keeps to itself, sealed on the phone (Plenty Core 0.35.5: `content query` can't read
                 it), is `"kind": "log"` instead, with `name`, `sent`, and `line`: a pattern for the line the app
                 writes to the phone's log once it has brought them in ("restore: contacts (?P<n>\\d+) in Talk,
                 (?P<pinned>\\d+) pinned"), whose group `n` counts every record; `counts` names a sent field for
                 each other group ({"pinned": "pinned"}: the records sent with it set). The last such line counts:
                 short, or no line at all, is a problem; more than were sent is twice
  first_open     null, or {"start": "Start fresh", "step": "Make it my", "ask": "set as default"}: step 7

A field is a dotted path into the record's data ("name.display").
"""

import json
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

# --- the pure parts (tools/test_restore_check.py) ---


def parse_rows(text):
    """`content query` output as a list of dicts (column: words); every "Row: n a=b, c=d" line."""
    out = []
    for line in text.splitlines():
        if not line.startswith("Row:"):
            continue
        parts = line.split(" ", 2)
        if len(parts) < 3:
            continue
        row = {}
        for part in re.split(r", (?=\w+=)", parts[2]):
            k, _, v = part.partition("=")
            row[k] = v
        out.append(row)
    return out


def field(data, path):
    """A dotted path into a record's data; None if it isn't there."""
    for key in path.split("."):
        if not isinstance(data, dict) or key not in data:
            return None
        data = data[key]
    return data


def as_words(value):
    if isinstance(value, bool):
        return "1" if value else "0"
    return "" if value is None else str(value)


def same(how, row_value, sent_value):
    """Whether a row's column matches a sent field, `how` as the spec says."""
    row_value = row_value or ""
    if how == "equal":
        return row_value == as_words(sent_value)
    if how == "number":
        digits = re.sub(r"\D", "", as_words(sent_value))
        have = re.sub(r"\D", "", row_value)
        return bool(digits) and have.endswith(digits[-9:])
    if how == "time":
        try:
            return abs(int(row_value) - int(sent_value)) < 1000
        except (TypeError, ValueError):
            return False
    raise ValueError(f"unknown match {how!r} (equal, number or time)")


def matches(store, record, row):
    """Whether a store's row is this sent record (every `match` holds)."""
    data = record.get("data", {})
    return all(same(m.get("how", "equal"), row.get(m["column"]), field(data, m["field"])) for m in store["match"])


def label(store, record):
    """A sent record's name in the report: its match fields joined."""
    data = record.get("data", {})
    return "@".join(as_words(field(data, m["field"])) for m in store["match"])


def count(store, sent, rows):
    """For each sent record of the store's kind: (its label, how many rows are it, the flags that are wrong)."""
    out = []
    for record in sent.get(store["sent"], []):
        hits = [r for r in rows if matches(store, record, r)]
        wrong = []
        for f in store.get("flags", []):
            want = f.get("on", "1") if field(record.get("data", {}), f["field"]) else f.get("off", "0")
            got = [r.get(f["column"]) for r in hits]
            if any(g != want for g in got):
                wrong.append(f"{f['column']} {got}, sent {want}")
        out.append((label(store, record), len(hits), wrong))
    return out


def log_count(store, sent, text):
    """A "log" store's one entry, from the phone's log `text` (the last line that matches its `line`): (its label,
    1 when every count is what was sent, 0 when one is short or there's no such line, 2 when there are more), and
    the counts that are wrong (as count gives its wrong flags)."""
    records = sent.get(store["sent"], [])
    want = {"n": len(records)}
    for group, name in (store.get("counts") or {}).items():
        want[group] = sum(1 for r in records if field(r.get("data", {}), name))
    lab = f"{store['name']} ({len(records)} sent)"
    if not records:
        return []
    found = [m for m in (re.search(store["line"], line) for line in text.splitlines()) if m]
    if not found:
        return [(lab, 0, [f"no line in the phone's log like {store['line']!r}"])]
    m = found[-1]
    got = {g: int(m.group(g)) for g in want}
    short = [f"{g} {got[g]}, sent {want[g]}" for g in want if got[g] < want[g]]
    more = [f"{g} {got[g]}, sent {want[g]}" for g in want if got[g] > want[g]]
    if short:
        return [(lab, 0, short)]
    if more:
        return [(lab, 2, more)]
    return [(lab, 1, [])]


def check_log_store(s):
    """A "log" store's mistakes, as lines."""
    wrong = []
    name = s.get("name", "?")
    for k in ("name", "sent", "line"):
        if k not in s:
            wrong.append(f"spec: store {name} has no {k}")
    try:
        groups = re.compile(s.get("line", "")).groupindex
    except re.error as e:
        return wrong + [f"spec: store {name}: its line isn't a pattern ({e})"]
    for g in ["n"] + list((s.get("counts") or {}).keys()):
        if g not in groups:
            wrong.append(f"spec: store {name}: its line has no (?P<{g}>...) group")
    return wrong


def check_spec(spec):
    """The spec's mistakes, as lines (an empty list when it's right)."""
    wrong = []
    for k in ("roles", "permissions", "stores"):
        if not isinstance(spec.get(k), list):
            wrong.append(f"spec: {k} must be a list")
    for s in spec.get("stores") or []:
        if s.get("kind") == "log":
            wrong += check_log_store(s)
            continue
        if s.get("kind", "content") != "content":
            wrong.append(f"spec: store {s.get('name', '?')}: kind {s.get('kind')!r} isn't content or log")
            continue
        for k in ("name", "sent", "uri", "projection", "match"):
            if k not in s:
                wrong.append(f"spec: store {s.get('name', '?')} has no {k}")
        for m in s.get("match") or []:
            if m.get("how", "equal") not in ("equal", "number", "time"):
                wrong.append(f"spec: store {s.get('name', '?')}: match {m.get('how')!r} isn't equal, number or time")
            if m.get("column") not in s.get("projection", "").split(":"):
                wrong.append(f"spec: store {s.get('name', '?')}: {m.get('column')} isn't in its projection")
        for f in s.get("flags") or []:
            if f.get("column") not in s.get("projection", "").split(":"):
                wrong.append(f"spec: store {s.get('name', '?')}: flag {f.get('column')} isn't in its projection")
    if not spec.get("stores"):
        wrong.append("spec: no stores to look in")
    fo = spec.get("first_open")
    if fo is not None and not (isinstance(fo, dict) and fo.get("start") and fo.get("step")):
        wrong.append("spec: first_open needs start and step (or null)")
    if fo is not None and not spec.get("roles"):
        wrong.append("spec: first_open asks for roles, but roles is empty")
    w = spec.get("waiting")
    if w is not None and not (isinstance(w, dict) and w.get("words")):
        wrong.append("spec: waiting needs words (or null)")
    return wrong


# --- on the emulator ---


def main(argv):
    pkg, join, sent_path, out, spec_path = argv[1:6]
    spec = json.load(open(spec_path, encoding="utf-8"))
    bad_spec = check_spec(spec)
    if bad_spec:
        print("\n".join(bad_spec))
        return 1
    activity = spec.get("activity") or f"{pkg}/org.plentysoftware.shell.PlentyActivity"
    round_seconds = int(spec.get("round_seconds", 180))
    shots_dir = os.path.join(out, "shots")
    os.makedirs(shots_dir, exist_ok=True)
    problems, notes, shots = [], [], [0]
    sent = json.load(open(sent_path, encoding="utf-8"))
    stores = spec["stores"]
    roles = spec["roles"]
    waiting_spec = spec.get("waiting")

    def adb(*args):
        return subprocess.run(["adb", *args], capture_output=True, text=True).stdout

    def shell(cmd):
        return adb("shell", cmd)

    def note(line):
        print(line, flush=True)
        notes.append(line)

    def problem(line):
        print(f"PROBLEM: {line}", flush=True)
        problems.append(line)

    def shot(name):
        shots[0] += 1
        slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
        with open(os.path.join(shots_dir, f"{shots[0]:02d}-{slug}.png"), "wb") as f:
            f.write(subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True).stdout)

    def dump():
        for _ in range(5):
            shell("uiautomator dump /sdcard/restore.xml >/dev/null 2>&1")
            try:
                return ET.fromstring(shell("cat /sdcard/restore.xml"))
            except ET.ParseError:
                time.sleep(1)
        return ET.fromstring("<hierarchy/>")

    def named(root):
        return [((n.get("content-desc") or "") or (n.get("text") or ""), n) for n in root.iter("node")
                if (n.get("content-desc") or n.get("text"))]

    def tap(n):
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", n.get("bounds")))
        shell(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")

    def find(root, test):
        return next((n for words, n in named(root) if test(words)), None)

    def wait_for(test, seconds):
        end = time.time() + seconds
        while time.time() < end:
            root = dump()
            if test(root):
                return root
            time.sleep(2)
        return None

    def read(store):
        text = shell(f"content query --uri {store['uri']} --projection {store['projection']}")
        if "Permission Denial" in text or "Error" in text[:200]:
            problem(f"can't read {store['uri']}: {text.strip()[:200]}")
            return []
        return parse_rows(text)

    def counts():
        """{store: [(label, n, wrong flags)]}; the phone's log read once for the "log" stores"""
        logged = adb("logcat", "-d") if any(s.get("kind") == "log" for s in stores) else ""
        return {s["name"]: log_count(s, sent, logged) if s.get("kind") == "log" else count(s, sent, read(s))
                for s in stores}

    def show(c):
        return "; ".join(f"{k} " + ", ".join(f"{lab}×{n}" for lab, n, _ in v) for k, v in c.items())

    def all_once(c):
        return all(n == 1 for v in c.values() for _, n, _ in v)

    def any_twice(c):
        return any(n > 1 for v in c.values() for _, n, _ in v)

    def waiting_in(root):
        if not waiting_spec:
            return None
        return next((w for w, _ in named(root) if all(word in w for word in waiting_spec["words"])), None)

    def holders(role):
        return shell(f"cmd role get-role-holders {role}")

    # 0. root for reading the stores; no role held
    adb("root")
    time.sleep(3)
    adb("wait-for-device")
    old = {}
    for role in roles:
        if pkg in holders(role):
            problem(f"{role} is held before the check starts")
        old[role] = holders(role).strip()
    note(f"roles before: {old}")
    total = sum(len(sent.get(s["sent"], [])) for s in stores)
    note(f"sent: {total} records in {', '.join(s['name'] for s in stores)}")

    # 1. join with the link
    shell(f"am start -a android.intent.action.VIEW -d '{join}' {pkg} >/dev/null 2>&1")
    joined = False
    root = wait_for(lambda r: find(r, lambda w: w == "Join") is not None, 60)
    if root is None:
        problem("the join link didn't show a Join button")
    else:
        shot("joining")
        tap(find(root, lambda w: w == "Join"))
        note("tapped Join")
        joined = True

    # 2. the joined screen says what's waiting, with Got it; then Settings › Plenty Connect says it too
    if joined:
        if waiting_spec:
            root = wait_for(lambda r: find(r, lambda w: w == "Got it") is not None and waiting_in(r) is not None, 180)
            if root is None:
                shot("joined screen without the waiting words")
                problem("the joined screen didn't say what's waiting within 3 minutes of the join")
                root = dump()
            else:
                words = waiting_in(root)
                shot("joined, with the waiting words")
                note(f"joined screen: {words!r}")
                for word in waiting_spec.get("counts", []):
                    if word not in words:
                        problem(f"the joined screen's waiting words don't count the {word}s: {words!r}")
        else:
            root = wait_for(lambda r: find(r, lambda w: w == "Got it") is not None, 180)
            if root is None:
                shot("no Got it after the join")
                problem("the joined screen didn't come within 3 minutes of the join")
                root = dump()
        got = find(root, lambda w: w == "Got it")
        if got is not None:
            tap(got)
            note("tapped Got it")
            time.sleep(3)
    if joined and waiting_spec:
        r = wait_for(lambda r: find(r, lambda w: w in ("Not now", "Settings")) is not None, 30)
        if r is not None and find(r, lambda w: w == "Not now") is not None:
            shot("the roles step after the join")
            tap(find(r, lambda w: w == "Not now"))
            note("tapped Not now on the roles step")
            time.sleep(2)
        r = wait_for(lambda r: find(r, lambda w: w == "Settings") is not None, 20)
        page = None
        if r is not None:
            tap(find(r, lambda w: w == "Settings"))
            r2 = wait_for(lambda r: find(r, lambda w: w.startswith("Plenty Connect")) is not None, 10)
            if r2 is not None:
                tap(find(r2, lambda w: w.startswith("Plenty Connect")))
                page = wait_for(lambda r: waiting_in(r) is not None, 10)
                for _ in range(4):
                    if page is not None:
                        break
                    size = re.findall(r"\d+", shell("wm size"))
                    w_, h_ = (int(size[-2]), int(size[-1])) if len(size) >= 2 else (320, 640)
                    shell(f"input swipe {w_ // 2} {h_ * 3 // 4} {w_ // 2} {h_ // 4} 300")
                    page = wait_for(lambda r: waiting_in(r) is not None, 4)
        if page is None:
            shot("Plenty Connect without the waiting words")
            problem("Settings › Plenty Connect didn't say what's waiting after Got it")
        else:
            shot("Plenty Connect, with the waiting words")
            note(f"Settings › Plenty Connect: {waiting_in(page)!r}")

    c = counts()
    note(f"before the roles: {show(c)}")
    for s in stores:
        if s.get("empty_before") and any(n for _, n, _ in c[s["name"]]):
            problem(f"{s['name']} were written before the roles and permissions were given")

    # 3. the roles and permissions
    for role in roles:
        out_ = shell(f"cmd role add-role-holder --user 0 {role} {pkg}")
        if pkg not in holders(role):
            out_ += shell(f"cmd role add-role-holder {role} {pkg} 0")
        if pkg not in holders(role):
            problem(f"couldn't give {role}: {out_.strip()}")
    for p in spec["permissions"]:
        shell(f"pm grant {pkg} android.permission.{p} 2>/dev/null")
    note(f"gave {len(roles)} roles and {len(spec['permissions'])} permissions")
    shell(f"am start -n {activity} >/dev/null 2>&1")

    # 4. within one round: everything, once, flags kept
    start = time.time()
    while time.time() - start < round_seconds:
        c = counts()
        if all_once(c) or any_twice(c):
            break
        time.sleep(5)
    took = time.time() - start
    shot("after the roles")
    note(f"after the roles ({took:.0f} s): {show(c)}")
    if not all_once(c):
        problem(f"not everything came in once within {round_seconds} s: {show(c)}")
    for name, v in c.items():
        for lab, _, wrong in v:
            for w in wrong:
                problem(f"{name} {lab}: {w}")

    # 5. another round: still once
    shell(f"am force-stop {pkg}")
    shell(f"am start -n {activity} >/dev/null 2>&1")
    time.sleep(45)
    c = counts()
    note(f"after another round: {show(c)}")
    if not all_once(c):
        problem(f"after another round, not each once: {show(c)}")
    for name, v in c.items():
        for lab, _, wrong in v:
            for w in wrong:
                problem(f"{name} {lab}, after another round: {w}")
    shot("after another round")

    # 6. no crash
    crash = adb("logcat", "-d", "-b", "crash")
    if pkg in crash:
        problem("the app crashed:\n" + crash[-3000:])

    # 7. first open: each role asked in turn (Android shows one role's question at a time)
    fo = spec.get("first_open")
    if fo:
        shell(f"pm clear {pkg}")
        for role in roles:
            if old.get(role):
                shell(f"cmd role add-role-holder --user 0 {role} {old[role]} 2>/dev/null"
                      f" || cmd role add-role-holder {role} {old[role]} 0")
            if pkg in holders(role):
                shell(f"cmd role remove-role-holder --user 0 {role} {pkg} 2>/dev/null"
                      f" || cmd role remove-role-holder {role} {pkg} 0")
        note(f"first open again: data cleared, roles back with {old}")
        shell(f"am start -n {activity} >/dev/null 2>&1")
        ask = fo.get("ask", "set as default").lower()
        asked = []
        root = wait_for(lambda r: find(r, lambda w: w == fo["start"]) is not None, 60)
        if root is None:
            problem(f"first open didn't show {fo['start']}")
        else:
            tap(find(root, lambda w: w == fo["start"]))
            root = wait_for(lambda r: find(r, lambda w: w.startswith(fo["step"])) is not None, 30)
            if root is None:
                shot("no default-app step")
                problem(f"{fo['start']} didn't show the default-app step ({fo['step']}…)")
            else:
                step = find(root, lambda w: w.startswith(fo["step"]))
                note(f"default-app step: tapped {(step.get('content-desc') or step.get('text'))!r}")
                tap(step)
                for _ in range(len(roles)):
                    root = wait_for(lambda r: find(r, lambda w: w.lower() == ask) is not None, 30)
                    if root is None:
                        break
                    title = find(root, lambda w: w.startswith("Set ") and " as your default" in w)
                    words = (title.get("text") or title.get("content-desc")) if title is not None else "?"
                    asked.append(words)
                    shot(f"android asks {len(asked)}")
                    m = re.match(r"Set (.+?) as your default", words)
                    if m:
                        rows_named = [n for w, n in named(root) if w == m.group(1)]
                        if rows_named:
                            tap(rows_named[-1])
                            time.sleep(1)
                            root = dump()
                    ok = find(root, lambda w: w.lower() == ask)
                    if ok is not None:
                        tap(ok)
                    time.sleep(3)
        note(f"Android's questions on first open: {asked}")
        time.sleep(5)
        held = {role: pkg in holders(role) for role in roles}
        note(f"after the default-app step, held: {held}")
        if len(asked) < len(roles):
            problem(f"first open asked Android {len(asked)} of the {len(roles)} roles' questions: {asked}")
        if not all(held.values()):
            problem(f"after answering yes to every question, roles held: {held}")
        shot("after the default-app step")

    with open(os.path.join(out, "report.md"), "w", encoding="utf-8") as f:
        f.write("# Fresh-install restore check\n\n")
        f.write("\n".join(f"- {n}" for n in notes) + "\n\n")
        f.write("## Problems\n\n" + ("\n".join(f"- {p}" for p in problems) if problems else "None.") + "\n")
    print("restore check:", "failed" if problems else "passed")
    return 1 if problems else 0


if __name__ == "__main__":
    if len(sys.argv) != 6:
        print("usage: restore_check.py <package> <join link> <sent.json> <out folder> <spec.json>")
        sys.exit(2)
    sys.exit(main(sys.argv))
