#!/usr/bin/env python3
"""
The screens check for Rust apps made of plenty-ui pieces (the Rust twin of plenty-apps' tools/screens.py).

It goes through first open, every tab, and every Settings page and button, the way a person would: taps it, takes a
screenshot, and notes what happened (opened a page, opened a dialog, did nothing, or the app closed). It finds things
by what a screen reader hears (Slint gives each button its words), so it also shows where something has no words.
Everything goes in <out>/report.md and <out>/shots/.

Usage: screens.py <apk or package> <out dir>

PLENTY_SCREEN_VARIANTS: which screens to check, comma separated, of normal, large-text (text 1.5 times as big),
small-phone (720 x 1280), tablet (1600 x 2560), sideways and dark: the six of plenty-apps' screens check (its
dim-dark is the phone's dark mode here, which the Rust apps follow only when set to). Anything but "normal" changes the device's display settings, so it runs only on an emulator (CI); on a real
phone the check refuses, and runs "normal" only with PLENTY_SCREENS_ON_PHONE=1, never tapping anything that leaves
the app (pickers, sharing, permissions, crashes on purpose). Variants join with "+": small-phone+large-text is the
small phone at text 1.5 times as big (where Wallet's Looks check found rows drawn over each other, 17 Dec 2026).

PLENTY_SCREENS_ALSO: Settings rows the walk may not reach (it stops after fifteen scrolls), comma separated: each is
opened from Settings before the walk, pictured at its top and again scrolled to its end, so the end of the page shows
above the gesture bar (the sample's "Wallet pieces", Plenty Core's chooser screen).

Since Plenty Core 0.33.0 (one Join Plenty Connect for every app, 18 Dec 2026): once per run, Settings › Plenty Connect
› Join Plenty Connect is opened and must show Scan the QR code, Paste and Join together; on the emulator Scan must say
why the camera first, and with the camera refused (or none) the page must say so with Paste still there, never
Android's scanner error; then Back must leave it. In the walk, Join Plenty Connect is pictured and closed.

Since Plenty Core 0.32.0 (the alignment findings, 17 Dec 2026):
- A walk that ends before Settings' last row is a problem (it said "Problems: None" for walks that stopped early), and
  so is a Settings with Privacy and security or About that the walk never opened.
- Every bottom-bar tab is opened and pictured before Settings (a tab is a checkable button low on the screen).
- Sideways really turns: the turn is checked from the picture's own size; if Android won't turn, the screen is made
  wider than tall instead; if neither works, that's a problem.
- The app runs in Australian English: PLENTY_SCREENS_LOCALE (default en-AU; "" leaves the emulator's own) is set as
  the app's own language (Android 13 and later), so dates, units and the week's first day are Australia's.
- Made-up content, so lists, a thing's screen, editors and players are pictured, not only empty screens:
  PLENTY_SCREENS_BEFORE, a script run once after the app is installed and before the walks (it gets the package as
  $1 and in PLENTY_PKG, and ADB): the app's tools/screens-before.sh writes its made-up records there (as Warranty
  and Plants do). PLENTY_SCREENS_FILES, a folder of test files pushed to the emulator before the walks: pictures to
  Pictures, sound to Music, video to Movies, PDFs and text to Documents, anything else to Download, then the
  phone's media list is refreshed. Both only on an emulator.

Since Plenty Core 0.33.0 (every problem in one run; Declan, 18 Dec 2026: each two-hour run found one fault and the
walk ended there, so the next run found the next):
- The walk carries on after every problem. Each is printed to the log as it's found ("PROBLEM: …", with its page,
  its row and its picture's number), kept in report.md's Problems in the order found (report.md is written again
  after each one, so a run cut short still has its list), and the check fails at the end if there was any.
- When the walk loses its place (the app closed, went away, or couldn't be found on the page being walked), the app
  is brought back (Back, then its launcher activity, then stopped and opened again), the page being walked is
  opened again the way the walk reached it (Settings, then each row), the row that lost it is skipped, and the walk
  carries on from the next row ("RECOVERED: …" in the log). Only an app that can't be brought back at all ends the
  walk, with that problem. Each row the walk opens is printed ("walk: …"), so the log shows how far it got.
- PLENTY_SCREENS_SELFTEST=1 (with the sample built with its `selftest` feature, never in a release): the sample's
  Settings › Sample checks has rows that close the sample after opening Android's settings, one on Settings itself
  and one on its Recovery self-test page (with a button with no words); the check passes only when those three
  planted problems are each listed as PROBLEM, the walk came back twice, Recovery self-test's last row and the rest
  of Settings were walked, and there was no other problem.

Since the faster checks (20 Dec 2026: one Screens run took two hours, half of it one long Settings walk):
- PLENTY_SCREENS_SHARD=k/n (1 ≤ k ≤ n): this run walks only its share of Settings' top-level rows, dealt by how
  long each took to walk (shard_of and ROW_MINUTES, Plenty Core 0.34.7), so n emulators walk one screen side by side. Every shard still goes through first open,
  Join Plenty Connect and the tabs; the PLENTY_SCREENS_ALSO pages are walked in shard 1. The sample's own checks
  (the look and App lock, the bulk delete, Lock again after with the reminder, the big bin, and from Plenty Core
  0.35.3 the swipe row around a row that holds, swipe_check) each run in a shard of
  their own, from the last back (special_shard). PLENTY_SCREENS_BUDGET_MIN (app-screens.yml sets it 20 minutes
  inside the job's limit; 100 if unset): past it, a shard stops before its next top-level row and names it, so its
  report is kept (Plenty Core 0.34.9). A top-level row not in the
  list Settings showed at the start is walked by shard 1. Each shard writes <out>/rows.txt (every top-level row it
  saw) and <out>/walked-rows.txt (the ones it walked), and tools/screens-merge.py fails the check unless every row
  any shard saw was walked by one of them. The self-test may run in shards too (Plenty Core 0.34.5): each writes what
  it found to <out>/selftest.json and fails only on a problem that wasn't planted, and screens-merge.py --selftest
  judges the shards together (tools/screens_selftest.py), so every planted problem must be found by one of them.
- A look at the screen is one adb call (uiautomator's dump straight to adb, not a file on the device read back);
  the walk's steps are the same. The log's last line says how many looks were taken.

Since Plenty Core 0.34.1 (track D; faster checks 6.3 and 6.6, plan 4.2):
- Coverage on every page: each shard writes <out>/seen-rows.txt (every row seen on each page it walked, "<screen>:
  Settings › … › row", with "(left: why)" for one left on purpose: the skip list, Back, Search settings, a dialog's
  or message's button) and <out>/walked-rows.txt (every row it walked, the same form; the top-level ones it walked
  are in top-walked-rows.txt). A row seen and neither walked nor left for a stated reason is a problem ("seen, never
  walked"), in screens.py itself and again in screens-merge.py, so nothing two levels deep drops out unseen.
- A row whose tap did nothing on screen is tapped once more after the list moves up (every walk, not only shards);
  one that does nothing twice is a problem, unless the app lists it as inert, one row at a time, each with its
  reason: PLENTY_SCREENS_INERT, a file of lines "Settings › page › row | why" (a line starting "#" is a comment; a
  row ending in "…" stands for every row whose words start so). Inert rows that did nothing are listed in the
  report with their reason. A list of choices pictured once leaves its choices with that reason. A page that
  closed along with one it opened is opened again the way the walk came (up to 10 times a page) to walk the rest.
- At a page's end, rows under Android's own bars (by Android's account) are tried anyway: sideways on the
  wider-than-tall screen Android reports a navigation bar over rows that taps still reach.
- `on_screen`: a row counts as on screen only when its middle is inside the screen, off Android's status and
  navigation bars (from `dumpsys window`) and inside every list it scrolls in; otherwise it waits for a scroll, as a
  row under the bottom bar does (Slint reports a row's whole box even when it's cut off, so taps landed on nothing).
- `scroll_to_top()` swipes from the middle down, so it works sideways too (from 30% down it began on the top bar).
- Join (the join link's, and Join Plenty Connect's check) is scrolled to before it's tapped or looked for.
- The self-test also plants a row that drops out of its page as the walk reaches it (it must be listed as seen,
  never walked) and a page of rows longer than the screen (Cut-off rows self-test: every row must be walked).
"""
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import screens_selftest  # noqa: E402  (tools/screens_selftest.py, beside this file, even under python3 -I)
import layout_rules  # noqa: E402  (tools/layout_rules.py: the layout dump's rules, Plenty Core 0.34.7)

TARGET, OUT = sys.argv[1], sys.argv[2]
ADB = os.environ.get("ADB", "adb")
SHOTS = os.path.join(OUT, "shots")
os.makedirs(SHOTS, exist_ok=True)
report, problems = [], []
shot_no = [0]
# each problem once, in the order found; every row the walk opened ("normal: Settings › About"); times the walk was
# brought back after losing its place
seen_problems = set()
walked = []
recovered = [0]
# a walk that keeps losing its place stops trying after this many (each time skips a row, so it always moves on)
MAX_RECOVERIES = 40
SELFTEST = os.environ.get("PLENTY_SCREENS_SELFTEST") == "1"

# PLENTY_SCREENS_SHARD=k/n: this run's share of Settings' top-level rows (see the top). SHARD_ORDER is Settings' rows
# as the walk found them on opening it; the rows seen and walked go to rows.txt and walked-rows.txt.
_shard = re.fullmatch(r"\s*(\d+)\s*/\s*(\d+)\s*", os.environ.get("PLENTY_SCREENS_SHARD", "") or "1/1")
SHARD_K, SHARD_N = (int(_shard[1]), int(_shard[2])) if _shard else (0, 0)
if not 1 <= SHARD_K <= SHARD_N:
    print(f"PLENTY_SCREENS_SHARD: {os.environ.get('PLENTY_SCREENS_SHARD')!r} isn't k/n with 1 ≤ k ≤ n")
    sys.exit(2)
SHARD_ORDER = []
shard_seen, shard_walked = [], []
# rows in sight at a page's end and not tapped, with why (said with their "seen, never walked")
held_back = {}
# (page, row) tapped once more after doing nothing (explore)
shard_retried = set()
# coverage on every page (faster checks 6.6): every row seen on a page the walk opened, as "<screen>: Settings › … ›
# row", with why it was left (None: it's to be walked), and every row walked; written to seen-rows.txt and
# walked-rows.txt, and a row seen but neither walked nor left for a stated reason is a problem
rows_seen = {}
# the title of a page the walk opened: the way it first came (path) and the first look at it, to know the page again
# when another row opens it with the same rows: Weather pieces' "Canberra. Your places" became "Cairns. Your places"
# once Cairns showed, and Tool screen: Pay's Change opens Mode picker's Switch to. Its rows were walked the first time
# and were "seen, never walked" after (Screens 50959885288, self-test 50959969631). Met again, it's pictured, listed in
# the report and closed. A page that has two ways in where the Standard places it once (Format, 0.34.1) is caught by
# plenty-ui's own test that every Settings page opens from one row.
opened_from = {}
met_again = []


def same_rows(before, after):
    """Two looks at a page with the same rows by their first words (what a row is, not what it says now: a place's
    ", showing" moves to the place showing)."""
    was = {first_words(nm) for nm, _ in tappables(before)} - {"Back"}
    now = {first_words(nm) for nm, _ in tappables(after)} - {"Back"}
    return len(was) >= 2 and was == now


def closes(name):
    """True for a button that closes something on the page (Close find, Cancel), walked after the rest."""
    return (name.split() or [""])[0] in ("Close", "Cancel", "Dismiss")
rows_walked = set()
# PLENTY_SCREENS_INERT (see the top): rows the app says rightly do nothing on screen, each with its reason (a busy
# button, a choice already chosen, a thing the check's emulator hasn't got). Every other row that does nothing twice is
# a dead button and a problem (Plenty Core 0.34.1)
INERT = {}
_inert_file = os.environ.get("PLENTY_SCREENS_INERT", "").strip()
if _inert_file:
    with open(_inert_file, encoding="utf-8") as fh:
        for _line in fh:
            _line = "" if _line.lstrip().startswith("#") else _line.strip()
            if _line:
                _row, _, _why = _line.partition(" | ")
                if not _why.strip():
                    print(f"PLENTY_SCREENS_INERT: {_line!r} has no reason (\"row | why\")")
                    sys.exit(2)
                INERT[_row.strip()] = _why.strip()
inert_met = []
unusable = set()  # buttons Android was told can't be used now: "mode: page › button", listed in the report
read_only = set()  # boxes read only to Android: "mode: page › box", listed in the report
chosen_again = []  # a choice tapped while already the chosen one: nothing to change (not an on/off switch)
# an on/off switch's classes: one that stays as it was when tapped is a dead switch, on or off
ONOFF = ("android.widget.Switch", "android.widget.CheckBox")
unread_switch = []  # switches whose on or off the walk couldn't read (a finding with its reason)


def inert(where):
    """The reason `where` (Settings › … › row) is listed as inert, or None."""
    for row, why in INERT.items():
        if where == row or (row.endswith("…") and where.startswith(row[:-1])):
            return why
    return None


# Never tapped: they would wipe, leave, or send something somewhere (or send the thing out of the list it's in: Price
# Tracker's Stop watching moved the coffee machine out of Watching, so the walk couldn't open it again, 17 Dec 2026).
SKIP = re.compile(r"delete|clear|erase|reset|remove|forget|leave|disconnect|sign out|empty|send feedback|"
                  r"stop watching|stop following|stop sharing|stop tracking|unfollow|unsubscribe|unwatch|"
                  r"\bcall\b|github|website|source code|privacy policy|licen[cs]e|donate|\brate\b|crash", re.I)
# On a real phone, nothing that opens another app or Android's own screens either.
SKIP_ON_PHONE = re.compile(r"choose|export|import|share|send|pair|scan|join|permission|notification|camera|allow|"
                           r"app permissions|move|open in|browser|email", re.I)
TAPPABLE = ("android.widget.Button", "android.widget.CheckBox", "android.widget.Switch", "android.widget.RadioButton",
            "android.widget.ToggleButton", "android.widget.ImageButton")


# looks at the screen (dump()) taken in the run, for the log's last line
looks = [0]
# the look taken when the screen settled (D.9), handed to the next dump() if nothing was done on the phone since
kept_look = [None]
# the last look taken at the screen, for where a swipe begins (swipe: a header over the screen's middle), without a
# look of its own before every swipe
last_look = [None]
# the first look after the last tap, taken before the screen settled, and whether a toast was up then: a message
# that came and went while it settled (Copy's 4-second "Copied") still answered the tap
first_look = [None]
toast_seen = [False]
# what changes the screen: any of these through adb shell drops the kept look
ACTS = ("input ", "am ", "monkey ", "settings put", "wm ", "cmd ")


# adb's own failures tried again (each an ADB line in the log), and how many one walk may have before it's a problem:
# more than a few and the emulator's link was unsteady, so the walk isn't trusted to have seen what it says
adb_glitches = [0]
ADB_GLITCH_LIMIT = 5


def sh(*args, timeout=60):
    """A command's output. adb's own failures ("error: closed", "error: device offline", "adb: …": nothing reached the
    phone) are tried again, up to four times, a moment apart (after the second, once the phone is back), and said in
    the log as ADB lines: in Plenty Core 0.35.0's
    round 2 three adb calls came back empty within 7 ms, so the app was taken to have gone away ("another app was in
    front", the WHY lines empty) while it was still there. A command that ran on the phone and failed (a grep that
    matched nothing) isn't tried again. A retry only asks again: whether the app is there is still the answer's (a real
    crash still fails its row), and more than ADB_GLITCH_LIMIT of them on one walk is a problem of its own."""
    for attempt in range(4):
        try:
            r = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
        except subprocess.TimeoutExpired:
            return ""
        err = (r.stderr or "").strip()
        if (r.returncode == 0 or r.stdout or args[:1] != (ADB,)
                or not (err.startswith("error:") or err.startswith("adb:"))):
            return r.stdout
        adb_glitches[0] += 1
        print(f"ADB: {err[:200]} (try {attempt + 1} of 4: {' '.join(str(a) for a in args[1:])[:80]})", flush=True)
        time.sleep(1 + attempt)
        if attempt == 1:
            # still failing: wait for the phone to be back (up to 6 minutes: round 2's outages went quiet for that
            # long, every call empty, then the walk carried on), and say how long it took and how long the phone has
            # been up (a restart of the emulator would show)
            began = time.monotonic()
            try:
                subprocess.run([ADB, "wait-for-device"], capture_output=True, timeout=360)
            except subprocess.TimeoutExpired:
                pass
            try:
                said = subprocess.run(
                    [ADB, "shell", f"cat /proc/uptime; grep -E 'MemAvailable|SwapFree' /proc/meminfo; pidof {PKG}"
                     f" || echo 'the app: not running'; logcat -d -b crash -t 20"],
                    capture_output=True, text=True, timeout=30).stdout.splitlines()
            except subprocess.TimeoutExpired:
                said = []
            up = said[0].split()[:1] if said else []
            # how long the phone has been up (a restarted emulator shows), its free memory, whether the app's process
            # is there and the crash log's last lines: whether the app took the emulator down or adb only dropped
            print(f"ADB: waited {time.monotonic() - began:.0f} s for the phone; up {up[0] if up else '?'} s; "
                  + "; ".join(ln.strip() for ln in said[1:] if ln.strip())[:600], flush=True)
    return r.stdout


def shell(cmd, timeout=60):
    if cmd.startswith(ACTS):
        kept_look[0] = None
    return sh(ADB, "shell", cmd, timeout=timeout)


def on_emulator():
    return shell("getprop ro.kernel.qemu").strip() == "1" or "emulator" in sh(ADB, "get-serialno")


PHONE = not on_emulator()
if os.path.isfile(TARGET):
    out = sh(ADB, "install", "-r", TARGET, timeout=300)
    if "Success" not in out:
        print("couldn't install:", out.strip()[-300:])
        sys.exit(1)
    badging = sh(os.environ.get("AAPT", "aapt2"), "dump", "badging", TARGET)
    m = re.search(r"package: name='([^']+)'", badging)
    PKG = m.group(1) if m else ""
else:
    PKG = TARGET
if not PKG:
    print("couldn't tell the app's package")
    sys.exit(1)


def dump():
    if kept_look[0] is not None:
        root, kept_look[0] = kept_look[0], None
        return root
    return fresh_dump()


def settled_shape(root):
    """What must stop changing before the screen counts as settled (D.9): the screen's turn, the app's size (the
    keyboard coming up shrinks it), and each of the app's pieces with its words, tick and place (a list still
    scrolling, a page still sliding in)."""
    return ([root.get("rotation")]
            + [(label(n), n.get("checked"), n.get("bounds")) for n in root.iter("node") if n.get("package") == PKG])


def wait_still(least=0.4, most=4.0):
    """After a tap, Back or a swipe: wait at least `least` seconds, then until two looks in a row agree (the turn,
    the size, the keyboard and the lists all still), at most `most` seconds. The last look is kept for the next
    dump(), so settling costs no extra look when the screen was already still (Plenty Core 0.34.4, plan D.9; the
    fixed waits it replaces were too short on a slow emulator and too long on a quick one)."""
    time.sleep(least)
    until = time.monotonic() + most
    toast_seen[0] = toast_up()
    before = fresh_dump()
    first_look[0] = before
    while True:
        now = fresh_dump()
        if settled_shape(now) == settled_shape(before) or time.monotonic() > until:
            kept_look[0] = now
            return now
        before = now
        time.sleep(0.25)


def toast_up():
    """Whether Android shows a toast now (a window of its own, which uiautomator's look doesn't hold)."""
    out = shell("dumpsys window windows | grep -c -E 'Window[{][0-9a-f]+ u0 Toast[}]'")
    return out.strip() not in ("", "0")


def fresh_dump():
    looks[0] += 1
    # one adb call: uiautomator writes the tree straight to adb ("UI hierchary dumped to: /dev/tty" after it)
    out = sh(ADB, "exec-out", "uiautomator", "dump", "/dev/tty")
    end = out.rfind("</hierarchy>")
    if out.lstrip().startswith("<?xml") and end > 0:
        try:
            root = ET.fromstring(out[:end + len("</hierarchy>")])
            last_look[0] = root
            return root
        except ET.ParseError:
            pass
    # the older way, through a file on the device
    for _ in range(3):
        shell("uiautomator dump /sdcard/plenty-screens.xml >/dev/null 2>&1")
        xml = shell("cat /sdcard/plenty-screens.xml")
        shell("rm -f /sdcard/plenty-screens.xml")
        try:
            last_look[0] = ET.fromstring(xml)
            return last_look[0]
        except ET.ParseError:
            time.sleep(1)
    return ET.fromstring("<hierarchy/>")


def nodes(root):
    return [n for n in root.iter("node") if n.get("package") == PKG]


def label(n):
    # a no-break space (plenty_ui::words::no_lone_word, Plenty Core 0.34.8) reads as a space
    return (n.get("text") or n.get("content-desc") or "").replace("\u00a0", " ").strip()


def bounds(n):
    m = re.findall(r"\d+", n.get("bounds") or "")
    return tuple(int(v) for v in m) if len(m) == 4 else None


def tappables(root):
    """The buttons and rows on screen, top to bottom (Slint's reach Android as buttons with their words)."""
    out, seen = [], set()
    for n in nodes(root):
        if n.get("clickable") != "true" and (n.get("class") or "") not in TAPPABLE:
            continue
        if n.get("enabled") == "false" and label(n):
            # a button that can't be used now says so to Android (a call's Merge with one call): listed, not tapped
            unusable.add(f"{current[0]}: {title(root) or 'a page with no title'} › {label(n)}")
            continue
        if n.get("class") == "android.widget.CheckBox" and n.get("clickable") != "true" and label(n):
            # a box read only to Android (MarkdownView's boxes where a note can't be changed, Plenty Core 0.34.1):
            # ticked or not, nothing to tap; listed in the report, never walked
            read_only.add(f"{current[0]}: {title(root) or 'a page with no title'} › {label(n)}"
                          f"{' (ticked)' if n.get('checked') == 'true' else ''}")
            continue
        b, name = bounds(n), label(n)
        if not b or b[3] - b[1] < 20:
            continue
        if not name:
            problem(f"{current[0]}: {title(root) or 'a page with no title'}: a button with no words at {b} "
                    f"(a screen reader can't name it)")
            continue
        if name not in seen:
            seen.add(name)
            out.append((b[1], name, n))
    return [(name, n) for _, name, n in sorted(out, key=lambda x: x[0])]


# The bars Android draws over the app (the status bar, and the navigation or gesture bar), as boxes, for each size of
# screen the walk has seen (they move with the variant: a tablet's, a sideways screen's)
BARS = {}


def system_bars(extent):
    """The status and navigation bars' boxes on a screen `extent` big (from Android's own list of what covers the
    window, `dumpsys window`); when Android doesn't say, the usual sizes: 24 dp at the top, 48 dp at the bottom."""
    if extent in BARS:
        return BARS[extent]
    found = {}
    frame = r"type=(statusBars|navigationBars) frame=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\] visible=true"
    for kind, a, b, c, d in re.findall(frame, shell("dumpsys window")):
        box = (int(a), int(b), int(c), int(d))
        if box[2] > box[0] and box[3] > box[1] and box[2] <= extent[2] and box[3] <= extent[3]:
            found.setdefault(kind, {}).setdefault(box, 0)
            found[kind][box] += 1
    boxes = [max(seen, key=seen.get) for seen in found.values()]
    if not boxes:
        m = re.search(r"(\d+)", shell("wm density").split("Override density:")[-1])
        dp = int(m.group(1)) / 160 if m else 2.625
        boxes = [(extent[0], extent[1], extent[2], extent[1] + int(24 * dp)),
                 (extent[0], extent[3] - int(48 * dp), extent[2], extent[3])]
    BARS[extent] = boxes
    return boxes


def extent(root):
    """The screen's box, as the look at it found it (every window's box together); None for an empty look."""
    boxes = [bounds(m) for m in root.iter("node") if bounds(m)]
    if not boxes:
        return None
    return (min(e[0] for e in boxes), min(e[1] for e in boxes), max(e[2] for e in boxes), max(e[3] for e in boxes))


# at a page's end, rows Android's own bars cover by its account are tried anyway (sideways on the wider-than-tall
# screen, Android reports a navigation bar the app's last rows sit under and that taps still reach: the sideways
# shards never reached Settings' last rows, Screens 50815680960, 22 Dec 2026)
LENIENT = [False]


def on_screen(root, n):
    """Whether a tap on `n`'s middle lands on it (plan 4.2, CORE-09): inside the screen, off Android's status and
    navigation bars, and inside every list it scrolls in. Slint reports a row's whole box even when its list has
    scrolled part of it out of sight, so a row cut off at the bottom of a list or of the screen had its tap land below
    the list, on nothing, and the rows under it were never walked (2 to 13 such taps a screen, 20 Dec 2026). A row
    that isn't on the screen waits for a scroll, like one under the bottom bar."""
    b = bounds(n)
    if not b:
        return False
    x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
    whole = extent(root)
    if not whole:
        return True
    if not (whole[0] <= x < whole[2] and whole[1] <= y < whole[3]):
        return False
    if not LENIENT[0] and any(o[0] <= x < o[2] and o[1] <= y < o[3] for o in system_bars(whole)):
        return False
    parent = {c: p for p in root.iter("node") for c in p}
    up = parent.get(n)
    while up is not None and not LENIENT[0]:
        # (at a page's end, once more with the list's own box not counted either: the list can't move further, and
        # sideways Settings' last rows, in sight, were never walked by any shard, Screens 50978736821)
        if up.get("scrollable") == "true":
            o = bounds(up)
            if o and not (o[0] <= x < o[2] and o[1] <= y < o[3]):
                return False
        up = parent.get(up)
    return True


def under_header(root, n, at_y=None):
    """Whether `n`'s middle (or the point of it at height `at_y`) is under the page's own header, which its list scrolls under (sideways Weather: the rows
    slide up under the place, the temperature and the place dots; Slint marks no list as scrollable, so the list's box
    isn't known). Drawn before the list, the header comes first, and a tap on a row's middle under it lands on the
    header: on the dot for the place already showing, "did nothing twice" (Screens 51360360429). Over the row: a button
    inside the row's box that isn't part of it, or, over a row as wide as a list's, words as wide as the row that begin
    above it (only a header's are: a panel's small chips over the page's words are walked, Screens 51386997893)."""
    b = bounds(n)
    whole = extent(root)
    if not b or not whole:
        return False
    x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2 if at_y is None else at_y
    parent = {c: p for p in root.iter("node") for c in p}
    mine = set(n.iter("node"))
    up = parent.get(n)
    while up is not None:
        mine.add(up)
        up = parent.get(up)
    wide = (b[2] - b[0]) >= 0.7 * (whole[2] - whole[0])
    for m in nodes(root):
        if m is n:
            return False
        if m in mine:
            continue
        o = bounds(m)
        # a row as wide as a list's with a button of the header's wholly inside its box, drawn before it: the row has
        # slid under the header's card (small phone at large text: Weather pieces' place dots inside Through Do Not
        # Disturb's box, the row hidden under the card, its middle on the header's words, 584 px wide to the row's
        # 672: "did nothing twice", Plenty Core 0.35.3, Screens 53084433735, picture 077)
        if (wide and o and o != b and (m.get("clickable") == "true" or (m.get("class") or "") in TAPPABLE)
                and b[0] <= o[0] and b[1] <= o[1] and o[2] <= b[2] and o[3] <= b[3]):
            return True
        if not o or not (o[0] <= x < o[2] and o[1] <= y < o[3]):
            continue
        tappable = m.get("clickable") == "true" or (m.get("class") or "") in TAPPABLE
        if tappable and b[0] <= o[0] and b[1] <= o[1] and o[2] <= b[2] and o[3] <= b[3] and o != b:
            return True
        if (not tappable and wide and label(m) and len(list(m.iter("node"))) == 1 and o[1] < b[1]
                and (o[2] - o[0]) >= 0.9 * (b[2] - b[0])):
            return True
    return False


def covered(root, n):
    """Whether something drawn later (the bottom bar's tabs, a floating button) sits over the middle of `n`, where a
    tap lands. A row scrolled partly out of its list still reports its whole box (Slint's boxes aren't cut to the
    list), so its middle can be under the bottom bar: tapping it there opened Archive in place of Settings' Recycle
    bin (Price Tracker, 17 Dec 2026). Such a row waits until a scroll brings it up."""
    b = bounds(n)
    if not b:
        return False
    if not on_screen(root, n):
        # cut off by the list or the screen's edge: as good as covered, it waits for a scroll (plan 4.2)
        return True
    if under_header(root, n):
        return True
    x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
    parent = {c: p for p in root.iter("node") for c in p}
    mine = set(n.iter("node"))
    up = parent.get(n)
    while up is not None:
        mine.add(up)
        up = parent.get(up)
    # the list `n` scrolls in: a piece drawn after the list and outside it sits over it, a card as much as its
    # buttons (sideways Voice Recorder's player card covers the list's lower half; the list's own Play under it "did
    # nothing twice", Screens 50995218233)
    lists = [u for u in mine if u is not n and u.get("scrollable") == "true"]
    inside = set()
    for u in lists:
        inside |= set(u.iter("node"))
    later = after_list = False
    for m in nodes(root):
        if m is n:
            later = True
            continue
        if lists and m in lists:
            after_list = True
        if m in mine or m in inside:
            continue
        if after_list and lists and any(
                d.get("clickable") == "true" or (d.get("class") or "") in TAPPABLE for d in m.iter("node")):
            # something to tap (or holding something to tap: a card with its buttons) over the list. Words alone over
            # it don't count: Slint passes a tap through words with nothing to tap (the sample's "tried" line)
            o = bounds(m)
            if o and o[0] <= x < o[2] and o[1] <= y < o[3]:
                return True
        if not later:
            continue
        if m.get("clickable") != "true" and (m.get("class") or "") not in TAPPABLE:
            continue
        o = bounds(m)
        if o and o[0] <= x < o[2] and o[1] <= y < o[3]:
            return True
    return False


def checked(root):
    """The words of every switch, tick and choice that's on."""
    return {label(n) for n in nodes(root) if n.get("checked") == "true" and label(n)}


# Android's own pickers, opened over the app (DatePickerDialog, TimePickerDialog)
ANDROID_PICKERS = ("android.widget.DatePicker", "android.widget.TimePicker", "android.widget.CalendarView")


def android_picker(root):
    return any((n.get("class") or "") in ANDROID_PICKERS
               or (n.get("resource-id") or "").startswith(("android:id/date_picker", "android:id/time_picker"))
               for n in nodes(root))


def picker_ok(root):
    """The OK button of Android's own picker (android:id/button1), or None."""
    return next((n for n in root.iter("node") if (n.get("resource-id") or "") == "android:id/button1"), None)


# what the sample says once a date and time are picked (system::pick_date): there the answer must show
PICKED = re.compile(r"Picked \d{4}-\d\d-\d\d")


def answer_picker(page):
    """Android's picker open over `page` (the look before the tap that opened it): OK pressed on it, and on each
    picker that comes after it (a date, then its time; three at most), as a person would. The answer must reach the
    app: the app still running, no UnsatisfiedLinkError (a shell class with a native answer that didn't load the
    Rust library first, Plenty Core guide §12), and no picker left open. In the sample the answer must also show
    ("Picked 2026-12-25 at 09:30"); in an app, new words or none are both fine (a date already the one shown).
    Returns the problem's words, or None; a note says what happened."""
    # the log from now on only (never cleared: that would lose an earlier crash the workflow prints at the end)
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    kinds = []
    seen = set()
    for _ in range(3):
        look = dump()
        if not android_picker(look):
            break
        ok = picker_ok(look)
        if ok is None:
            return "Android's picker has no OK button to press"
        kinds.append("time" if any((n.get("class") or "") == "android.widget.TimePicker"
                                   for n in look.iter("node")) else "date")
        first_look[0] = None
        tap(ok)
        if not alive():
            return f"the app closed when OK was pressed on Android's {kinds[-1]} picker"
        # the app's words in every look from here (a message can go by itself before the last look), and the next
        # picker (the time after the date), which comes once the app's Rust has had the answer: a moment for it
        for look in (first_look[0], dump()):
            if look is not None and not android_picker(look):
                seen |= {label(m) for m in nodes(look) if label(m)}
        for _ in range(6):
            look = dump()
            if android_picker(look) or not alive():
                break
            seen |= {label(m) for m in nodes(look) if label(m)}
            time.sleep(0.5)
    else:
        if android_picker(dump()):
            return f"Android's picker was still open after OK was pressed {len(kinds)} times"
    log = shell(f"logcat -d -b main,crash -t '{since}' | grep -E 'UnsatisfiedLinkError|No implementation found for' "
                f"| tail -3") if since else ""
    if log.strip():
        return (f"OK on Android's {' and '.join(kinds)} picker didn't reach the app's Rust: "
                f"{log.strip().splitlines()[-1][-200:]}")
    if not alive():
        return f"the app closed after Android's {' and '.join(kinds)} picker"
    new = sorted(seen - {label(m) for m in nodes(page) if label(m)})
    note(f"OK pressed on Android's {' and '.join(kinds) or 'picker'}"
         f"{': the app then said ' + ', '.join(repr(w) for w in new[:3]) if new else ''}")
    if PKG.startswith("org.plentysoftware.sample") and not any(PICKED.search(w) for w in new):
        return (f"OK on Android's {' and '.join(kinds)} picker, and the sample never said what was picked "
                f"(\"Picked …\")")
    return None


def panel_alone(page, after):
    """A panel of Plenty Core's over the page, with the page itself out of Android's tree (Plenty Core 0.34.7: the
    menu and the dialog drawn by PlentyWindow): dialog words the page didn't have, and none of the page's own
    buttons left."""
    had = set(dict(tappables(page))) - {"Back"}
    has = set(dict(tappables(after))) - {"Back"}
    return bool(has - had) and bool((has - had) & DIALOG_BUTTONS) and not has & had


def shape(name):
    """A row's words with its numbers taken out ("Speed 1.25×. Tap to change." and "Speed 2×. Tap to change." are one
    button that counts up)."""
    return re.sub(r"\d[\d.,:]*", "#", name)


def first_words(name):
    """A row's words up to its first comma or full stop: the thing's name ("Hatchback" of "Hatchback, Main car.
    Petrol · U91 · 50 L")."""
    return re.split(r"[,.·]", name, maxsplit=1)[0].strip()


def signature(root):
    # words, and whether each switch is on: turning one on is a change
    return [label(n) + ("✓" if n.get("checked") == "true" else "") for n in nodes(root) if label(n)]


def title(root):
    """The top bar's title: the first words on screen that aren't a button, nor a box's own words (a note's text in
    its editor, which every tool changed: Notes pieces' Bold was walked as a page of its own, and every tool under
    it, Screens 50913129933)."""
    for n in nodes(root):
        c = n.get("class") or ""
        if c not in TAPPABLE and "EditText" not in c and n.get("editable") != "true" and label(n):
            # a pager's place in its title ("My location · 2 of 3") isn't the page's name: one page, whichever place
            # shows (Weather pieces was walked as three pages and lost its place, Screens 50913129933)
            return re.sub(r"\s*·\s*\d+ of \d+$", "", label(n))
    return ""


def alive():
    return bool(shell(f"pidof {PKG}").strip())


def in_front():
    return PKG in shell("dumpsys activity activities | grep -m1 topResumedActivity")


def android_window_over(root):
    """A window of Android's own over the app, its activity still on top: the screen shows nothing of the app's.
    Android's "add this tile to Quick Settings?" question is such a window: the walk took it for an untitled page of
    the app's and walked the rows dimmed behind it (tablet, Screens 50995218233). (Checking Android's focused window
    in in_front() closed pages that were the app's own, Screens 51034702942.)"""
    return bool(list(root.iter("node"))) and not nodes(root)


def tap(n):
    b = bounds(n)
    shell(f"input tap {(b[0] + b[2]) // 2} {(b[1] + b[3]) // 2}")
    wait_still()


# Back from a form the walk changed asks before leaving (the Standard's "Save your changes?": Save · Don't save, or
# older apps' "Throw away your changes?": Throw away · Keep editing). The walk never saves there: it leaves without
# saving and carries on (Health's About you stopped the walk at that question, 17 Dec 2026).
LEAVE_WITHOUT_SAVING = ("Don't save", "Throw away", "Discard", "Discard changes")


def keyboard_up():
    return "mInputShown=true" in shell("dumpsys input_method | grep -m1 mInputShown")


def back():
    # an open keyboard takes the first Back for itself: closed first, so Back leaves the page (Notes' Find in note
    # left the keyboard up, and every Back after it fell one page behind until the walk left the app)
    if keyboard_up():
        shell("input keyevent KEYCODE_BACK")
        time.sleep(0.8)
    root = dump()
    # App lock opening the app can't be passed with Back (it leaves the app, Plenty Core 0.34.9): the sample's made-up
    # PIN opens it instead, back to the page it covered, as Back over any other page would
    if app_lock_up(root):
        keys = dict(tappables(root))
        for _ in range(8):
            tap(keys["Delete"])
        if unlock_2580(dump()):
            report.append("  - (App lock: 2580 opened it, as Back never passes it)")
            wait_still()
            return
    had, was = set(dict(tappables(root))), title(root)
    shell("input keyevent KEYCODE_BACK")
    root = wait_still()
    here = dict(tappables(root))
    # only a question that came up over the same page, never a button of the page Back went to
    go = None
    if title(root) == was:
        go = next((here[w] for w in LEAVE_WITHOUT_SAVING if w in here and w not in had), None)
    if go is not None:
        report.append("  - (asked whether to save the changes: left without saving)")
        tap(go)


def picture():
    """The screen as a PNG."""
    return subprocess.run([ADB, "exec-out", "screencap", "-p"], capture_output=True).stdout


def picture_size(png):
    """A PNG's width and height, from its header (None if it isn't one)."""
    if len(png) < 24 or png[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return int.from_bytes(png[16:20], "big"), int.from_bytes(png[20:24], "big")


# the variant being pictured, so a sideways picture that came out upright is a problem
current = [""]


made_wide = [False]

# the sideways variant's two ways: Android turning the screen, or (when it won't) a wider-than-tall screen
TURN = ("settings put system accelerometer_rotation 0; settings put system user_rotation 1; "
        "cmd window user-rotation lock 1")
WIDE = "cmd window user-rotation lock 0; settings put system user_rotation 0; wm size 2400x1080; wm density 420"


def make_wide():
    """A phone held sideways (the Pixel 9a's shape and density), as plenty-apps' check does, for when Android won't
    turn the screen (or turns it back)."""
    made_wide[0] = True
    shell(WIDE)
    time.sleep(3)


def turn_again():
    """Back from another app or Android's own screen (a chooser, the share sheet, a permission dialog), before the
    next picture: the sideways variant's turn applied again, the same way it was at the start, then up to 10 s
    (every 250 ms) for the screen to be wider than tall (Android's chooser sometimes left it upright, 20 Dec). If it
    never is, nothing is skipped: the next picture's own check reports it upright, as before."""
    if "sideways" not in current[0].split("+"):
        return
    shell(WIDE if made_wide[0] else TURN)
    until = time.monotonic() + 10
    while time.monotonic() < until:
        size = picture_size(picture())
        if size and size[0] > size[1]:
            return
        time.sleep(0.25)


def shot(name):
    if not in_front():
        # never a picture of anything but the app (another app, or the phone's own screens)
        return
    shot_no[0] += 1
    f = f"{shot_no[0]:03d}.png"
    png = picture()
    with open(os.path.join(SHOTS, f), "wb") as fh:
        fh.write(png)
    report.append(f"- `{f}` {name}")
    size = picture_size(png)
    if "sideways" in current[0].split("+") and size and size[0] < size[1] and not made_wide[0]:
        # Android turned the screen when asked and then turned it back (Talk's Messages, 19 Dec: every picture after
        # the first open came out upright): a wider-than-tall screen instead, as when it won't turn, and this
        # picture again
        make_wide()
        report.append("  - (Android turned the screen back upright; it's made 2400 × 1080 instead)")
        png = picture()
        with open(os.path.join(SHOTS, f), "wb") as fh:
            fh.write(png)
        size = picture_size(png)
    if "sideways" in current[0].split("+") and size and size[0] < size[1]:
        problem(f"{current[0]}: pictures are upright ({size[0]} × {size[1]}), not sideways")
    layout_check(name)
    contrast_check(name)


# the layout dump (Plenty Core 0.34.7, plan D.8): each pictured look's drawn sizes, for layout.txt beside report.md
layout_lines = []
layout_seen = set()


def layout_check(name):
    """The layout rules (tools/layout_rules.py) on the look just pictured: a bar button's words cut short, or running
    over the next button (Android's bounds alone never showed it: Talk's Select all on the Pixel 3a). The look is
    kept for the walk's next one, so this costs no extra look when the walk was about to look anyway."""
    root = kept_look[0] if kept_look[0] is not None else fresh_dump()
    kept_look[0] = root
    for line in layout_rules.dump(root, PKG):
        layout_lines.append(f"{current[0]}: {name}: {line}")
    for rule in layout_rules.problems(root, PKG):
        if (current[0], rule) not in layout_seen:
            layout_seen.add((current[0], rule))
            problem(f"{current[0]}: {name}: {rule}")


# The contrast check (Plenty Core 0.35.0, DES-05; the Standard 5.0.1's contrast rule): every page pictured has its
# words measured against what's behind them, from the screen's own pixels and each node's box in the look: 4.5:1 for
# words (text, hints, values), 3:1 for an icon with no words of its own; a control Android is told can't be used now
# isn't measured. In each box the background is its commonest colour, and the words' colour the one furthest from it
# that a few pixels share (a glyph's soft edge, half way between the two, never counts against it). A box with no
# one colour behind it (a photo, a map, a blurred panel) can't be judged and is left. Each page is measured once per
# screen variant, and each word that fails is said once.
CONTRAST_TEXT = 4.5
CONTRAST_ICON = 3.0
# measured ratios a little under the line still pass: a glyph's core is a pixel or two wide, and the emulator's
# rendering moves it a little either way
CONTRAST_SLACK = 0.15
# a box whose words come out under this against what's behind them shows nothing there to read (cut off by its list,
# scrolled away, under the keyboard or hidden): it's left, not failed (Plenty Core 0.35.0 round 1, Notes pieces' Find
# in note: a line under the keyboard measured 1.1:1). A real hint that's too faint (3.7:1) still fails
CONTRAST_UNSEEN = 1.5
contrast_seen = set()
contrast_said = set()


def contrast_ratio(a, b):
    """WCAG 2's contrast ratio of two (r, g, b) colours, 1 to 21."""
    def lum(c):
        out = []
        for v in c:
            v = v / 255
            out.append(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4)
        return 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2]
    hi, lo = sorted((lum(a), lum(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def raw_pixels(data):
    """adb's `screencap` without -p (RGBA, after a 12- or 16-byte header): (width, height, rgba bytes, offset), or
    None when it isn't one."""
    if len(data) < 16:
        return None
    w, h = int.from_bytes(data[0:4], "little"), int.from_bytes(data[4:8], "little")
    for head in (16, 12):
        if w > 0 and h > 0 and len(data) - head == w * h * 4:
            return w, h, data, head
    return None


def screen_pixels():
    """The screen's pixels now, as raw_pixels gives them (None when adb gives none). Squeezed on the phone first
    (gzip, a few hundred KB for a page): the raw 10 MB through adb was followed, a few seconds later, by "adb: device
    offline" on the walk's next call, again and again (Plenty Core 0.35.0's round 3, every time after a page's first
    picture), and in round 2 by "the app went away". Raw as before only when the phone has no gzip."""
    try:
        out = subprocess.run([ADB, "exec-out", "screencap | gzip -1"], capture_output=True, timeout=60).stdout
        data = zlib.decompress(out, 31)
    except (subprocess.TimeoutExpired, zlib.error):
        data = b""
    pixels = raw_pixels(data)
    if pixels is None:
        try:
            pixels = raw_pixels(subprocess.run([ADB, "exec-out", "screencap"], capture_output=True,
                                               timeout=60).stdout)
        except subprocess.TimeoutExpired:
            pixels = None
    return pixels


# what Android draws itself inside the app's window, not the app (its date and time pickers, a dialog's frame): the
# app's own words are Slint's, under its one view, with nothing of Android's above them (Plenty Core 0.35.0 round 1:
# Android's date picker's day numbers measured 1.5:1 to 3.4:1). Words over a picture (the Zoom picture's made-up card)
# are part of the picture, not measured either
ANDROID_OWN = re.compile(r"Picker|Calendar|ViewPager|ScrollView|ListView|RecyclerView|LinearLayout|RelativeLayout|"
                         r"ViewAnimator|Spinner|Toolbar|ActionBar|ImageView|com\.android\.internal")


def overlaps(a, b):
    return a[0] < b[2] and b[0] < a[2] and a[1] < b[3] and b[1] < a[3]


def between(c, a, b):
    """Whether colour `c` is a mix of `a` and `b` (the soft rim where two areas meet), not a colour of its own."""
    d = [b[i] - a[i] for i in range(3)]
    span = sum(v * v for v in d)
    if span < 300:
        return False
    t = sum((c[i] - a[i]) * d[i] for i in range(3)) / span
    if not 0.05 < t < 0.95:
        return False
    return sum((c[i] - a[i] - t * d[i]) ** 2 for i in range(3)) < 3 * 14 * 14


def words_colour(grid, bg, need, around=None):
    """The words' colour in a box, from its pixels `grid` (rows of colours, every other pixel): the largest group of
    like colours that's drawn like words. Glyphs are thin strokes beside the background: most of a group's pixels
    aren't surrounded by their own colour, and most are close to the background. A filled shape (a tab's pill, a
    swatch) is not words, nor what's drawn on it (the microphone on Voice Recorder's Record pill), and the glyphs'
    soft edges are spread over many colours, a few pixels each. (colour, the group's colours), or None."""
    rows, cols = len(grid), len(grid[0]) if grid else 0
    key = {}
    groups = {}
    for y in range(rows):
        for x in range(cols):
            c = grid[y][x]
            if c == bg:
                continue
            if c not in key:
                key[c] = (c[0] >> 4, c[1] >> 4, c[2] >> 4) if contrast_ratio(c, bg) >= 1.05 else None
            g = key[c]
            if g is not None:
                groups.setdefault(g, []).append((y, x))
    # one colour across a step of 16 is still one colour: neighbouring steps whose own colours are a few levels apart
    # are one group (a small orange chevron's pixels fell into three steps of two each, too few to count, and a
    # half-tone beside them was read as its colour, 2.2:1, round 3's self-test)
    main = {}
    for g, cells in groups.items():
        tally = {}
        for y, x in cells:
            tally[grid[y][x]] = tally.get(grid[y][x], 0) + 1
        main[g] = max(tally.items(), key=lambda kv: kv[1])[0]
    joined = {g: g for g in groups}

    def top(g):
        while joined[g] != g:
            g = joined[g]
        return g
    ordered = sorted(groups)
    for i, a in enumerate(ordered):
        for b in ordered[i + 1:]:
            if b[0] - a[0] > 1:
                break
            if (all(abs(a[j] - b[j]) <= 1 for j in range(3))
                    and sum((main[a][j] - main[b][j]) ** 2 for j in range(3)) <= 12 * 12):
                joined[top(b)] = top(a)
    if any(top(g) != g for g in groups):
        merged = {}
        for g, cells in groups.items():
            merged.setdefault(top(g), []).extend(cells)
        groups = merged
        key = {c: (top(g) if g is not None else None) for c, g in key.items()}
    # how near each pixel is to the background: within two of the grid's steps
    near = [[False] * cols for _ in range(rows)]
    for y in range(rows):
        for x in range(cols):
            if grid[y][x] == bg:
                for yy in range(max(0, y - 2), min(rows, y + 3)):
                    row = near[yy]
                    for xx in range(max(0, x - 2), min(cols, x + 3)):
                        row[xx] = True
    def same(y, x, g):
        return 0 <= y < rows and 0 <= x < cols and key.get(grid[y][x]) == g

    glyphs = []
    # the colours of filled shapes in the box, and the colour round it: a thin group that's only a mix of one of them
    # and the background is the rim where they meet (a swatch's edge on the page, a switch's track), not words
    areas = [around] if around is not None and around != bg else []
    for g, cells in groups.items():
        # small words on a small screen are few pixels in each of their shades (the normal screen's call keys: the
        # word under a key in groups of 7 and 8, under the 9 asked, and the key's faint rim taken for it, round 3's
        # self-test): a group a third of `need` may be words; a filled shape needs all of it
        if len(cells) < max(3, need // 3):
            continue
        # inside a filled shape: its own colour two steps away on every side (a bold letter's strokes aren't)
        inside = sum(1 for y, x in cells
                     if all(same(y + dy, x + dx, g) for dy, dx in ((-2, 0), (2, 0), (0, -2), (0, 2), (-1, 0),
                                                                   (1, 0), (0, -1), (0, 1))))
        close = sum(1 for y, x in cells if near[y][x])
        if inside >= 0.5 * len(cells) and len(cells) < need:
            continue
        if inside >= 0.5 * len(cells):
            tally = {}
            for y, x in cells:
                tally[grid[y][x]] = tally.get(grid[y][x], 0) + 1
            areas.append(max(tally.items(), key=lambda kv: kv[1])[0])
        elif close >= 0.5 * len(cells) or (close >= 0.2 * len(cells) and inside <= 0.1 * len(cells)):
            # most of it beside the background, or a fifth of it and thin (strokes, not a filled shape: a tab's pill,
            # mostly filled and partly beside the bar, isn't words, round 3's Lists): only the part beside the
            # background counts. Words under a filled shape, in the colour of an icon on it (a call's Mute: the white
            # microphone on its round key and the white word under it are one group, mostly on the key), are that
            # part; the key's faint rim was taken for the words (round 2's tablet)
            tally = {}
            for y, x in cells:
                if near[y][x]:
                    c = grid[y][x]
                    tally[c] = tally.get(c, 0) + 1
            colour = max(tally.items(), key=lambda kv: kv[1])[0]
            glyphs.append((close, contrast_ratio(colour, bg), colour, set(tally)))
        elif close >= 0.2 * len(cells) and len(cells) >= need:
            # partly filled, partly beside the background: a shape (a tab's pill, an avatar's circle), so the soft rim
            # between it and the background isn't words either (an avatar's rim read 2.7:1, its circle 3.0:1)
            tally = {}
            for y, x in cells:
                tally[grid[y][x]] = tally.get(grid[y][x], 0) + 1
            areas.append(max(tally.items(), key=lambda kv: kv[1])[0])
    glyphs = [t for t in glyphs if not any(between(t[2], bg, a) for a in areas)]
    if not glyphs:
        return None
    # the words: of the groups drawn like words and not much smaller than the largest, the clearest (the soft edge
    # round a switch's track is a thin group too, and fainter than the words beside it)
    # Groups too faint to be seen (under CONTRAST_UNSEEN, never measured) don't set the size: a card's round corners,
    # the black page beyond them, outnumbered small white words on the card, which then fell under a quarter of them,
    # and the words' soft grey edge was taken for them (round 2: Mode picker's 'Tip and split' read 4.1:1)
    biggest = (max((t[0] for t in glyphs if t[1] >= CONTRAST_UNSEEN), default=0)
               or max(n for n, _, _, _ in glyphs))
    _, _, colour, members = max((t for t in glyphs if t[0] >= 0.25 * biggest), key=lambda t: t[1])
    return colour, members


def chosen_ring(px, box, corners):
    """A chosen round control's mark: the ring round the edge of `box` (a colour swatch's white ring), against the
    page around it (its box's `corners`, outside the circle). What fails, in words, or None: a ring too faint to see
    against the page (under CONTRAST_ICON), or no ring at all."""
    import math
    x0, y0, x1, y1 = box
    side = min(x1 - x0, y1 - y0)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    tally = {}
    for c in corners:
        tally[c] = tally.get(c, 0) + 1
    page = max(tally.items(), key=lambda kv: kv[1])[0]
    seen = {}
    for step in range(0, 360, 6):
        a = math.radians(step)
        for f in (0.42, 0.44, 0.46, 0.48):
            x = int(cx + math.cos(a) * f * side)
            y = int(cy + math.sin(a) * f * side)
            if x0 <= x < x1 and y0 <= y < y1:
                c = px(x, y)
                if contrast_ratio(c, page) >= CONTRAST_UNSEEN:
                    seen[c] = seen.get(c, 0) + 1
    if not seen:
        return None
    # the ring's colour: of the colours clearly unlike the page, the one most often met round the edge; the swatch's
    # own fill (inside the ring) is met less there
    ring = max(seen.items(), key=lambda kv: kv[1])[0]
    r = contrast_ratio(ring, page)
    if r < CONTRAST_ICON - CONTRAST_SLACK:
        return (f"has a chosen ring of {r:.1f}:1 (#{ring[0]:02X}{ring[1]:02X}{ring[2]:02X} on "
                f"#{page[0]:02X}{page[1]:02X}{page[2]:02X}), under {CONTRAST_ICON}:1 for an icon (the contrast rule, "
                f"DES-05)")
    return None


def contrast_problems(root, pixels, hidden=()):
    """What fails the contrast rule on the look `root` drawn as `pixels` (raw_pixels): one line per word. `hidden`
    are boxes Android's own windows cover (the keyboard, the status and navigation bars): words under them aren't
    on show."""
    if pixels is None:
        return []
    w, h, data, head = pixels
    found = []
    # only what the app draws: Android's own title bar, hidden behind the app with the app's name, isn't on show
    parent = {child: up for up in root.iter() for child in up}
    drawn, hosts = [], []
    for n in nodes(root):
        up = parent.get(n)
        own = False
        while up is not None and (up.get("class") or "") != "android.view.View":
            own = own or bool(ANDROID_OWN.search(up.get("class") or ""))
            up = parent.get(up)
        top = up
        while top is not None:
            own = own or bool(ANDROID_OWN.search(top.get("class") or ""))
            top = parent.get(top)
        if up is not None and not own:
            drawn.append(n)
            hosts.append(up)
    # only what's on top: a menu, dialog or sheet is drawn over a backdrop that dims the page, a view as big as the
    # app's window with no words of its own, and what came before it in the look is under it (Plenty Core 0.35.0 round
    # 1: the page's title under Backups' Keep list measured 2.2:1, Notes' rows under its More menu 1.3:1)
    whole = bounds(hosts[0]) if hosts else None
    backdrops = [i for i, n in enumerate(drawn)
                 if i > 0 and (n.get("class") or "") == "android.view.View" and bounds(n) == whole
                 and not any(label(m) for m in n.iter("node"))]
    if backdrops:
        drawn = drawn[backdrops[-1] + 1:]
    # what's drawn over a box: a button or words drawn after it, not inside it or around it (a row scrolled partly
    # under a panel that comes later)
    later = {}
    for i, n in enumerate(drawn):
        later[id(n)] = [bounds(m) for m in drawn[i + 1:]
                        if bounds(m) and bounds(m) != bounds(n) and (label(m) or m.get("clickable") == "true")
                        and m not in set(n.iter("node")) and n not in set(m.iter("node"))]

    # the page's own top bar is drawn over the list that scrolls under it, though it comes first in the look: a box
    # after the bar's title, reaching from inside the title's band to below it, is partly under the bar (round 2: the
    # mini player's Next, scrolled under Music pieces' bar, measured the bar's own #0B4F6C). A button wholly in the
    # band (the bar's own actions) is still measured.
    page_name = title(root)
    heading = next((m for m in drawn if page_name and label(m) == page_name and bounds(m)), None)
    after_heading = set(drawn[drawn.index(heading) + 1:]) if heading is not None else set()
    band = bounds(heading) if heading is not None else None

    def px(x, y):
        i = head + (y * w + x) * 4
        return data[i], data[i + 1], data[i + 2]

    # the bar's own colour (around its title) and where it ends in each column: the bar reaches below its title (its
    # chips, its curve), and a row scrolled up under it is covered there, not only where the title is (round 8: the
    # Clock keypad's 7, scrolled under the bar's chips with a sliver of its top showing below the curve, measured the
    # bar's #0B4F6C, Screens 52269820550). Only when the bar's colour isn't the page's own
    bar_colour = None
    if band:
        ring = {}
        for x in range(max(band[0], 0), min(band[2], w), 4):
            for y in (max(band[1], 0) + 2, min(band[3], h) - 3):
                c = px(x, y)
                ring[c] = ring.get(c, 0) + 1
        if ring:
            bar_colour = max(ring.items(), key=lambda kv: kv[1])[0]
            page = {}
            for y in range(min(band[3] + (h - band[3]) // 2, h - 1), h, 6):
                for x in range(0, w, 12):
                    c = px(x, y)
                    page[c] = page.get(c, 0) + 1
            if page and max(page.items(), key=lambda kv: kv[1])[0] == bar_colour:
                bar_colour = None
    if band is None or band[1] >= 0.15 * h:
        # a bar whose title is a button (Pay's "Pay. Change", a switcher): the first words on screen are then the page's
        # ("Answers", further down), not the bar's, and a Stepper's round − and + scrolled up under the bar, their bottom edges
        # showing below its curve, were measured against the bar (1.9:1, Plenty Core 0.35.0 round 12). The bar is
        # then found from its first piece, at the top of the screen; what's after it and reaches below it may be
        # under it, and the bar's own buttons (wholly in its band) are measured as ever
        first = next((m for m in drawn if bounds(m) and label(m) and bounds(m)[1] < 0.15 * h), None)
        if first is not None:
            fb = bounds(first)
            ring = {}
            for x in range(max(fb[0], 0), min(fb[2], w), 4):
                for y in (max(fb[1], 0) + 2, min(fb[3], h) - 3):
                    c = px(x, y)
                    ring[c] = ring.get(c, 0) + 1
            colour = max(ring.items(), key=lambda kv: kv[1])[0] if ring else None
            page = {}
            for y in range(min(fb[3] + (h - fb[3]) // 2, h - 1), h, 6):
                for x in range(0, w, 12):
                    c = px(x, y)
                    page[c] = page.get(c, 0) + 1
            if (colour is not None and page and max(page.items(), key=lambda kv: kv[1])[0] != colour
                    and (heading is None or drawn.index(first) < drawn.index(heading))):
                bar_colour, band = colour, fb
                after_heading = {m for m in drawn[drawn.index(first) + 1:] if bounds(m) and bounds(m)[3] > fb[3]}

    def bar_end(x, lo, hi):
        """The last row from `lo` down to `hi` in column `x` still the bar's colour (below `lo`), else None."""
        for y in range(min(hi, h) - 1, max(lo, 0) - 1, -1):
            if px(x, y) == bar_colour:
                return y
        return None

    for n in drawn:
        name = label(n)
        b = bounds(n)
        if not name or not b or n.get("enabled") == "false":
            continue
        if band and n in after_heading and b[1] < band[3] < b[3] and overlaps(b, band):
            continue
        # a slider's or a progress bar's words are its value told to Android, not drawn (round 2: a stopped
        # ProgressBar's "0%" measured its own track)
        if (n.get("class") or "") in ("android.widget.SeekBar", "android.widget.ProgressBar",
                                      "android.widget.ImageView"):
            continue
        if any(overlaps(b, o) for o in hidden) or any(overlaps(b, o) for o in later[id(n)]):
            continue
        x0, y0, x1, y1 = max(b[0], 0), max(b[1], 0), min(b[2], w), min(b[3], h)
        if (x0, y0, x1, y1) != tuple(b):
            # cut off by the screen's edge: only part of it on show
            continue
        if bar_colour is not None and n in after_heading and b[1] < band[3] + (band[3] - band[1]) * 3:
            # under the bar's lower part: what shows below the bar is measured, against what's behind it there; mostly
            # under it, it isn't on show
            cols = (x0 + (x1 - x0) // 4, (x0 + x1) // 2, x1 - 1 - (x1 - x0) // 4)
            ends = [bar_end(x, band[1], y1) for x in cols]
            ends = [e for e in ends if e is not None and e >= y0]
            # its top under the bar (the bar's colour there): a row below the bar with something in the app's colour
            # on it is measured as ever
            if ends and any(px(x, y0 + 1) == bar_colour for x in cols):
                top = max(ends) + 1
                if y1 - top < 0.5 * (y1 - y0):
                    continue
                y0 = top
        if (b[0] <= 0) != (b[2] >= w):
            # at one side of the screen and not the other: Android cut its box to the screen, so the rest is off it,
            # and what's left may be cut again by the row it scrolls in (the next chip in a row that scrolls sideways:
            # 'Weekends', 16 pixels of its edge, read 3.9:1, round 3's self-test; 'No date', cut by its row 32 pixels
            # before the screen's edge, read the black beyond, round 9's small phone at large text)
            continue
        if x1 - x0 < 8 or y1 - y0 < 8 or (x1 - x0) * (y1 - y0) > 0.4 * w * h:
            continue
        side = max(x1 - x0, y1 - y0)
        if (n.get("class") or "") in TAPPABLE and abs((x1 - x0) - (y1 - y0)) < 0.1 * side:
            # a round button (the main action's +): its box's corners show what's under it, not the button (the
            # switch under Add read as Add's icon, 1.6:1, round 9 sideways); measured inside the circle only
            mid_y, mid_x = (y0 + y1) // 2, (x0 + x1) // 2
            corners = {px(x0 + 1, y0 + 1), px(x1 - 2, y0 + 1), px(x0 + 1, y1 - 2), px(x1 - 2, y1 - 2)}
            if px(x0 + 2, mid_y) not in corners and px(mid_x, y0 + 2) not in corners:
                # a circle, not a card with round corners: in from its corners along the diagonal (12% of a side, still
                # outside a circle) is the page under it too
                d = (x1 - x0) * 12 // 100
                circle = px(x0 + d, y0 + d) in corners and px(x1 - 1 - d, y1 - 1 - d) in corners
                if circle and (n.get("checked") == "true" or n.get("selected") == "true"):
                    # a chosen round control (a colour swatch): its mark is the ring round its edge, judged against
                    # the page around it; a faint ring fails
                    ring_fail = chosen_ring(px, (x0, y0, x1, y1), corners)
                    if ring_fail:
                        found.append(f"'{name}' {ring_fail}")
                # what's drawn in its middle (the main action's +): a quarter in from each side, inside the circle
                # and inside a swatch's fill, never its edge or the gap round a chosen swatch (round 10: a chosen
                # swatch's black gap, 15% in, read as an icon on its maroon fill, 1.9:1)
                inset = (x1 - x0) * (25 if circle else 15) // 100
                x0, y0, x1, y1 = x0 + inset, y0 + inset, x1 - inset, y1 - inset
        grid = [[px(x, y) for x in range(x0, x1, 2)] for y in range(y0, y1, 2)]
        counts = {}
        for row in grid:
            for c in row:
                counts[c] = counts.get(c, 0) + 1
        total = sum(counts.values())
        # the background: what's around the words, a ring a little inside the box (a round key's or a pill's
        # corners are outside it); one colour across most of it, or the box has no single background (a row
        # scrolled partly under the top bar, a chip across the bar's edge) and isn't measured
        k = max(2, min(x1 - x0, y1 - y0) // 8)
        ring = ([px(x, y) for x in range(x0 + k, x1 - k, 2) for y in (y0 + k, y1 - 1 - k)]
                + [px(x, y) for y in range(y0 + k, y1 - k, 2) for x in (x0 + k, x1 - 1 - k)])
        if not ring:
            continue
        tally = {}
        for c in ring:
            tally[c] = tally.get(c, 0) + 1
        bg, most = max(tally.items(), key=lambda kv: kv[1])
        if most < 0.7 * len(ring) or counts.get(bg, 0) < 0.35 * total:
            continue
        edge = ([px(x, y) for x in range(x0, x1, 2) for y in (y0, y1 - 1)]
                + [px(x, y) for y in range(y0, y1, 2) for x in (x0, x1 - 1)])
        round_it = {}
        for c in edge:
            round_it[c] = round_it.get(c, 0) + 1
        around = max(round_it.items(), key=lambda kv: kv[1])[0]
        got = words_colour(grid, bg, max(3, total // 400), around)
        if got is None:
            continue
        fg, members = got
        # words never reach the box's edge: a colour that covers much of it is an area (a swatch's ring, the page
        # round a key), not words
        if sum(1 for c in edge if c in members) > 0.2 * len(edge):
            continue
        r = contrast_ratio(fg, bg)
        if r < CONTRAST_UNSEEN:
            continue
        # an icon: a small, square button (Back, ⋮, a place dot); Slint gives every word as the node's description,
        # so its words are its name, not drawn words
        side = max(x1 - x0, y1 - y0)
        icon = ((n.get("class") or "") in TAPPABLE and side <= 220
                and abs((x1 - x0) - (y1 - y0)) < 0.3 * side)
        line = CONTRAST_ICON if icon else CONTRAST_TEXT
        if r < line - CONTRAST_SLACK:
            hexc = "#{:02X}{:02X}{:02X}".format(*fg)
            hexb = "#{:02X}{:02X}{:02X}".format(*bg)
            found.append(f"'{name}' is {r:.1f}:1 ({hexc} on {hexb}), under {line}:1 for "
                         f"{'an icon' if icon else 'words'} (the contrast rule, DES-05)")
    found += words_past_box(drawn, later, hidden, px, w, h)
    return found


def words_past_box(drawn, later, hidden, px, w, h):
    """Words drawn past the bottom of their own box, over what's under it: Android's box is the piece's, not what's
    drawn, so two boxes side by side say nothing of words running out of one into the next (Plenty Core 0.35.0 round
    12, large text: Pay's Weekly "$1,235.00" drawn over Fortnightly's row, and "Each person, weekly $617.50" past the
    card's bottom; the rows stayed one touch high). Read from the pixels: the box's own background along its bottom
    edge, and strokes of the same colour crossing it, in several places, a line inside and two below (one glyph's
    strokes; a border or a filled shape along the edge is one long run, not several short ones). One line per box."""
    out = []
    for n in drawn:
        name, b = label(n), bounds(n)
        if not name or not b or n.get("enabled") == "false":
            continue
        if (n.get("class") or "") in ("android.widget.SeekBar", "android.widget.ProgressBar",
                                      "android.widget.ImageView"):
            continue
        if any(overlaps(b, o) for o in hidden) or any(overlaps(b, o) for o in later[id(n)]):
            continue
        x0, y0, x1, y1 = b
        if x0 < 0 or y0 < 0 or x1 > w or y1 + 4 > h or x1 - x0 < 24 or y1 - y0 < 16 or (x1 - x0) * (y1 - y0) > 0.4 * w * h:
            continue
        counts = {}
        for y in range(y0 + (y1 - y0) // 2, y1, 2):
            for x in range(x0, x1, 2):
                c = px(x, y)
                counts[c] = counts.get(c, 0) + 1
        bg = max(counts.items(), key=lambda kv: kv[1])[0]
        top = {}
        for y in range(y0, y0 + (y1 - y0) // 2, 2):
            for x in range(x0, x1, 2):
                c = px(x, y)
                top[c] = top.get(c, 0) + 1
        if max(top.items(), key=lambda kv: kv[1])[0] != bg:
            # not one background top to bottom: something else is drawn over its lower part (the keyboard, a panel)
            continue
        edge = [px(x, y1 - 1) for x in range(x0 + 4, x1 - 4)]
        if sum(1 for c in edge if c == bg) < 0.5 * len(edge):
            # its own background doesn't reach its bottom edge (a list's edge, a shape, a picture): nothing to read
            continue

        def alike(a, c):
            return all(abs(a[i] - c[i]) < 40 for i in range(3))
        # runs of crossing columns, (first, length); one at either end of the edge is a rounded shape's corner (a
        # pill's, with the page beyond it), not a stroke
        runs, start = [], None
        for i, x in enumerate(range(x0 + 4, x1 - 4)):
            a, c = edge[i], px(x, y1 + 2)
            if (contrast_ratio(a, bg) >= CONTRAST_ICON and contrast_ratio(c, bg) >= CONTRAST_ICON and alike(a, c)
                    and alike(px(x, y1 - 3), a)):
                start = i if start is None else start
            elif start is not None:
                runs.append((start, i - start))
                start = None
        if start is not None:
            runs.append((start, len(edge) - start))
        runs = [(i, n) for i, n in runs if i > 0 and i + n < len(edge)]
        strokes = [n for _, n in runs if n <= 12]
        if len(strokes) >= 2 and len(strokes) == len(runs):
            out.append(f"'{name}': its words run past the bottom of its box, over what's under it ({len(strokes)} "
                       f"strokes cross its edge at y {y1})")
    return out


def windows_over(root):
    """The boxes of Android's own windows over the app's: the keyboard (its window's frame from `dumpsys window`, while
    it's up), the status and navigation bars, and any other window in the look that isn't the app's (a sheet of
    Android's). Words under them aren't the app's to show (Plenty Core 0.35.0 round 1: a note's last line under the
    keyboard measured the keyboard's own #F1F0F7)."""
    whole = extent(root)
    boxes = list(system_bars(whole)) if whole else []
    if keyboard_up():
        text = shell("dumpsys window windows | grep -A30 'Window{.* InputMethod}' | grep -m3 -E 'frame=|mFrame='")
        for a, b, c, d in re.findall(r"(?:mFrame|frame)=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", text)[:1]:
            boxes.append((int(a), int(b), int(c), int(d)))
        if len(boxes) == (len(system_bars(whole)) if whole else 0) and whole:
            # Android didn't say where: the keyboard takes the lower part, as it does on every phone here
            boxes.append((whole[0], whole[1] + (whole[3] - whole[1]) * 55 // 100, whole[2], whole[3]))
    for m in root.iter("node"):
        if m.get("package") not in (None, "", PKG) and bounds(m):
            boxes.append(bounds(m))
    return boxes


def contrast_check(name):
    """The contrast rule on the look just pictured, once per page and variant (the walk's look is kept, so this costs
    one picture of the screen's pixels, not another look)."""
    root = kept_look[0] if kept_look[0] is not None else fresh_dump()
    kept_look[0] = root
    key = (current[0], title(root), tuple(sorted(label(n) for n in nodes(root) if label(n))))
    if key in contrast_seen:
        return
    contrast_seen.add(key)
    for line in contrast_problems(root, screen_pixels(), windows_over(root)):
        said = (current[0], line.split("' is ")[0])
        if said not in contrast_said:
            contrast_said.add(said)
            problem(f"{name}: {line}")


def problem_picture():
    """The screen as it was when a problem was found, as the next picture; on a real phone only while the app is in
    front (never a picture of the phone's other apps). Its file name, or None."""
    if PHONE and not in_front():
        return None
    png = picture()
    if not png:
        return None
    shot_no[0] += 1
    f = f"{shot_no[0]:03d}.png"
    with open(os.path.join(SHOTS, f), "wb") as fh:
        fh.write(png)
    keep_look(f[:-4])
    return f


def keep_look(name, root=None):
    """The look at the screen (Android's tree of what's on it) kept beside the pictures as `name`.xml, so a fault the
    picture can't explain can be read from what the walk saw; on the emulator only (a real phone's tree holds the
    person's own things)."""
    if PHONE:
        return
    try:
        with open(os.path.join(SHOTS, f"{name}.xml"), "wb") as fh:
            fh.write(ET.tostring(root if root is not None else dump()))
    except OSError:
        pass


def write_report():
    """report.md as it stands: written after every problem too, so a run that's cut short still has its list."""
    with open(os.path.join(OUT, "report.md"), "w") as fh:
        fh.write(f"# Screens check: {PKG}\n\n")
        fh.write("## Problems\n\n" + ("\n".join(f"- {p}" for p in problems) or "None.") + "\n")
        fh.write("\n".join(report) + "\n")
    with open(os.path.join(OUT, "layout.txt"), "w") as fh:
        fh.write("".join(f"{ln}\n" for ln in layout_lines))


# crash and app log lines already put in the log and the report (why_gone), so each is said once
gone_said = set()


def why_gone(what):
    """Why the app went away or closed: Android's crash log, ActivityManager's ANR, "has died" and low-memory kill
    lines, and the app's own last 200 log lines, into the walk's log and the report (Plenty Core 0.35.0 round 1: "the
    app went away" 9 times on different rows, with nothing saved to name the cause). Lines said before are left."""
    crash = shell("logcat -d -b crash -t 200")
    am = shell(f"logcat -d -b main,system,events -t 6000 | grep -E 'ANR in {PKG}|{PKG}.*has died|has died.*{PKG}|"
               f"Process {PKG}|lowmemorykiller|lmkd.*kill|am_anr|am_crash|am_proc_died.*{PKG}|Force finishing.*{PKG}'"
               " | tail -60")
    own = shell(f"logcat -d -b main -t 8000 | grep -E ' plenty *:|AndroidRuntime|DEBUG *:|libc *:|{PKG}' | tail -200")
    # the phone itself: how long it has been up, its free memory, the app's process (a restarted emulator, a memory
    # spike or the app gone shows here; empty when adb itself had dropped)
    phone = shell(f"cat /proc/uptime; grep -E 'MemAvailable|SwapFree' /proc/meminfo; pidof {PKG} || echo 'the app: not "
                  "running'")
    parts = [("the phone", [" ".join(phone.split())] if phone.strip() else [])]
    for head, text in (("Android's crash log", crash), ("ActivityManager", am), ("the app's last log lines", own)):
        lines = [ln.rstrip() for ln in text.splitlines() if ln.strip() and ln.strip() not in gone_said]
        for ln in lines:
            gone_said.add(ln.strip())
        parts.append((head, lines))
    print(f"WHY: {what}", flush=True)
    report.append(f"  - why ({what}):")
    for head, lines in parts:
        print(f"WHY: {head}: {len(lines)} new line(s)", flush=True)
        for ln in lines:
            print(f"WHY:   {ln}", flush=True)
        report.append(f"    - {head}: {len(lines)} new line(s)")
        if lines:
            report.append("")
            report.append("      ```")
            report.extend(f"      {ln}" for ln in lines)
            report.append("      ```")


def problem(text):
    """A problem: pictured, printed to the log as "PROBLEM: …" straight away, and kept for the report. The walk
    carries on; the check fails at the end if there was any. The same problem seen again (a button with no words, on
    every look at its page) is kept once."""
    if text in seen_problems:
        return
    seen_problems.add(text)
    f = problem_picture()
    line = f"{text} (picture {f})" if f else f"{text} (no picture: another app was in front)"
    problems.append(line)
    report.append(f"  - PROBLEM: {line}")
    print(f"PROBLEM: {line}", flush=True)
    try:
        write_report()
    except OSError:
        pass


def note(line):
    report.append(f"  - {line}")


def launcher_activity():
    """The app's own launcher activity (package/class), as the home screen opens it."""
    out = shell(f"cmd package resolve-activity --brief -c android.intent.category.LAUNCHER {PKG}")
    lines = [ln.strip() for ln in out.splitlines() if "/" in ln]
    return lines[-1] if lines else None


def answer_not_responding():
    """Android's "… isn't responding" question (Close app · Wait): a problem when it's about the app under test (a
    freeze); for a slow part of Android, not the app, Wait, then a moment (either way the walk then carries on). Back on it closed only the question, and the app wasn't brought back (small phone's Permissions ›
    Camera: "Permission controller isn't responding", Screens 51104722719)."""
    root = dump()
    asked = [m.get("text") for m in root.iter("node") if "isn't responding" in (m.get("text") or "")]
    if not asked:
        return False
    # the app under test itself frozen is a problem, never waved through (speed and freezes are checks of their own,
    # the coordinator, 23 Dec 2026): Android names the frozen app's package in its question's window
    ours = ours_frozen(asked[0])
    if ours:
        problem(f"the app froze: Android asked \"{asked[0]}\" (after {walked[-1] if walked else 'the start'})")
    for m in root.iter("node"):
        if (m.get("text") or "").strip() == "Wait" and bounds(m):
            if not ours:
                # another app's freeze (Android's permission controller): each Wait in the log and the report
                # (Plenty Core 0.35.3), so a run that waited says so
                print(f"WAIT: Android asked \"{asked[0]}\" (not the app under test): Wait", flush=True)
                note(f"(Android asked \"{asked[0]}\", another app: Wait)")
            b = bounds(m)
            shell(f"input tap {(b[0] + b[2]) // 2} {(b[1] + b[3]) // 2}")
            time.sleep(3)
            return True
    return False


def ours_frozen(asked):
    """Whether Android's "isn't responding" question is about the app under test."""
    return PKG in shell("dumpsys window | grep -m3 'Application Not Responding'") or PKG in asked


# how long another app's "isn't responding" is waited out before it's a problem (Plenty Core 0.35.3: Android's
# permission controller hung over the join check's camera question, small-phone+large-text 6/13, Screens 52951039782)
OTHER_FREEZE_MOST = 120


def wait_out_others(most=OTHER_FREEZE_MOST):
    """Android's "isn't responding" about another app (its permission controller), waited out: Wait each time it
    asks, for `most` seconds at most. True once it has gone; False when it's still asking then (a problem: it didn't
    recover), or when the app under test is the one frozen (answer_not_responding's problem)."""
    start = time.monotonic()
    while True:
        asked = [m.get("text") for m in dump().iter("node") if "isn't responding" in (m.get("text") or "")]
        if not asked:
            return True
        if ours_frozen(asked[0]):
            answer_not_responding()
            return False
        if time.monotonic() - start > most:
            problem(f"Android asked \"{asked[0]}\" for {most} s of Wait: it didn't recover (after "
                    f"{walked[-1] if walked else 'the start'})")
            return False
        if not answer_not_responding():
            time.sleep(3)


def bring_back():
    """After a tap opened another app or Android's own screen: Back, and Back again after a moment (Android's own
    dialogs, like the home screen's Pin a shortcut, are sometimes slow to take it), then, if the app still isn't in
    front, the app brought to the front from its launcher activity, the way a person would open it again: the app
    keeps running, so it comes back on the page the walk was on (a walk that ended on the home screen's pin dialog
    failed the release branch's large-text check, 18 Dec 2026). False only when the app can't be brought back."""
    for wait in (1, 2):
        answer_not_responding()
        back()
        time.sleep(wait)
        if in_front():
            turn_again()
            return True
    activity = launcher_activity()
    if activity:
        shell(f"am start -n {activity} >/dev/null 2>&1")
    else:
        shell(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1")
    for _ in range(5):
        time.sleep(1)
        if in_front():
            turn_again()
            return True
    return False


def launch():
    shell(f"am force-stop {PKG}")
    shell(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1")
    time.sleep(4)


def open_settings(mode):
    """The app stopped and opened again, through first open, then its Settings button: twice before giving up (a
    slow start). False when there's no Settings button to tap."""
    for _ in range(2):
        launch()
        first_open(mode)
        settings = [n for name, n in tappables(dump()) if name == "Settings"]
        if settings:
            tap(settings[0])
            return True
    return False


def alike(before, after):
    """The same page, changed: most of its buttons are still there though its first words changed (a note's text
    under a title-less top bar, a pager's place, a tool screen's number). A new page, or a dialog over the page, has few
    of the page's buttons showing (Notes pieces' tools, Weather pieces' places and Tool screen: Pay's answers were each
    walked as pages of their own, Screens 50913129933)."""
    was = dict(tappables(before))
    now = dict(tappables(after))
    had = set(was) - {"Back"}
    has = set(now) - {"Back"}
    if len(had) < 3 or len(had & has) < 0.6 * len(had | has):
        return False
    # a panel over the page (a dialog with its own title) covers rows that were free to tap: that's a new thing to
    # walk, not the page changed
    hidden = [nm for nm in had & has if not covered(before, was[nm]) and covered(after, now[nm])]
    return len(hidden) < 2


def reopen_page(route, page):
    """A page that closed under the walk, opened again from the page it was opened from, when that's the page showing:
    no app restart (restarting and coming the whole way down from Settings each time took the sample's Tool screen:
    Pay past two hours, Screens 50882107316). False when it isn't there or can't be opened again."""
    if not route or not in_front():
        return False
    parent, row = route[-1]
    if title(dump()) != parent:
        return False
    return reopen(parent, row, page) is not None


def recover(mode, route, page):
    """Back on `page` after the walk lost its place there: Back, then the app's launcher activity (bring_back); if
    the app is in front but not on `page`, one Back (a page it opened over this one); then the app stopped and
    opened again, Settings, and each row of `route` ((page, the row that opened the next page) from Settings down)
    found and opened again, as the walk first went. True when back on `page`."""
    if not in_front():
        bring_back()
    if in_front() and title(dump()) == page:
        return True
    if in_front():
        back()
        time.sleep(1)
        if in_front() and title(dump()) == page:
            return True
    if not open_settings(mode):
        return False
    for i, (parent, row) in enumerate(route):
        then = route[i + 1][0] if i + 1 < len(route) else page
        if reopen(parent, row, then) is None:
            return False
    return in_front() and title(dump()) == page


# The check's emulator has no camera (-camera-back none): the shell's QR scanner only says "the Android camera
# encountered a problem" and the walk loses its place (Refuel's Plenty Connect › Scan the QR code; Transfer between
# devices' Scan another device's code, whose scanner stayed in front after two Backs in Talk's Household walk,
# 18 Dec 2026). Pictured on the phone instead.
SKIP_ON_EMULATOR = re.compile(r"^scan (the qr code|another device's code)$", re.I)


def skipped(name):
    return bool(SKIP.search(name) or (PHONE and SKIP_ON_PHONE.search(name))
                or (not PHONE and SKIP_ON_EMULATOR.search(name)))


# the buttons of Plenty Core's own dialogs (words/en.json and core.json) and the apps' common ones: a panel with one
# of them is a dialog, closed without choosing (Transfer › Share's "Protect this file with a password?" wasn't known,
# so the walk pressed Protect it with empty boxes and lost count of its Backs: Clock 0.22.0)
DIALOG_BUTTONS = {"Cancel", "OK", "Done", "Close", "Not now", "It doesn't", "No, leave separate", "No password",
                  "Protect it", "Keep editing", "Keep them off", "Allow screenshots", "Later", "Move later", "Not yet",
                  "No thanks", "Don't allow", "Don't save", "Throw away", "Discard", "Got it"}
# in a dialog that asks for a password, the walk goes on without one (never submits empty boxes)
WITHOUT_PASSWORD = ("No password",)
FIRST_OPEN = ("Let's start", "I agree, carry on", "Start fresh", "Not now", "Sticky note", "Got it", "Done", "OK", "Next")
# a first open's last button named for the app ("Start using Little Joey"), or the plain choice of an app made for a
# server ("Use Find on this phone only")
FIRST_OPEN_LAST = re.compile(r"^Start using |^Use .+ on this phone only$")


def first_open(mode):
    # a slow emulator start: wait (up to 30 seconds) until the app has drawn something to tap, so a first open that
    # isn't on screen yet isn't taken for none (the normal run once found no Settings button for that)
    for _ in range(15):
        if tappables(dump()):
            break
        time.sleep(2)
    def choice(i):
        here = dict(tappables(dump()))
        # the plain choice each time, as the Kotlin check makes
        go = next((here[c] for c in FIRST_OPEN if c in here), None)
        if go is None:
            go = next((v for k, v in here.items() if FIRST_OPEN_LAST.match(k)), None)
        # a first open whose last step is a form (Refuel's Your car, Step 2 of 2): once into first open, its Save
        # finishes it
        if go is None and i > 0 and "Save" in here:
            go = here["Save"]
        return go

    for i in range(10):
        go = choice(i)
        pictured = False
        if go is None and (i > 0 or "Settings" not in dict(tappables(dump()))):
            # at large text the buttons scroll with the words (Plenty Core 0.32.0): picture the top, then look below
            shot(f"{mode}: first open {i + 1}")
            pictured = True
            for _ in range(6):
                before = dump()
                scroll()
                go = choice(i)
                if go is not None or not list_moved(before, dump()):
                    break
        if go is None:
            return
        if not pictured:
            shot(f"{mode}: first open {i + 1}")
        before = signature(dump())
        tap(go)
        if signature(dump()) == before:
            # a slow page (or a tap the scrolling page took for the start of a drag): wait, then once more
            time.sleep(1.5)
            if signature(dump()) == before:
                tap(go)
        if signature(dump()) == before:
            # at large text the buttons scroll with the words, and Android is told of a button still below the
            # page's end (Slint's boxes aren't cut to the page), so the tap landed under it: scroll to the end, then
            # tap it there (the sample's large-text first open never got past its second page)
            # (the words alone may not change on the last swipes, so three are always made)
            for k in range(8):
                still = dump()
                scroll()
                if k >= 2 and not list_moved(still, dump()):
                    break
            go = choice(i)
            if go is not None:
                tap(go)


def pass_first_open(mode, most=60):
    """First open passed for the speed check (tools/screens-timing.sh), which measures nothing here: another app's
    "isn't responding" in front waited out first (wait_out_others, each Wait logged), then up to `most` seconds for the
    app to draw something to tap, then first open, then another app's question waited out again. Round 7's timing
    (Screens 53063699724) found nothing of the sample's on the screen for over a minute, though it drew its frames, and
    gave up. The page's title, or None; False when the app under test froze or another app's question never went."""
    until = time.monotonic() + most
    while True:
        if not wait_out_others():
            return False
        if tappables(dump()) or time.monotonic() > until:
            break
        time.sleep(2)
    first_open(mode)
    if not wait_out_others():
        return False
    return title(dump())


def screen():
    """The screen's width and height in pixels (the phone 1080 by 2424, CI's emulator smaller)."""
    m = re.search(r"(\d+)x(\d+)", shell("wm size").split("Override size:")[-1])
    return (int(m.group(1)), int(m.group(2))) if m else (1080, 2400)


def swipe(up):
    # never with the keyboard up: a swipe over it is glide typing, and words ("By", "To") went into Settings' search,
    # which then showed only its matches (Screens 51034702942, 51055714902, self-test 51077220157)
    if keyboard_up():
        shell("input keyevent KEYCODE_BACK")
        time.sleep(0.8)
    w, h = screen()
    # down from the middle: a swipe from 30% down began on the top bar's search box on the sideways screen (1080
    # high), so the list never moved and every "from the top again" sweep stayed where it was (faster checks 6.3)
    a, b = (int(h * 0.7), int(h * 0.3)) if up else (int(h * 0.5), int(h * 0.9))
    before = last_look[0]
    shell(f"input swipe {w // 2} {a} {w // 2} {b} 250")
    # the swipe began above every list row in sight: it may have begun on the page's own header, which doesn't
    # scroll (from y 320 of 640, large text's Weather pieces' sweep to its top began on the header, which reaches 410,
    # moved nothing, and the page's top counted as reached: Plenty Core 0.35.4, Screens 53170669793). If the page
    # didn't move, once more from between two of those rows, the same length, never on a row: a drag begun on a row
    # can be taken for a tap on it (first open's Read the full privacy policy, below the cards, would open the
    # browser; the first try here began on it and the large-text walk never got past first open, round 2's 4/13)
    rows = drag_rows(before) if before is not None else []
    if rows and a < min(r[1] for r in rows):
        gap = gap_between(rows)
        time.sleep(0.3)
        if gap is not None and not list_moved(before, fresh_dump()):
            length = abs(b - a)
            shell(f"input swipe {w // 2} {gap} {w // 2} {max(0, gap - length) if up else min(h - 1, gap + length)} 250")


def gap_between(rows):
    """The height halfway across the first gap (4 px or more) between two of the row boxes `rows`, top to bottom:
    where a drag is inside the list and on no row. None when no two rows have a gap between them."""
    rs = sorted(rows, key=lambda r: r[1])
    return next(((p[3] + q[1]) // 2 for p, q in zip(rs, rs[1:]) if q[1] - p[3] >= 4), None)


def drag_rows(root):
    """The boxes of the list's rows in sight: as wide as most of the screen, on it, and clear of the page's header at
    their middle (where a drag can begin and the list take it)."""
    d = dict(tappables(root))
    return [b for nm, b in wide_rows(root) if nm in d and on_screen(root, d[nm]) and not under_header(root, d[nm])]


def list_moved(before, after):
    """Whether the page moved between two looks: something with words in a new place, a row with new words, or new
    words anywhere but above the list's rows in sight. Words that change where they are in the page's header don't
    count (Weather pieces' header says how long ago it was updated, so every look differed and a pull that moved
    nothing looked as if it had moved, Plenty Core 0.35.4, Screens 53170669793); lower down they still do (a long
    row's words moving on under a still row). Two looks with no words at all: whether they differ at all."""
    def where(root):
        return sorted(n.get("bounds") or "" for n in nodes(root) if label(n))

    def row_words(root):
        return [nm for nm, _ in tappables(root)]

    def words_low(root):
        rows = drag_rows(root)
        top = min(r[1] for r in rows) if rows else -1
        return [(label(n), n.get("bounds")) for n in nodes(root)
                if label(n) and (bounds(n) or (0, 0, 0, 0))[3] > top]
    if not where(before) and not where(after):
        return signature(before) != signature(after)
    return (where(before) != where(after) or row_words(before) != row_words(after)
            or words_low(before) != words_low(after))


def scroll_to_top():
    # as far up as the page goes (a swipe that changes nothing ends it): 8 swipes were short of the top of the
    # sample's long Settings at large text
    # A swipe from the screen's middle that moves nothing may have begun on a tall top bar: then one inside the
    # list's own box before the top counts as reached (sideways Weather's top bar reaches below the middle, so every
    # sweep from the top stayed where the list was, and Open Alerts, scrolled out by a retry, was never walked: four
    # runs, Screens 51222639234)
    for _ in range(40):
        before = dump()
        swipe(False)
        wait_still(least=0.3)
        if not list_moved(before, dump()):
            scroll_from_higher(up=False)
            if not list_moved(before, dump()):
                return


def scroll():
    swipe(True)
    wait_still(least=0.3)


def pull_down_a_little():
    """The list down a fifth of the screen, slowly, from inside its lower part: a row the page's end left under the
    page's own header (sideways Weather's place, temperature and place dots reach 61% down the screen) comes out from
    under it. A swipe from the middle began on that header and moved nothing."""
    if keyboard_up():
        shell("input keyevent KEYCODE_BACK")
        time.sleep(0.8)
    w, h = screen()
    # in the page's side margin, left of every button and row, never on a control that takes the drag for itself:
    # from the middle, sideways Weather's pull began on the radar's timeline, which took it as a seek, and Play stayed
    # under the header (Screens 52065478333, sideways 5/8)
    root = dump()
    was = layout(root)
    lefts = [b[0] for _, n in tappables(root) for b in [bounds(n)] if b and b[0] > 0]
    x = max(4, min(lefts) // 2) if lefts else w // 2
    shell(f"input swipe {x} {int(h * 0.72)} {x} {int(h * 0.92)} 600")
    time.sleep(0.8)
    if layout(dump()) == was:
        # the margin can be outside the list (small phone at large text: the Back button's half-way mark, 4 px in,
        # left of the list; 12 pulls there moved nothing, and Weather pieces' last three rows stayed under the card,
        # seen, never walked, Plenty Core 0.35.3, Screens 53103994719, 4/13): once more from just inside the list's
        # rows, at their left edge, away from any control in their middle
        rows = [b for _, n in tappables(root) for b in [bounds(n)] if b and (b[2] - b[0]) >= 0.7 * w]
        if rows:
            x2 = min(b[0] for b in rows) + 10
            note(f"(a pull in the margin at x {x} moved nothing: pulled again inside the list at x {x2})")
            shell(f"input swipe {x2} {int(h * 0.72)} {x2} {int(h * 0.92)} 600")
            time.sleep(0.8)


def layout(root):
    """The words on screen and where each is: a list still gliding shows the same words in new places, which
    signature() can't tell from a still one."""
    return [(label(n), n.get("bounds")) for n in nodes(root) if label(n)]


def settle_list(most=8):
    """Until the screen stops moving (two looks alike, words and places, 0.7 s apart), at most `most` tries: a tap on
    a list still gliding only stops it (sideways Backups "did nothing twice" at a shard's start, Screens 51055714902,
    51179027717 and 51239919205: by words alone the gliding list looked still)."""
    was = layout(dump())
    for _ in range(most):
        time.sleep(0.7)
        now = layout(dump())
        if now == was:
            return
        was = now


def wide_rows(root):
    """The list's rows in the look, by their words and boxes: the buttons as wide as most of the screen (a header's
    place dots and Back aren't), wherever they are."""
    whole = extent(root) or (0, 0, 0, 0)
    return [(nm, bounds(m)) for nm, m in tappables(root)
            if bounds(m) and (bounds(m)[2] - bounds(m)[0]) >= 0.7 * (whole[2] - whole[0])]


def clear_of_header(root, n):
    """Whether the whole of row `n` is in sight to be tapped: on the screen, nothing over its middle, and neither its
    top nor its bottom under the page's own header."""
    b = bounds(n)
    return (bool(b) and not covered(root, n)
            and not any(under_header(root, n, at_y) for at_y in (b[1] + 2, b[3] - 2)))


# the steps up a page's end may take for its rows seen and not walked (see step_up), over the whole page
STEP_UPS = 60


def step_up(root):
    """The list pulled down about a third of its height, slowly, from inside it: the drag begins between two of its
    rows in sight (never on the page's header, which doesn't scroll: large text's Weather pieces' header reaches 64%
    down a normal phone, Plenty Core 0.35.4, Screens 53170669793, 4/13), then in the page's side margin, until one
    moves the list. Never on a row: a drag begun on a row can be taken for a tap on it (round 2's self-test: Add the
    widget, Through Do Not Disturb and Open contacts.google.com, each tapped again by a swipe begun on it, took the
    walk to another app 40 times running). True when the list's rows moved; False at the page's top, or with no
    row in sight to begin on. The looks after it are the walk's to read, not this."""
    whole = extent(root)
    rows = [b for nm, b in wide_rows(root) for m in [dict(tappables(root)).get(nm)]
            if m is not None and on_screen(root, m) and not under_header(root, m)]
    if not whole or not rows:
        return False
    if keyboard_up():
        shell("input keyevent KEYCODE_BACK")
        time.sleep(0.8)
    top = min((b[1] + b[3]) // 2 for b in rows)
    bottom = max(min(b[3], whole[3]) for b in rows)
    height = bottom - min(max(b[1], whole[1]) for b in rows)
    to = min(top + max(24, height // 3), bottom)
    was = wide_rows(root)
    lefts = [b[0] for _, n in tappables(root) for b in [bounds(n)] if b and b[0] > 0]
    gap = gap_between(rows)
    starts = ([((whole[0] + whole[2]) // 2, gap, min(gap + max(24, height // 3), whole[3] - 1))] if gap is not None
              else [])
    margin = max(4, min(lefts) // 2) if lefts else 4
    if not any(r[0] <= margin < r[2] and r[1] <= top < r[3] for r in rows):
        starts.append((margin, top, to))
    for x, y0, y1 in starts:
        shell(f"input swipe {x} {y0} {x} {y1} 600")
        time.sleep(0.8)
        settle_list()
        if wide_rows(dump()) != was:
            return True
    return False


def scroll_from_higher(up=True):
    """A scroll inside the page's list, for when one from 70% down the screen moved nothing: that can start on a card
    or bar fixed over the page's lower part (sideways Voice Recorder's player and tabs cover all but the top third,
    Screens 50995218233). Only inside the list's own box: a swipe from 45% to 15% of the screen ended on the top
    bar's search box, which took the focus and the keyboard, and the walk's next swipes typed into it (Screens
    51034702942). No list, no swipe."""
    if keyboard_up():
        shell("input keyevent KEYCODE_BACK")
        time.sleep(0.8)
    root = dump()
    lists = [b for b in (bounds(n) for n in nodes(root) if n.get("scrollable") == "true") if b]
    if not lists:
        return
    x0, y0, x1, y1 = max(lists, key=lambda b: (b[3] - b[1]) * (b[2] - b[0]))
    if y1 - y0 < 120:
        return
    a, b = (y0 + (y1 - y0) * 3 // 4, y0 + (y1 - y0) // 8) if up else (y0 + (y1 - y0) // 8, y0 + (y1 - y0) * 7 // 8)
    was = layout(root)
    shell(f"input swipe {(x0 + x1) // 2} {a} {(x0 + x1) // 2} {b} 250")
    time.sleep(0.8)
    if layout(dump()) == was:
        # the list's middle can be all one piece that keeps a drag to itself (sideways Weather: the square radar
        # picture, taller than the list, and the chart that swipes sideways; every swipe there moved nothing, so the
        # page ended early and never came back to its top, Open Alerts never walked, Screens 51104722719 to
        # 51239919205): once more at the list's own edge, its margin beside the cards
        x = x0 + max(6, (x1 - x0) // 80)
        shell(f"input swipe {x} {a} {x} {b} 250")
        time.sleep(0.8)


def reopen(parent, name, page):
    """Back on `parent` after a tap rightly closed `page` (a form's Save or Cancel): finds `name`, the row or button
    that opened `page`, from the parent's top and opens `page` again. A row whose words changed with the save (a car
    now "Plug-in hybrid" where it was "Petrol") is found by its first words, the thing's name, when only one row has
    them. Gives the words of the row it opened, or None when it can't be found or opens something else."""
    scroll_to_top()
    # as far down as the page goes (a scroll that changes nothing ends it): 12 swipes didn't reach the sample's
    # Mode picker on its long Settings at large text
    missed = 0
    for _ in range(40):
        root = dump()
        if title(root) != parent:
            note(f"(finding {name} again: the page became {title(root)}, not {parent})")
            return None
        here = [(label_, n) for label_, n in tappables(root) if not covered(root, n)]
        found = [(label_, n) for label_, n in here if label_ == name]
        if not found:
            found = [(label_, n) for label_, n in here if label_.startswith(name)]
        if not found and first_words(name):
            same = [(label_, n) for label_, n in here if first_words(label_) == first_words(name)]
            found = same if len(same) == 1 else []
        if found:
            words, row = found[0]
            tap(row)
            if title(dump()) != page:
                time.sleep(1.5)
            if title(dump()) == parent:
                # a tap the page took for stopping its scroll (it was still moving from the swipe): once more, the
                # row found afresh where it came to rest (the sample's Mode picker at small-phone+large-text)
                rest = dump()
                again = dict((label_, n) for label_, n in tappables(rest) if not covered(rest, n)).get(words)
                if again is not None:
                    tap(again)
                    if title(dump()) != page:
                        time.sleep(1.5)
            if title(dump()) == page:
                scroll_to_top()
                return words
            if title(dump()) == parent and missed < 3:
                # the taps landed on something over the row (the Save's message at the bottom of a small screen at
                # large text: the sample's Mode picker): a moment for the message to go, the row moved up, again
                missed += 1
                time.sleep(2)
                scroll()
                continue
            note(f"(finding {name} again: a tap on it opened {title(dump()) or 'nothing'}, not {page})")
            if title(dump()) != parent:
                back()
            return None
        scroll()
        if not list_moved(root, dump()):
            # a swipe the page didn't take (still settling, or a message at the bottom took it): once more before
            # this is the page's end
            time.sleep(1.5)
            scroll()
            if not list_moved(root, dump()):
                note(f"(finding {name} again: not on {parent} from its top to its end)")
                return None
    note(f"(finding {name} again: not found in 40 swipes)")
    return None


def put_back(root, after, name):
    """A switch, tick or choice the walk tapped, put back as it was. A choice of one (Refuel's Petrol · Diesel · LPG ·
    Electric · Plug-in hybrid, Health's Female · Male) doesn't go back with a second tap on it: the one that was on
    before is tapped instead. Otherwise a form's Save kept the walk's last choice and changed the thing's own words
    (the car became a plug-in hybrid, 17 Dec 2026)."""
    was, now = checked(root), checked(after)
    if was == now:
        if signature(after) != signature(root):
            again = dict(tappables(after)).get(name)
            if again is not None:
                tap(again)
        return
    lost = was - now
    if not lost:
        # a switch or tick that turned on: one more tap turns it off
        again = dict(tappables(after)).get(name)
        if again is not None:
            tap(again)
        return
    for _ in range(len(lost)):
        root_ = dump()
        here = dict(tappables(root_))
        go = next((here[w] for w in lost if w in here and w not in checked(root_)), None)
        if go is None:
            break
        tap(go)
    # a switch that only turned off (its words gone from the ones on, nothing else changed) goes on again the same way
    if name in was and name not in checked(dump()):
        again = dict(tappables(dump())).get(name)
        if again is not None:
            tap(again)


def explore(mode, path, depth, done, opener=None, above=(), route=()):
    """Every button on this page, then the ones below the fold, each opened, pictured and closed again. Each is found
    afresh by its words right before it's tapped (the page may have moved since). `opener` is (the page this one was
    opened from, the words of what opened it): when a tap rightly closes this page and goes back there (a form's
    Save), the page is opened again and the walk carries on where it was (Refuel's Your cars, Find's Keep history
    for and Health's About you lost their place there, 17 Dec 2026).
    `above` are the titles of the pages this one was opened from: when Back lands on one of them (a dialog's Back went
    two pages up), this walk ends there and that page's walk carries on, rather than pressing Back again and leaving it
    (the sample's Pick a date ended the whole walk that way, found once 0.32.0 checked walks reach Settings' end).
    `route` is the way here from Settings: (page, the row that opened the next page) for each page above this one.
    When the walk loses its place on this page (the app closed or went away), it's a problem, and the app is brought
    back to this page by that way (recover), the row that lost it skipped, and the walk carries on from the next row
    (Plenty Core 0.33.0: each lost place ended the walk, so a run found one fault at a time)."""
    if keyboard_up():
        # a page that opens with its text box ready to type (Send feedback): the keyboard closed first, since it
        # covers the page's lower half and a tap there lands on its keys (sideways Email it, Screens 50978736821)
        shell("input keyevent KEYCODE_BACK")
        time.sleep(0.8)
    page = title(dump())
    if len(route) > len(deepest[0]) and page:
        deepest[0], deepest[1] = route, page
    last = ["(the page itself)"]
    # the page as last seen here: a page whose title follows what it shows (Weather pieces' title is the place
    # showing: Canberra, Cairns, London) is still this page when most of its rows are, and not a page it opened.
    # Taken for another page, its walk was left early, and Open Alerts below the places was never walked (sideways,
    # Screens 50995218233 and 51034702942). Only the page as it opened counts: a dialog over it, alike to the page
    # as last seen, made Settings' text sizes Settings rows (Screens 51055714902)
    known = [dump()]

    def here_still(r):
        if r is None:
            return False
        if title(r) == page:
            return True
        if title(r) in above:
            return False
        # the page scrolled its own title away: its first words now are words it showed under the title, plain words
        # (not a row's, which a page it opens could take for its title), and a button of its own is still there (To Do's
        # Pick your look at a large text size: its line became the first words and the page was left unwalked,
        # Screens 52220566001)
        words = {label(m) for m in nodes(known[0])
                 if label(m) and m.get("clickable") != "true" and (m.get("class") or "") not in TAPPABLE}
        if (title(r) in words and title(r) != title(known[0])
                and (set(dict(tappables(r))) & set(dict(tappables(known[0])))) - {"Back"}):
            return True
        return alike(known[0], r)

    def lost(what):
        """A problem with the row last tapped here (`what` happened), then back on this page to carry on. False when
        the app can't be brought back here (also a problem): this page's walk ends."""
        where = " › ".join(path + [last[0]])
        problem(f"{mode}: {where}: {what}")
        if "went away" in what or "closed" in what:
            why_gone(f"{mode}: {where}")
        if recovered[0] >= MAX_RECOVERIES:
            problem(f"{mode}: {where}: the walk lost its place {MAX_RECOVERIES} times: not brought back again")
            return False
        recovered[0] += 1
        if recover(mode, route, page):
            note(f"(brought the app back to {page}, {last[0]} skipped: carrying on)")
            print(f"RECOVERED: {mode}: back on {' › '.join(path)}, {last[0]} skipped, carrying on", flush=True)
            return True
        problem(f"{mode}: {where}: the app couldn't be brought back to {' › '.join(path)} to carry on")
        return False

    # scrolls down without finding a new row (15 in a row ends the page); rows tapped since the page was last
    # swept from its top
    scrolls = 0
    deferred = 0
    tapped = 0
    reopened = [0]
    brought_up = set()
    # rows in sight at the page's end that nothing holds back (why_not_tapped), taken once past covered()
    forced = set()
    # slow pulls from inside the list's lower part, at the page's end, for rows seen and not walked (see below)
    slow_pulls = [0]
    # steps up from the page's end for rows seen and not walked (step_up), STEP_UPS at most over the page
    step_ups = [0]
    # rows the page's end left under the page's own header: the list pulled down a little for them, twice at most
    pulled = 0
    # times the keyboard was found up at the page's end and closed (see there)
    kb_closed = 0
    settle_list()
    # (15 scrolls with no new row count as the page's end too, with its last passes: a page that never stops
    # changing, Weather's moving radar, ended at 15 without them, and Open Alerts under the navigation bar was never
    # tried, sideways, four runs; 40 is the hard stop)
    while scrolls < 40:
        if not in_front():
            # the app went away since the last look (it closed a moment after a tap, or Back left it)
            time.sleep(1.5)
            if not in_front():
                if not lost("the app went away (closed, or another app came in front)"):
                    return
                scrolls = deferred = 0
                continue
        root = dump()
        # the bottom bar's tabs aren't rows of this page (an app whose Settings is a tab: Price Tracker's walk took
        # Watching and Archive for Settings rows and left the app); walk_tabs pictures each tab
        bar = {name for name, _ in tabs(root)} & BAR
        if title(root) == page:
            # a bottom bar's tabs aren't the page's rows, the app's own tabs included (To Do's Shopping tab, shown by
            # a switch on the page, was "seen, never walked"): walk_tabs pictures the app's tabs
            tab_names = {name for name, _ in tabs(root)}
            see(mode, path, depth, [name for name, _ in tappables(root) if name not in bar and name not in tab_names])
        todo = [(name, n) for name, n in tappables(root)
                if (page, name) not in done and name not in bar and (name in forced or not covered(root, n))]
        # a row of this page walked already by another way (the same page opened from elsewhere: the sample's Switch
        # to, walked from Mode picker, then opened by Pay's switcher in the same shard, Screens 52036210232) is left
        # with that reason, as a page met again is, never "seen, never walked"
        for name, _ in tappables(root):
            line = f"{mode}: {' › '.join(path + [name])}"
            if (page, name) in done and line in rows_seen and rows_seen[line] is None and line not in rows_walked:
                rows_seen[line] = f"walked on {page} already, by another way"
        # a button that closes what the last tap opened goes last: Notes' Close find was tapped before the find
        # bar's Previous match and Next match, which went with it (Screens 50933567359)
        # and what the last taps brought up on this page comes first (a panel over part of the page, the tablet's
        # Quick settings: the page's rows under it were walked first, then its Close, and its own rows never were,
        # Screens 50978736821)
        todo.sort(key=lambda t: (closes(t[0]), t[0] not in brought_up))
        # a row waiting under the bottom bar comes before the bar's own tabs: scroll it up first (Settings › Recycle
        # bin was never reached, the walk went to the Watching tab instead)
        # (only rows in the screen's lower half: a row cut off at the top was passed by a scroll, and the sweep from
        # the top at the page's end takes it)
        whole = extent(root) or (0, 0, 0, 0)
        waiting = [n for name, n in tappables(root) if (page, name) not in done and name not in bar and covered(root, n)
                   and (bounds(n)[1] + bounds(n)[3]) // 2 > (whole[1] + whole[3]) // 2]
        if todo and waiting and deferred < 20:
            mid = lambda m: (bounds(m)[1] + bounds(m)[3]) // 2
            if mid(todo[0][1]) >= min(mid(m) for m in waiting):
                scroll()
                deferred += 1
                if list_moved(root, dump()):
                    continue
        if not todo:
            scroll()
            scrolls += 1
            if not list_moved(root, dump()):
                scroll_from_higher()
            if not list_moved(root, dump()) or scrolls >= 15:
                if not LENIENT[0]:
                    # the page's end: once more, with rows under Android's own bars counted as on the screen
                    LENIENT[0] = True
                    continue
                LENIENT[0] = False
                # the page's end: a row above may have been passed while the page came back scrolled differently
                # from a page it opened, so once more from the top whenever this sweep tapped something
                if not tapped:
                    # rows in sight, not walked: why each was held back, said with its "seen, never walked" (sideways
                    # Weather's Open Alerts, in sight and never tapped three runs running, Screens 51104722719)
                    # A row nothing holds back is taken once more, past the covered check
                    # a page whose text box takes the focus brings the keyboard up a moment after it opens, after
                    # the walk's first look: the keyboard covered the lower half, the squeezed page laid its text box
                    # over Email it, and the row was held back to the end (sideways Send feedback, Screens
                    # 52194714535). Closed here, and the page looked at again
                    if kb_closed < 3 and in_front() and keyboard_up():
                        kb_closed += 1
                        note("(the keyboard was up at the page's end: closed, and the page looked at again)")
                        shell("input keyevent KEYCODE_BACK")
                        time.sleep(0.8)
                        scrolls = deferred = 0
                        continue
                    end = dump()
                    # rows left under the page's own header at its end (sideways Weather's Through Do Not Disturb and
                    # Add the widget, under the place dots: the walk only scrolls down, so they never came out)
                    under_top = [nm for nm, m in tappables(end)
                                 if (page, nm) not in done and nm not in bar and not skipped(nm)
                                 and on_screen(end, m) and under_header(end, m)]
                    if under_top and pulled < 2:
                        pulled += 1
                        note(f"({', '.join(under_top[:3])} under the page's header at its end: the list pulled down)")
                        pull_down_a_little()
                        settle_list()
                        scrolls = deferred = 0
                        continue
                    again = False
                    for nm, m in tappables(end):
                        if (page, nm) in done or nm in bar or skipped(nm):
                            continue
                        why = why_not_tapped(end, m)
                        if why is None and nm not in forced:
                            forced.add(nm)
                            again = True
                            continue
                        why = why or "nothing held it back, and tapped at the page's end it still wasn't walked"
                        held_back[f"{mode}: {' › '.join(path + [nm])}"] = why
                        print(f"held back: {mode}: {' › '.join(path + [nm])}: {why}", flush=True)
                    if again:
                        continue
                    # rows seen on this page and still not walked: the page's last look kept beside the pictures, to
                    # read why (Weather's Open Alerts, four sideways runs)
                    here = f"{mode}: {' › '.join(path)} › "
                    missing = {ln[len(here):] for ln, w in rows_seen.items()
                               if w is None and ln.startswith(here) and " › " not in ln[len(here):]
                               and ln not in rows_walked}
                    # a row the sweep from the top couldn't bring back (sideways Weather's header reaches 61% down
                    # the screen, so a swipe from the middle moves nothing: Open Alerts, Pick on a map, Rough
                    # location and Through Do Not Disturb, Screens 52036210232, sideways 5/8): slow pulls from inside
                    # the list's lower part, up to 12, then the page is walked again from there
                    found = False
                    while missing and slow_pulls[0] < 12 and not found:
                        pull_down_a_little()
                        slow_pulls[0] += 1
                        found = bool({nm for nm, _ in tappables(dump())} & missing)
                    if found:
                        scrolls = deferred = tapped = 0
                        continue
                    if missing and slow_pulls[0] >= 12:
                        note(f"(the page's end used its 12 slow pulls; still not found: {', '.join(sorted(missing)[:3])})")
                    # then, whatever held them (Weather pieces' last rows beat the walk four rounds running, each time
                    # another way; Plenty Core 0.35.4, Screens 53170669793, large text 4/13: passed under the header
                    # on the way down, and a pull in the margin, outside the list, moved nothing while the header's
                    # words changed, so the pull inside the list never came): up from the page's end a third of the
                    # list at a time, looking after every step, until a row seen and not walked is wholly clear of
                    # the header, to be walked, or the page's top. A row still not walked stays a problem
                    ups = 0
                    while missing and step_ups[0] < STEP_UPS and not found:
                        look_now = dump()
                        clear = [nm for nm, m in tappables(look_now) if nm in missing and clear_of_header(look_now, m)]
                        if clear:
                            note(f"(stepping up from the page's end, {ups} steps: {', '.join(clear[:3])} in sight)")
                            found = True
                            break
                        step_ups[0] += 1
                        ups += 1
                        if not step_up(look_now):
                            note(f"(stepped up {ups} times from the page's end to its top; still not found: "
                                 f"{', '.join(sorted(missing)[:3])})")
                            break
                    if found:
                        scrolls = deferred = tapped = 0
                        continue
                    if any(w is None and ln.startswith(here) and " › " not in ln[len(here):] and ln not in rows_walked
                           for ln, w in rows_seen.items()):
                        name_ = re.sub(r"[^A-Za-z0-9]+", "-", f"{shot_no[0]:03d} end {page}").strip("-")
                        keep_look(name_, end)
                        print(f"(rows of {page} not walked: its last look kept as shots/{name_}.xml)", flush=True)
                    break
                scroll_to_top()
                scrolls = deferred = tapped = 0
            continue
        name, n = todo[0]
        LENIENT[0] = False
        done.add((page, name))
        # a new row found: the count of scrolls without one starts again, whether this shard walks it or not
        # (sideways, three rows to a screen: fifteen scrolls past other shards' rows ended Settings before its last
        # two, round 3's sideways 6/8)
        scrolls = 0
        if skipped(name) or name in ("Back", "Search settings"):
            continue
        if depth == 1 and not shard_owns(name):
            # another shard's row (PLENTY_SCREENS_SHARD): seen, left for that shard
            continue
        last[0] = name
        walked.append(f"{mode}: {' › '.join(path + [name])}")
        rows_walked.add(walked[-1])
        print(f"walk: {walked[-1]}", flush=True)
        if name.startswith(JOIN_ROW):
            # the one join flow opens over the page (Plenty Core 0.33.0): pictured, then closed; join_check walks
            # it on its own (the page under it stays in Android's list, so the walk here would tap through it)
            tap(n)
            tapped += 1
            shot(f"{mode}: {' › '.join(path + [name])}")
            note(f"{name}: opened Join Plenty Connect (walked on its own above), then back")
            back()
            continue
        before = signature(root)
        switch = n.get("checkable") == "true"
        first_look[0] = None
        tap(n)
        # what showed straight after the tap, before the screen settled: new words (a message, "Copied") or a toast,
        # gone by the settled look, count. Nothing else does: places, a highlight, the focus or a switch's mark alone
        # would let a dead row that only flashes pass
        new_words = sorted({label(m) for m in nodes(first_look[0]) if label(m)}
                           - {label(m) for m in nodes(root) if label(m)}) if first_look[0] is not None else []
        responded = toast_seen[0] or bool(new_words)
        tapped += 1
        scrolls = deferred = 0
        if not alive():
            note(f"{name}: the app closed")
            if not lost("the app closed"):
                return
            scrolls = deferred = 0
            continue
        after = dump()
        if signature(after) == before or not in_front() or not title(after):
            # Android's own screens and slow pages take a moment longer (and a page caught mid-change has no title
            # yet: the sample's Plants pieces, "Start the light sensor", was walked as a page of its own, Screens
            # 50842574201)
            time.sleep(1.5)
            after = dump()
        if not in_front() or android_window_over(after):
            note(f"{name}: opened another app or Android's own screen")
            if not bring_back():
                if not lost("opened another app or Android's own screen, and the app couldn't be brought back"):
                    return
                scrolls = deferred = 0
                continue
            # back in the app, maybe still on the app's own screen that was opened (the barcode scanner is the app's
            # own activity, still closing): a moment, then Back once more while the walk's page isn't showing
            for _ in range(2):
                if title(dump()) == page or title(dump()) in above:
                    break
                time.sleep(1.5)
                if title(dump()) not in (page,) + above and in_front():
                    back()
            if not in_front() and not bring_back():
                if not lost("the app couldn't be brought back"):
                    return
                scrolls = deferred = 0
                continue
            if title(dump()) != page:
                # back in the app, but on another page: the page this one came from carries on from there
                note(f"(came back to {title(dump())}, not {page})")
                if title(dump()) in above:
                    # the Back that closed the other app closed this page too (small phone's Open Plenty Maps left
                    # Core 0.33.0 pieces' last six rows unwalked, Screens 50978736821): opened again the way the walk
                    # came, to walk the rest
                    if reopened[0] < 10 and reopen_page(route, page):
                        reopened[0] += 1
                        note(f"(opened {page} again to carry on)")
                        scrolls = deferred = 0
                        continue
                    return
                # back from the other app on a page that isn't on the walk's way here (the app's start): the walk
                # lost its place (below Settings itself, Back is tried first, as at the walk's end)
                if not (settle(mode, page, above, lost) if not above else
                        lost(f"opened another app or Android's own screen, and the app came back on "
                             f"{title(dump()) or 'nothing'}, not {page}")):
                    return
                scrolls = deferred = 0
            else:
                # back on this page from another app or Android's own screen (Weather pieces' Add the widget to the
                # home screen put the home screen's pin question in front: Screens 52916499439, small-phone+large-text
                # 4/13). The page can come back scrolled elsewhere with rows it showed before still waiting (Through Do
                # Not Disturb was seen and never walked), so it's swept again from its top for the rows not walked yet,
                # and its end gets its pulls afresh. A row still not walked fails as before
                note(f"(back on {page} from another app: swept again from its top for the rows not walked yet)")
                scroll_to_top()
                slow_pulls[0] = 0
                step_ups[0] = 0
                pulled = 0
                scrolls = deferred = tapped = 0
            continue
        if android_picker(after):
            # Android's own date or time picker (the sample's Pick a date, Calendar's): pictured, then OK pressed on it
            # and on the one after it (a date, then its time), and what was picked must reach the app (Plenty Core
            # 0.34.7: Talk's Pick a date and time did nothing on the Pixel 3a, UnsatisfiedLinkError, 25 Dec 2026). Its
            # days aren't the app's rows (each was tapped as one, twice, Screens 50882107316)
            shot(f"{mode}: {' › '.join(path + [name])} (Android's own picker)")
            fault = answer_picker(root)
            where = f"{mode}: {' › '.join(path + [name])}"
            if fault is not None:
                problem(f"{where}: {fault}")
            if not alive():
                if not lost("the app closed after Android's picker"):
                    return
            elif android_picker(dump()):
                for _ in range(2):
                    back()
                    time.sleep(1)
                    if not android_picker(dump()):
                        break
            scrolls = deferred = 0
            continue
        now = title(after)
        # the same page, changed, though its first words changed (alike), or a panel over it: since Plenty Core 0.34.7
        # the page under Core's menu and dialog is out of Android's tree (the Standard §6.7b point 12), so the look
        # holds only the panel, with its dialog words and none of the page's rows
        same_page = now == page or alike(root, after) or panel_alone(root, after)
        fresh = set(dict(tappables(after))) - set(dict(tappables(root)))
        if same_page:
            brought_up |= fresh
        if same_page and name not in dict(tappables(after)):
            # the button tapped, still there with a new number in its words (Voice Recorder's "Speed 1.25×" became
            # "Speed 1.5×"): the same button, not a new row to walk
            for f in fresh:
                if shape(f) == shape(name):
                    rows_seen.setdefault(f"{mode}: {' › '.join(path + [f])}", "the button tapped, with its new words")
        if switch and same_page and fresh & DIALOG_BUTTONS:
            # a switch that asks first (the backup password: a dialog with a password box): closed without choosing,
            # as any dialog is, so the switch stays as it was. Taken for a switch switched, it was "put back" by a tap
            # under the dialog, the dialog stayed, and the rows under it "did nothing twice" (the tablet's Back up
            # now, Screens 51412226329)
            shot(f"{mode}: {' › '.join(path + [name])} (over the page)")
            note(f"{name}: opened a dialog")
            back()
            if in_front() and set(dict(tappables(dump()))) & fresh:
                back()
            scrolls = deferred = 0
            continue
        if switch and same_page and signature(after) != before:
            shot(f"{mode}: {' › '.join(path + [name])} (switched)")
            note(f"{name}: switched, then back")
            put_back(root, after, name)
            continue
        if switch and same_page and n.get("checked") is None:
            # a switch whose on or off the walk can't read at all (no checked state given to Android): kept as a
            # finding with that reason, not passed and not a dead button. Any other switch that changes nothing on
            # screen fails like a dead button below (the coordinator, Plenty Core 0.34.1)
            unread_switch.append(f"{mode}: {' › '.join(path + [name])}: a switch whose on or off can't be read")
            note(f"{name}: a switch whose on or off can't be read, nothing changed on screen")
            continue
        if signature(after) == before and responded and in_front():
            # it answered with a message or a toast that went before the screen was still (Copy's 4-second "Copied":
            # sideways, Android shows no clipboard chip, and the settled look came 23 s after the tap; Connect 0.35.4's
            # About › App version, App 51456489703)
            said = ", ".join(f"'{w}'" for w in new_words[:3]) or "a toast"
            note(f"{name}: answered with {said}{' and a toast' if new_words and toast_seen[0] else ''}, gone before "
                 f"the screen was still")
            continue
        if (switch and signature(after) == before and n.get("checked") == "true"
                and (n.get("class") or "") not in ONOFF):
            # a choice that was already the chosen one (Budget's Month, Clock's All): tapping it again rightly changes
            # nothing. An on/off switch (ONOFF) must still change, on or off, or it fails below
            chosen_again.append(f"{mode}: {' › '.join(path + [name])}")
            note(f"{name}: already the chosen one: tapped again, nothing to change")
            continue
        if signature(after) == before and (page, name) not in shard_retried:
            # a row can sit cut off at the list's bottom where Slint still reports its whole box, so the tap lands
            # below the list (CORE-09; Privacy and security did nothing in shard 1 of normal, small phone and large
            # text, and sideways Your data › Transfer between devices, 20 Dec 2026): the list up a third, and the row
            # tapped once more. Since Plenty Core 0.34.1 in every walk, and a row that does nothing twice is a problem
            # (faster checks 6.6: it counts as walked only once it has had its one more try)
            # First, up to 4 s more for Android's own screen that comes late, so it's never blamed on the next row
            late = time.monotonic() + 4
            while time.monotonic() < late and in_front() and not android_window_over(dump()):
                time.sleep(0.5)
            if not in_front() or android_window_over(dump()):
                note(f"{name}: opened another app or Android's own screen (late)")
                if not bring_back() and not lost("opened another app or Android's own screen, and the app couldn't "
                                                 "be brought back"):
                    return
                scrolls = deferred = 0
                continue
            shard_retried.add((page, name))
            done.discard((page, name))
            rows_walked.discard(walked.pop())
            # the list moved toward the screen's middle: up for a row in the lower half (cut off at the list's
            # bottom), down for one in the upper half (scrolled up, the row went under the top bar and its second
            # tap landed there: large text's Warranty pieces, Screens 50978736821)
            b = bounds(n) or (0, 0, 0, 0)
            lower = (b[1] + b[3]) // 2 > screen()[1] // 2
            note(f"({name} did nothing: the list scrolled {'up' if lower else 'down'}, and it's tapped again)")
            # (and a moment for the list to stop: a tap on a list still moving only stops it, sideways Backups did
            # nothing twice at a shard's start, Screens 51055714902)
            if lower:
                was = dump()
                scroll()
                if not list_moved(was, dump()):
                    scroll_from_higher()
            else:
                swipe(False)
                time.sleep(0.8)
            settle_list()
            # the list up a third can take the row out of sight under the page's own header, where it's gone from
            # Android's tree and never comes back by the walk's scrolls down: large text's Weather pieces › Rough
            # location, once was "seen, never walked" twice (Screens 51586217330 and 51636871422; the first time
            # taken for a late permission question). Pulled down a little until it's in sight to be tapped again
            for _ in range(2):
                look = dump()
                here = [m for nm, m in tappables(look) if nm == name]
                if here and on_screen(look, here[0]) and not under_header(look, here[0]):
                    break
                note(f"({name} went out of sight: the list pulled down a little to tap it again)")
                pull_down_a_little()
                settle_list()
            scrolls = deferred = 0
            continue
        if signature(after) == before:
            note(f"{name}: did nothing on screen, twice")
            why = inert(' › '.join(path + [name]))
            if why is not None:
                inert_met.append(f"{mode}: {' › '.join(path + [name])}: inert ({why})")
            else:
                problem(f"{mode}: {' › '.join(path + [name])}: did nothing twice (tapped, then the list moved and "
                        f"tapped again: nothing changed on screen either time; Android's "
                        f"{(n.get('class') or 'node').rsplit('.', 1)[-1]}"
                        f"{', checked' if n.get('checked') == 'true' else ''})")
        elif same_page and len(fresh) > 8:
            # a list to choose from (a region, a language): one picture, then closed without choosing
            shot(f"{mode}: {' › '.join(path + [name])} (a list of {len(fresh)})")
            note(f"{name}: opened a list of {len(fresh)} choices")
            # its choices are pictured, not each chosen (choosing closes the list): left with that reason (the
            # sample's Pick a date's 33 days were "seen, never walked", Screens 50815680960)
            for choice in fresh:
                line = f"{mode}: {' › '.join(path + [choice])}"
                if rows_seen.get(line) is None:
                    rows_seen[line] = f"one of a list of {len(fresh)} choices, pictured once"
            back()
        elif opener is not None and now == opener[0]:
            # the tap closed this page and went back to the one it came from (a form's Save, as it should): pictured
            # there, then this page is opened again and the rest of it walked (what's done stays done)
            shot(f"{mode}: {' › '.join(path + [name])} (back to {now})")
            note(f"{name}: closed {page}, back to {now}")
            words = reopen(opener[0], opener[1], page)
            if words is None:
                # once more, after a moment: a message from the Save may sit over the bottom of the page
                time.sleep(3)
                words = reopen(opener[0], opener[1], page)
            if words is None:
                problem(f"{mode}: {' › '.join(path + [name])}: closed {page}, and it couldn't be opened again "
                        f"from {now} to walk the rest of it")
                return
            # the row's words may have changed with the save: it's still the one walked here, not a new one
            done.add((opener[0], words))
            note(f"(opened {page} again to carry on)")
            continue
        elif not same_page and (mode, now) in opened_from and same_rows(opened_from[(mode, now)][1], after):
            # a page walked already, met again by another way: pictured here, walked there
            first = opened_from[(mode, now)][0]
            shot(f"{mode}: {' › '.join(path + [name])}")
            note(f"{name}: opened {now}, walked already from {first}")
            met_again.append(f"{mode}: {' › '.join(path + [name])}: {now}, walked from {first}")
            back()
        elif not same_page:
            shot(f"{mode}: {' › '.join(path + [name])}")
            note(f"{name}: opened {now}")
            opened_from.setdefault((mode, now), (' › '.join(path + [name]), after))
            if depth == 0 and in_front():
                # Back straight after the page changed, with no tap first (Plenty Core 0.34.4: the window takes Back's
                # focus back on every page change, PlentyWindow.page): it must come back here, not close the app.
                # Then the page is opened again and walked as usual
                back()
                if not in_front():
                    problem(f"{mode}: {' › '.join(path + [name])}: Back straight after {now} opened closed the app")
                    if not lost(f"Back straight after {now} opened closed the app"):
                        return
                    scrolls = deferred = 0
                    continue
                if title(dump()) != page:
                    problem(f"{mode}: {' › '.join(path + [name])}: Back straight after {now} opened went to "
                            f"{title(dump()) or 'a page with no title'}, not {page}")
                again = dict(tappables(dump())).get(name)
                if again is not None and not covered(dump(), again):
                    tap(again)
                if title(dump()) != now and not reopen_page(route + ((page, name),), now):
                    note(f"(couldn't open {now} again after Back: its rows wait for the sweep from the top)")
                    scrolls = deferred = 0
                    continue
            if depth < 3:
                explore(mode, path + [name], depth + 1, done, (page, name), above + (page,), route + ((page, name),))
            # back to this page, unless the page opened already came back here itself (its Save closed it and it
            # couldn't be opened again), or went further up, to a page this one was opened from
            if not here_still(dump() if in_front() else None) and title(dump()) not in above:
                shown = title(dump()) if in_front() else None
                back()
                if shown is not None and not in_front():
                    # Back on a page below this one left the app (after Music pieces' walk, Screens 50933567359):
                    # said as it is, then the walk is brought back as for any lost place
                    problem(f"{mode}: {' › '.join(path + [name])}: Back on {shown} closed the app, not back to {page}")
            if title(dump()) in above:
                note(f"(came back to {title(dump())}, not {page})")
                # this page closed with the one it opened (a pager whose page changes its title, a Back that went
                # two pages up): opened again the way the walk came, to walk the rest of it (Tool screen: Pay and
                # Weather pieces' rows were left unwalked, Screens 50815680960); a row gone when it opens again (the
                # self-test's row that drops out) stays seen, never walked
                if reopened[0] < 10 and reopen_page(route, page):
                    reopened[0] += 1
                    note(f"(opened {page} again to carry on)")
                    scrolls = deferred = 0
                    continue
                return
            # carry on from where the page is now (what's done stays done); a row passed because the page came back
            # scrolled differently is found by the sweep from the top at the page's end. Going back to the top after
            # every page, then down again, took the long Settings past the hour (and counting those scrolls over
            # the whole page stopped the sample's walk at Pick a date)
        else:
            shot(f"{mode}: {' › '.join(path + [name])} (over the page)")
            new = set(dict(tappables(after))) - set(dict(tappables(root)))
            # a panel over the page: one of the dialog words, or two or more new buttons with rows that were free to
            # tap now under them (a message with Undo over one row is not a dialog)
            over = [nm for nm, m in tappables(after) if nm in dict(tappables(root)) and not covered(root, m)
                    and covered(after, m)]
            if new & DIALOG_BUTTONS or (len(new) >= 2 and len(over) >= 2):
                skip = next((w for w in WITHOUT_PASSWORD if w in new), None)
                if skip is not None:
                    note(f"{name}: opened a dialog asking for a password: {skip}")
                    tap(dict(tappables(after))[skip])
                    time.sleep(1.5)
                    if not in_front():
                        note(f"{skip}: opened another app or Android's own screen")
                        if not bring_back():
                            if not lost(f"{skip}: opened another app or Android's own screen, and the app couldn't "
                                        f"be brought back"):
                                return
                            scrolls = deferred = 0
                            continue
                    if set(dict(tappables(dump()))) & new:
                        back()
                else:
                    note(f"{name}: opened a dialog")
                    back()
                    # a dialog whose box takes the focus brings the keyboard up a moment later, and that Back only
                    # closed it: the dialog stayed, and the page's rows under it were tapped (the backup password's
                    # dialog on the tablet: Back up now "did nothing twice", Screens 51386997893)
                    if in_front() and set(dict(tappables(dump()))) & new:
                        back()
            else:
                note(f"{name}: changed the page")
        if in_front() and keyboard_up():
            # a tap opened the keyboard (Notes' Find in note): closed, since it covers the page's lower rows and a
            # tap there lands on its keys (Heading to Checkbox "did nothing", Screens 50947034974)
            shell("input keyevent KEYCODE_BACK")
            time.sleep(0.8)
        here = dump() if in_front() else None
        if here is None or (title(here) != page and not alike(root, here) and not here_still(here)):
            note(f"(came back to {title(dump()) if in_front() else 'another app'}, not {page})")
            if not settle(mode, page, above, lost):
                # the page closed under the walk: opened again the way the walk came, to walk the rest (To Do's Pick
                # your look, Screens 50842574201), as for a page that closed with one it opened
                if reopened[0] < 10 and reopen_page(route, page):
                    reopened[0] += 1
                    note(f"(opened {page} again to carry on)")
                    scrolls = deferred = 0
                    continue
                return
            scrolls = deferred = 0


def settle(mode, page, above, lost):
    """After a row, the walk isn't on `page`, the page it's walking. True to carry on walking it, False to end its walk
    here. The app gone from the front: the walk lost its place (lost: a problem, and the app brought back to `page`).
    On a page this one was opened from, or on another page below Settings: as before, this page's walk ends and the
    page it came from carries on from there. Below Settings itself (nothing above it to carry on): Back, up to four
    times, as the end of the walk does; on Settings again the walk carries on there; otherwise the walk lost its place
    (each of these ended the whole walk before Plenty Core 0.33.0)."""
    if not in_front():
        return lost("the walk lost its place: the app went away (closed, or another app came in front)")
    if above:
        return False
    for _ in range(4):
        if not in_front() or title(dump()) == page:
            break
        was = title(dump())
        back()
        # a Back the emulator hasn't shown yet isn't pressed again at once: up to 6 s for the page to change first (the
        # large-text walk's Backs from Weather pieces went past Settings and out of the app, Plenty Core 0.35.3,
        # Screens 53084433735, picture 075)
        until = time.monotonic() + 6
        while in_front() and title(dump()) == was and time.monotonic() < until:
            time.sleep(1)
    if in_front() and title(dump()) == page:
        note(f"(Back brought the walk to {page} again: carrying on)")
        return True
    return lost(f"the walk lost its place: it was on {title(dump()) if in_front() else 'another app'}, not {page}")


# An app whose first open only joins (Plenty Connect: Join your household, nothing to skip to) is joined first, with a
# join link to a test server: PLENTY_SCREENS_JOIN, opened as the app's own link, then its Join button. Once per run.
JOIN = os.environ.get("PLENTY_SCREENS_JOIN")
joined = [False]


def join_first(mode):
    if not JOIN or joined[0]:
        return
    joined[0] = True
    shell(f"am start -a android.intent.action.VIEW -d '{JOIN}' {PKG} >/dev/null 2>&1")
    for _ in range(15):
        # scrolled to first: on the emulator's 320 × 640 screen Connect's join page is longer than the screen, and a
        # tap where Android said Join was landed on nothing (Connect helper, 21 Dec 2026)
        row = find_named("Join", tries=8)
        if row is not None:
            shot(f"{mode}: joining")
            tap(row)
            time.sleep(4)
            return
        time.sleep(2)
    problem(f"{mode}: the join link didn't show a Join button")


# Join Plenty Connect (Plenty Core 0.33.0, the one join flow): once per run, Settings › Plenty Connect › Join Plenty
# Connect must show Scan the QR code and Paste a join link together (with Join), and Back must leave it. On the
# emulator, Scan must say why the camera first (Not now goes back), and with the camera refused (or none) the page must
# stay, Paste still there, saying so, and Android's scanner error ("Barcode Scanner … the Android camera encountered
# a problem") must never show. The family-signed "Use Plenty Connect?" can't show here (another key): if it does,
# "No, set it up another way" goes on. An app that doesn't sync (no Plenty Connect row) or is joined is passed by.
JOIN_ROW = "Join Plenty Connect"
join_checked = [False]
bulk_checked = [False]
# the deepest page the walk reached, and the way there from Settings, for the Back check (back_out)
deepest = [(), ""]


# how many scrolls a search for a row may take before it gives up short of the page's end: the sample's Settings has
# 57 rows, and sideways one scroll moved about two, so 20 stopped with Swipe a row that holds (row 45) just brought on
# screen and never looked at (Plenty Core 0.35.3, Screens 53015177275 and 53040983420, sideways 9/13, picture 024)
FIND_TRIES = 80


def find_row(start, tries=FIND_TRIES):
    """A row whose words start with `start`, scrolling down for it; None at the page's end. The look after the last
    scroll is looked at too."""
    for _ in range(tries):
        root = dump()
        row = next((n for name, n in tappables(root) if name.startswith(start) and not covered(root, n)), None)
        if row is not None:
            return row
        moved = scroll_moved_patient(root)
        after = dump()
        if not moved:
            # the page's end: a last short scroll keeps the same words but can bring a cut-off last row wholly on
            # screen (wide large text's "Core 0.34.8 pieces", Screens 51886662565), so it gets one more look
            return next((n for name, n in tappables(after) if name.startswith(start) and not covered(after, n)), None)
    root = dump()
    return next((n for name, n in tappables(root) if name.startswith(start) and not covered(root, n)), None)


def find_named(name, tries=FIND_TRIES):
    """The button or row called exactly `name`, scrolling down for it till it's wholly on screen; None at the page's
    end."""
    for _ in range(tries):
        root = dump()
        row = next((n for label_, n in tappables(root) if label_ == name and not covered(root, n)), None)
        if row is not None:
            return row
        moved = scroll_moved_patient(root)
        after = dump()
        if not moved:
            # the page's end, with one more look (find_row)
            return next((n for label_, n in tappables(after) if label_ == name and not covered(after, n)), None)
    root = dump()
    return next((n for label_, n in tappables(root) if label_ == name and not covered(root, n)), None)


def on_page(here, name):
    """Whether the page shows `name`: in `here` (what's on screen), or further down (scrolled to, then back to the
    top, so the page is as it was)."""
    if name in here:
        return True
    found = find_named(name) is not None
    scroll_to_top()
    return found


def scanner_error(root):
    words = " ".join(label(n) for n in root.iter("node"))
    return re.search(r"encountered a problem|Barcode Scanner|restart the device", words)


def join_camera(mode, where):
    """Scan the QR code on the emulator: the camera's why first, then the camera refused (or none) said plainly."""
    tap(where["Scan the QR code"])
    here = dict(tappables(dump()))
    if ("Continue" not in here or "Not now" not in here) and "Scan the QR code" in here:
        # nothing changed: a tap the page took while still settling in (sideways, round 1 and round 2's shard 8, the
        # page as it was before the tap): once more, as the walk does for any row, so a dead button still fails
        time.sleep(1.5)
        tap(here["Scan the QR code"])
        here = dict(tappables(dump()))
    if "Continue" not in here or "Not now" not in here:
        problem(f"{mode}: Join Plenty Connect › Scan the QR code didn't say why the camera first (Continue, Not now)")
        return
    shot(f"{mode}: Join Plenty Connect › why the camera")
    tap(here["Not now"])
    here = dict(tappables(dump()))
    if "Scan the QR code" not in here or "Paste" not in here:
        problem(f"{mode}: Join Plenty Connect › Not now didn't go back to Scan and Paste")
        return
    tap(here["Scan the QR code"])
    here = dict(tappables(dump()))
    if "Continue" not in here:
        problem(f"{mode}: Join Plenty Connect › Scan the QR code didn't ask again")
        return
    tap(here["Continue"])
    said = False
    denied = 0
    tries = 0
    while tries < 12:
        time.sleep(1.5)
        root = dump()
        if scanner_error(root):
            shot(f"{mode}: Join Plenty Connect, the scanner's error")
            problem(f"{mode}: Join Plenty Connect › Scan the QR code showed Android's scanner error")
            shell("input keyevent KEYCODE_BACK")
            return
        # Android's own permission app hung (normal 2/6, Screens 51867704996, picture 015: "Permission controller
        # isn't responding" after Don't allow took no tap): waited out for up to OTHER_FREEZE_MOST seconds without
        # using up the tries for the app's answer (small-phone+large-text 6/13, Screens 52951039782: eight Waits
        # took all twelve tries), the app brought back if it went behind; still asking then is a problem. The app
        # itself frozen is a problem as everywhere; the app must still say the camera was refused below
        if answer_not_responding():
            if not wait_out_others():
                return
            if not in_front():
                bring_back()
            continue
        tries += 1
        # Android's own question: refused, as a person who says no
        deny = next((n for n in root.iter("node") if re.match(r"^(Don.t allow|Deny)$", label(n), re.I)), None)
        if deny is not None:
            # Android's question that won't take the tap (normal 2/6, Screens 51867704996: Don't allow tapped 8
            # times and the question still up, its window ignoring the taps): after 3 taps, Back answers it the same
            # way (refused); the app must still say so below
            denied += 1
            if denied <= 3:
                note("(Android asked for the camera: Don't allow)")
                tap(deny)
            else:
                note("(Android's camera question took no tap: Back, which refuses it)")
                shell("input keyevent KEYCODE_BACK")
            continue
        if any("zxing" in (n.get("resource-id") or "") for n in nodes(root)):
            # this emulator has a camera and it was allowed: the scanner itself opened; back out of it
            note("(the scanner opened: this emulator has a camera)")
            shell("input keyevent KEYCODE_BACK")
            time.sleep(1.5)
            return
        texts = [label(n) for n in nodes(root)]
        if any(re.search(r"camera wasn.t allowed|no camera", t, re.I) for t in texts):
            said = True
            break
    root = dump()
    here = dict(tappables(root))
    shot(f"{mode}: Join Plenty Connect, the camera refused or none")
    if not said:
        problem(f"{mode}: Join Plenty Connect › Scan the QR code with the camera refused (or none) didn't say so")
    if not on_page(here, "Paste") or not on_page(here, "Join"):
        problem(f"{mode}: Join Plenty Connect › with the camera refused (or none), Paste and Join weren't there")


def joined_page():
    """Settings › Plenty Connect of a joined app: Sync now, Leave … or Disconnect … (Standard §8.3: only a joined app
    has them) anywhere on the page, looked for screen by screen from its top. Only the screen the search for Join had
    scrolled to was looked at, and sideways (a page taller than the screen, and a swipe that flings past rows) Plenty
    Connect's own app, always joined there, was said to have no Join Plenty Connect (App runs 50740538431,
    50804253054)."""
    def signs(root):
        return any(name == "Sync now" or name.startswith(("Leave ", "Disconnect ")) for name, _ in tappables(root))
    if signs(dump()):
        return True
    scroll_to_top()
    for _ in range(20):
        root = dump()
        if signs(root):
            return True
        if not scroll_moved(root):
            return signs(dump())
    return False


def join_check(mode):
    if JOIN or join_checked[0]:
        return
    join_checked[0] = True
    launch()
    first_open(mode)
    settings = [n for name, n in tappables(dump()) if name == "Settings"]
    if not settings:
        return
    tap(settings[0])
    connect = find_row("Plenty Connect")
    if connect is None:
        note("(no Plenty Connect in Settings: Join Plenty Connect not checked)")
        return
    tap(connect)
    row = find_row(JOIN_ROW)
    if row is None:
        if joined_page():
            note("(joined already: Join Plenty Connect not checked)")
        else:
            problem(f"{mode}: Settings › Plenty Connect has no {JOIN_ROW} (Plenty Core 0.33.0's one join flow)")
        return
    tap(row)
    here = dict(tappables(dump()))
    if "No, set it up another way" in here:
        shot(f"{mode}: Join Plenty Connect › Use Plenty Connect?")
        tap(here["No, set it up another way"])
        here = dict(tappables(dump()))
    shot(f"{mode}: Join Plenty Connect")
    missing = [w for w in ("Scan the QR code", "Paste", "Join") if not on_page(here, w)]
    here = dict(tappables(dump()))
    if missing:
        problem(f"{mode}: Join Plenty Connect hasn't {', '.join(missing)} (Scan and Paste go together)")
    elif not PHONE:
        join_camera(mode, here)
    # Back leaves it, to Settings › Plenty Connect
    back()
    root = dump()
    if "Paste" in dict(tappables(root)) or not alive():
        problem(f"{mode}: Back didn't leave Join Plenty Connect")
    elif scanner_error(root):
        problem(f"{mode}: Android's scanner error showed after Join Plenty Connect")
    else:
        report.append(f"  - Join Plenty Connect: Scan and Paste together; backed out to {title(root)}")


# the sample's bulk delete (Plenty Core 0.34.7; Talk closed deleting 2,500 selected contacts, Declan 25 Dec 2026)
BULK_ROW = "Delete 3,000 made-up rows"


def bulk_check(mode):
    """In the sample, Settings › Delete 3,000 made-up rows: the app stays (no crash, no "isn't responding"), its log
    counts up ("bulk: deleting 1,200 of 3,000") and ends "bulk: 3,000 deleted". Once a walk, in its last shard (the
    first already holds the tabs, the held rows, the keyboard and the join: round 3's first shards ran 35 minutes
    longer than the rest, and one ran out of time). Read from the app's log by the clock, not from the screen: the
    message is gone in a few seconds, and on a slow emulator each look takes longer than that (round 3 saw no count in
    any variant, while the Pixel 3a showed "3,000 deleted" in 3 seconds)."""
    if not PKG.startswith("org.plentysoftware.sample") or SHARD_K != special_shard("bulk") or bulk_checked[0]:
        return
    bulk_checked[0] = True
    if not open_settings(mode):
        return
    row = find_row(BULK_ROW)
    if row is None:
        problem(f"{mode}: Settings has no {BULK_ROW} (Plenty Core 0.34.7's bulk delete check)")
        return
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    tap(row)
    counted, until = [], time.monotonic() + 30
    while time.monotonic() < until:
        time.sleep(1)
        if not alive():
            problem(f"{mode}: {BULK_ROW}: the app closed while it deleted")
            why_gone(f"{mode}: {BULK_ROW}")
            return
        if answer_not_responding():
            problem(f"{mode}: {BULK_ROW}: Android said the app wasn't responding while it deleted")
            return
        log = shell(f"logcat -d -b main -t '{since}' | grep -o 'bulk: .*'") if since else ""
        lines = [ln.strip() for ln in log.splitlines() if ln.strip()]
        counted = [ln for ln in lines if ln.startswith("bulk: deleting ")]
        if any(ln.startswith("bulk: 3,000 deleted") for ln in lines):
            report.append(f"  - {BULK_ROW}: {len(counted)} counts on the way, then 3,000 deleted, the app still open")
            return
    problem(f"{mode}: {BULK_ROW} never said \"3,000 deleted\" within 30 seconds ({len(counted)} counts seen)")


# Plenty Core 0.35.3: a swipe row around a row that holds (Talk's conversation list on the Pixel 6a: the row's own
# TouchArea took the press at once, so Slint's swipe handler was never asked about the moves after it; a fast swipe
# opened the row, a slow one held it, and the row never moved). In the sample, Settings › Swipe a row that holds
# (samples/plenty-sample/src/core0353.rs): a swipe left, fast and slow, must move the row and show its Delete, and
# neither open nor hold it
SWIPE_ROW = "Swipe a row that holds"
SWIPE_PERSON = "Sam Lee"
swipe_checked = [False]


def swipe_check(mode):
    """In the sample, Settings › Swipe a row that holds (Plenty Core 0.35.3): a swipe left with `input swipe`, fast
    (150 ms) and slow (700 ms, past the 550 ms hold), moves the row and shows its Delete, without opening or holding
    it; a tap on the row then closes it again. Once a walk, in its own shard (special_shard)."""
    if not PKG.startswith("org.plentysoftware.sample") or SHARD_K != special_shard("swipe") or swipe_checked[0]:
        return
    swipe_checked[0] = True
    if not open_settings(mode):
        return
    row = find_row(SWIPE_ROW)
    if row is None:
        problem(f"{mode}: Settings has no {SWIPE_ROW} (Plenty Core 0.35.3's swipe check)")
        return
    tap(row)
    for speed, ms in (("fast", 150), ("slow", 700)):
        root = wait_still()
        person = next((n for name, n in tappables(root) if name.startswith(SWIPE_PERSON)), None)
        if person is None:
            problem(f"{mode}: {SWIPE_ROW} shows no {SWIPE_PERSON} row to swipe")
            return
        b = bounds(person)
        y, across = (b[1] + b[3]) // 2, b[2] - b[0]
        shell(f"input swipe {b[0] + across * 85 // 100} {y} {b[0] + across * 30 // 100} {y} {ms}")
        after = wait_still(least=0.8)
        moved = next((n for name, n in tappables(after) if name.startswith(SWIPE_PERSON)), None)
        shown = any(name == "Delete" for name, _ in tappables(after))
        said = [label(n) for n in nodes(after)]
        opened = any(t.startswith(f"Opened {SWIPE_PERSON}") for t in said)
        held = any(t.startswith(f"Held {SWIPE_PERSON}") for t in said)
        nb = bounds(moved) if moved is not None else None
        shift = max(abs(nb[0] - b[0]), abs(nb[2] - b[2])) if nb and b else 0
        if moved is None or opened or held or not shown or shift < 20:
            what = ("opened the row" if opened else "held the row" if held else
                    "left the row where it was" if shift < 20 else "showed no Delete")
            problem(f"{mode}: {SWIPE_ROW}: a {speed} swipe left {what} (a swipe row around a row that holds must "
                    f"move and show its action, Plenty Core 0.35.3)")
            shot(f"{mode}: {SWIPE_ROW}, {speed} swipe")
            return
        report.append(f"  - {SWIPE_ROW}: a {speed} swipe left moved the row {shift} px and showed Delete")
        # a tap on the open row closes it, without opening it
        shell(f"input tap {b[0] + across * 15 // 100} {y}")


# Plenty Core 0.35.5: Settings › Set-up, rerun, left by Android's Back from any step, as by the top bar's arrow (as
# Plenty Connect 0.36.7): the rerun changes nothing, so leaving is right; the foot's Back button still steps back
RERUN_ROW = "Set-up, rerun"
rerun_checked = [False]


def step_said(root):
    """The rerun's "Step N of M" words on the screen, or None."""
    return next((t for t in (label(n) for n in nodes(root)) if t.startswith("Step ") and " of " in t), None)


def tap_lowest(name):
    """Taps the lowest button with these words (the rerun's foot Back, under the top bar's own Back: tappables keeps
    one of each name, the first, which was the top bar's on a small screen, round 2 of 0.35.5); False when none."""
    found = [n for n in nodes(dump()) if label(n) == name and bounds(n)
             and (n.get("clickable") == "true" or (n.get("class") or "") in TAPPABLE)]
    if not found:
        return False
    tap(max(found, key=lambda n: bounds(n)[1]))
    time.sleep(1)
    return True


def rerun_back_check(mode):
    """In the sample, Settings › Set-up, rerun (Plenty Core 0.35.5): Next twice reaches step 3; the foot's Back goes
    to step 2, Next to step 3 again; then Android's Back leaves the rerun for Settings at once (its row in sight, no
    step words). Once a walk, in its own shard (special_shard)."""
    if not PKG.startswith("org.plentysoftware.sample") or SHARD_K != special_shard("rerun back") or rerun_checked[0]:
        return
    rerun_checked[0] = True
    if not open_settings(mode):
        return
    row = find_row(RERUN_ROW)
    if row is None:
        problem(f"{mode}: Settings has no {RERUN_ROW} (Plenty Core 0.35.5's rerun Back check)")
        return
    tap(row)
    wait_still()
    for _ in range(2):
        if not tap_lowest("Next"):
            problem(f"{mode}: {RERUN_ROW} has no Next at its foot")
            return
        wait_still()
    said = step_said(dump())
    if not (said or "").startswith("Step 3 of"):
        problem(f"{mode}: {RERUN_ROW}: Next twice showed {said!r}, not step 3")
        shot(f"{mode}: {RERUN_ROW}, after Next twice")
        return
    if not tap_lowest("Back"):
        problem(f"{mode}: {RERUN_ROW} has no Back at its foot")
        return
    said = step_said(wait_still())
    if not (said or "").startswith("Step 2 of"):
        problem(f"{mode}: {RERUN_ROW}: the foot's Back on step 3 showed {said!r}, not step 2")
        shot(f"{mode}: {RERUN_ROW}, the foot's Back")
        return
    tap_lowest("Next")
    said = step_said(wait_still())
    if not (said or "").startswith("Step 3 of"):
        problem(f"{mode}: {RERUN_ROW}: Next from step 2 showed {said!r}, not step 3")
        return
    shell("input keyevent KEYCODE_BACK")
    after = wait_still(least=0.8)
    left = step_said(after)
    back_in_settings = any(name.startswith(RERUN_ROW) for name, _ in tappables(after))
    if left is not None or not back_in_settings:
        problem(f"{mode}: {RERUN_ROW}: Android's Back on step 3 "
                + (f"stayed in the rerun ({left})" if left else "didn't come back to Settings")
                + " (it leaves the rerun from any step, Plenty Core 0.35.5)")
        shot(f"{mode}: {RERUN_ROW}, Android's Back on step 3")
        return
    report.append(f"  - {RERUN_ROW}: the foot's Back stepped back a step; Android's Back on step 3 came back to Settings")


# Plenty Core 0.34.8's new look, checked in the sample: one width for every dialog and menu, the share menu's roomy
# rows, the QR code's logo, and the screenshot notice's three choices with Allow screenshot once
NOTICE_ROW = "The screenshot notice"
SHARE_ROW = "Share a contact"
TWICE_ROW = "The screenshot notice, twice"
LOOK_ROW = "Core 0.34.8 pieces"
LOCK_ROW = "The app lock"
RELOCK_ROW = "Lock again after 2 seconds"
NOTICE_LOCK_ROW = "A reminder while locked"
# the made-up reminder's words (samples/plenty-sample/src/core0347.rs, LOCKED_NOTICE)
LOCKED_NOTICE = "Sample reminder: water the fern"
# App lock's titles (Core's "Enter PIN"; the sample's own pad said "Enter your PIN" before Plenty Core 0.34.9)
LOCK_TITLES = ("Enter PIN", "Enter your PIN")
LOCK_KEYS = ("1", "2", "3", "4", "5", "6", "7", "8", "9", "Delete", "0", "OK")
# what only App lock's set-up has (Cancel, and the chips to choose how it opens), never the lock over the app
LOCK_SET_UP = {"Cancel", "Pattern", "Fingerprint"}
NOTICE_CHOICES = ("Keep screenshots blocked", "Allow screenshot once", "Turn screenshots on")
look_checked = [False]


def dp_scale():
    """The screen's pixels per dp, from Android's density (the override when there is one)."""
    m = re.search(r"(\d+)", shell("wm density").split("Override density:")[-1])
    return int(m.group(1)) / 160 if m else 2.625


def one_width(mode, what, box, root, inside=0):
    """Whether a dialog's or menu's piece `box` is the one width (Plenty Core 0.34.8; Declan's feedback 1 and 15):
    the screen less 24 dp each side, at most 400 dp, less `inside` dp of its own padding, centred."""
    ext, dp = extent(root), dp_scale()
    if not ext or not box:
        return
    screen = (ext[2] - ext[0]) / dp
    want = min(screen - 48, 400) - inside
    got = (box[2] - box[0]) / dp
    middle = ((box[0] + box[2]) / 2 - (ext[0] + ext[2]) / 2) / dp
    if abs(got - want) > 4 or abs(middle) > 4:
        problem(f"{mode}: {what} is {got:.0f} dp wide, {middle:+.0f} dp from the middle; every dialog and menu is "
                f"{want + inside:.0f} dp on this {screen:.0f} dp screen, centred (Plenty Core 0.34.8)")
    else:
        report.append(f"  - {what}: {got:.0f} dp wide, centred (the one width)")


def look_check(mode):
    """In the sample, Settings › Sample checks (Plenty Core 0.34.8): Share a contact opens the share menu one width
    wide with rows at least 72 dp high (Declan's feedback 3) and Share with a QR code shows the code with the
    sample's logo in it (feedback 4); The screenshot notice shows Keep screenshots blocked, Allow screenshot once and
    Turn screenshots on, one width, and Allow screenshot once closes it and saves a screenshot (feedback 2: the
    sample's log says "screenshot once: saved"). Once a walk, in its last shard, as the bulk delete."""
    if not PKG.startswith("org.plentysoftware.sample") or SHARD_K != special_shard("look") or look_checked[0]:
        return
    look_checked[0] = True
    if not open_settings(mode):
        return
    row = find_row(SHARE_ROW)
    if row is None:
        problem(f"{mode}: Settings has no {SHARE_ROW} (Plenty Core 0.34.8's share menu check)")
    else:
        tap(row)
        time.sleep(1)
        root = dump()
        qr = next((n for name, n in tappables(root) if name.startswith("Share with a QR code")), None)
        if qr is None:
            problem(f"{mode}: {SHARE_ROW} opened no share menu with Share with a QR code")
        else:
            box, dp = bounds(qr), dp_scale()
            high = (box[3] - box[1]) / dp if box else 0
            if high < 70:
                problem(f"{mode}: the share menu's rows are {high:.0f} dp high; they're 72 (Declan's feedback 3)")
            else:
                report.append(f"  - the share menu's rows: {high:.0f} dp high")
            cancel = next((n for name, n in tappables(root) if name == "Cancel"), None)
            if box:
                width = (box[2] - box[0]) / dp
                ext = extent(root)
                most = min((ext[2] - ext[0]) / dp - 48, 400) if ext else width
                if width > most + 2 or width < most - 32:
                    problem(f"{mode}: the share menu's rows are {width:.0f} dp wide in a {most:.0f} dp menu")
            if cancel is None:
                problem(f"{mode}: the share menu has no Cancel")
            tap(qr)
            time.sleep(1.5)
            root = dump()
            logo = [label(n) for n in root.iter("node") if n.get("package") == PKG and "Plenty Sample logo" in label(n)]
            if not logo:
                problem(f"{mode}: the QR code has no logo (it carries the sharing app's: Declan's feedback 4)")
            else:
                report.append("  - the QR code: the sample's logo in it")
            back()
            time.sleep(1)
    if not open_settings(mode):
        return
    row = find_row(NOTICE_ROW)
    if row is None:
        problem(f"{mode}: Settings has no {NOTICE_ROW} (Plenty Core 0.34.8's screenshot notice check)")
        return
    tap(row)
    time.sleep(1)
    root = dump()
    found = {name: n for name, n in tappables(root) if name in NOTICE_CHOICES}
    missing = [c for c in NOTICE_CHOICES if c not in found]
    if missing:
        problem(f"{mode}: the screenshot notice has no {', '.join(missing)} (three choices: Declan's feedback 2)")
        back()
        return
    # stacked, full width inside the dialog's 24 dp sides
    one_width(mode, "the screenshot notice", bounds(found["Allow screenshot once"]), root, inside=48)
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    tap(found["Allow screenshot once"])
    said, until = "", time.monotonic() + 20
    while time.monotonic() < until:
        time.sleep(1)
        log = shell(f"logcat -d -b main -t '{since}' | grep -o 'screenshot once: .*'") if since else ""
        lines = [ln.strip() for ln in log.splitlines() if ln.strip()]
        if lines:
            said = lines[-1]
            break
    still = [name for name, _ in tappables(dump()) if name in NOTICE_CHOICES]
    if still:
        problem(f"{mode}: Allow screenshot once left the notice open")
    if said == "screenshot once: saved":
        report.append("  - Allow screenshot once: the notice closed and the screenshot was saved")
    else:
        problem(f"{mode}: Allow screenshot once: {said or 'nothing said within 20 seconds'} (it takes the screenshot "
                f"by itself: Declan's feedback 2)")
    # a second screenshot while the notice is open (Plenty Core 0.34.8, found in the Plenty Connect app's round): the
    # first notice is answered as the second opens, and must keep screenshots blocked, never turn them on
    if not open_settings(mode):
        return
    row = find_row(TWICE_ROW)
    if row is None:
        problem(f"{mode}: Settings has no {TWICE_ROW} (Plenty Core 0.34.8's replaced notice check)")
        return
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    tap(row)
    time.sleep(1.5)
    log = shell(f"logcat -d -b main -t '{since}' | grep -o 'screenshot twice: .*'") if since else ""
    lines = [ln.strip() for ln in log.splitlines() if ln.strip()]
    if any(name in NOTICE_CHOICES for name, _ in tappables(dump())):
        back()
    if lines and lines[-1] == "screenshot twice: kept blocked":
        report.append("  - the screenshot notice opened over itself: the first kept screenshots blocked")
    else:
        problem(f"{mode}: the screenshot notice opened over itself answered the first "
                f"{lines[-1] if lines else 'with nothing'}; it must keep screenshots blocked (Plenty Core 0.34.8)")
    lock_check(mode)


def lock_words(root):
    """The words App lock's own page shows (its keys, title and digit line), which aren't from under it."""
    return set(LOCK_KEYS) | set(LOCK_TITLES) | {"Pattern", "PIN", "Fingerprint", "Cancel", "No digits entered"}


def under_lock_leak(mode, under, root, where):
    """Plenty Core 0.34.9 (Talk's Pixel 3a check, 26 Dec 2026: contact names and call rows were in the accessibility
    tree behind the PIN pad): with App lock up, none of the words of the page under it may be in Android's tree. Gives
    whether nothing leaked."""
    own = lock_words(root)
    seen = {label(n) for n in app_nodes(root)} - own
    leaked = sorted(w for w in seen & under if w and not w.endswith("digits entered"))
    if leaked:
        where_seen = [f"{n.get('class') or '?'} {n.get('bounds') or ''}" for n in app_nodes(root) if label(n) in leaked]
        problem(f"{mode}: {where}, App lock is up but the page under it is still in Android's accessibility tree "
                f"({', '.join(repr(w) for w in leaked[:6])}; {', '.join(where_seen[:3])}): nothing under the lock may "
                f"be read (Plenty Core 0.34.9)")
        return False
    return True


def app_nodes(root):
    """The nodes the app draws itself: everything inside the view that holds App lock's title (the app's own drawing,
    where the page under it would be). Android's own title bar beside it, with the app's name ('Plenty sample', drawn
    by Android and hidden behind the app), isn't the page under the lock: Plenty Core 0.34.9's Screens took it for one
    twice. All the app's nodes when there's no lock title."""
    parent = {child: up for up in root.iter() for child in up}
    start = next((n for n in nodes(root) if label(n) in LOCK_TITLES), None)
    host = None
    while start is not None:
        if (start.get("class") or "") == "android.view.View":
            host = start
        start = parent.get(start)
    if host is None:
        return nodes(root)
    return [n for n in host.iter("node") if n.get("package") == PKG]


def drawn_words(root):
    """The words the app draws itself (inside Android's views that hold the app's drawing), without Android's own title
    bar beside them."""
    parent = {child: up for up in root.iter() for child in up}
    out = set()
    for n in nodes(root):
        up = parent.get(n)
        while up is not None and (up.get("class") or "") != "android.view.View":
            up = parent.get(up)
        if up is not None and label(n):
            out.add(label(n))
    return out


def app_lock_up(root):
    """App lock's PIN pad is on screen: its title and every key. Never App lock's set-up (turning it on or off: its
    Pattern, PIN and Fingerprint chips and Cancel, with the same title and keys): Back cancels that, as on any page.
    Taken for the lock over the app, the walk typed 2580 into it and left the app, and the rows after App lock were
    "seen, never walked" (Talk 0.25.0's Screens and Household, 27 Dec 2026)."""
    keys = {name for name, _ in tappables(root)}
    if keys & LOCK_SET_UP:
        return False
    return all(k in keys for k in LOCK_KEYS) and any(label(n) in LOCK_TITLES for n in nodes(root))


def unlock_2580(root):
    """Types 2 5 8 0 and OK on App lock's PIN pad; gives whether every key was there."""
    keys = dict((name, n) for name, n in tappables(root) if name in LOCK_KEYS)
    if any(k not in keys for k in "2580") or "OK" not in keys:
        return False
    for k in "2580":
        tap(keys[k])
    tap(keys["OK"])
    time.sleep(1.5)
    return True


def lock_check(mode):
    """The app lock's PIN pad sideways (Plenty Core 0.34.8; Connect's sideways Screens found 7 8 9 cut off and 0,
    Delete and OK out of reach, and the typed digits silent): Settings › Sample checks › Core 0.34.8 pieces › The app
    lock, turned sideways (already, in the sideways variant), every key wholly on screen, 2 5 8 0 typed with the field
    saying "4 digits entered", then OK unlocks (the sample's log: "sample lock: unlocked")."""
    turned = "sideways" not in current[0].split("+")
    # what the variant set, put back after (the small phone's own size and density)
    sized = (shell("wm size").split("Override size:")[-1].strip() if "Override" in shell("wm size") else "reset",
             shell("wm density").split("Override density:")[-1].strip() if "Override" in shell("wm density") else "reset")
    # wider than tall, as the sideways variant does when Android won't turn the screen (CI's emulators mostly
    # wouldn't turn for this step: Screens 51850574877, self-test 51867708831)
    widened = turned
    if turned:
        shell(WIDE)
        time.sleep(3)
    try:
        row = None
        for _ in range(2):
            # twice: an emulator that drew nothing the first time ("bad color buffer handle") gets a second look
            if not open_settings(mode):
                return
            # Settings' last row: on the wide screen at large text a swipe moves about two of its 41 rows, so 20
            # swipes stopped short of it (Screens 51900797324, large-text 8/8)
            row = find_row(LOOK_ROW, tries=60)
            if row is not None:
                break
        if row is None:
            problem(f"{mode}: Settings has no {LOOK_ROW} (Plenty Core 0.34.8's app lock check)")
            return
        tap(row)
        time.sleep(1)
        row = find_row(LOCK_ROW)
        if row is None:
            problem(f"{mode}: {LOOK_ROW} has no {LOCK_ROW} row")
            return
        # the page's words, to look for under the lock
        under = {label(n) for n in nodes(dump())} - {""}
        tap(row)
        time.sleep(1)
        root = dump()
        under_lock_leak(mode, under, root, f"{LOOK_ROW} › {LOCK_ROW}")
        whole = [bounds(n) for n in root.iter("node") if bounds(n)]
        wide = max((b[2] for b in whole), default=0)
        high = max((b[3] for b in whole), default=0)
        if wide <= high:
            problem(f"{mode}: the app lock check couldn't turn the screen sideways ({wide}x{high})")
        keys = dict((name, n) for name, n in tappables(root) if name in LOCK_KEYS)
        missing = [k for k in LOCK_KEYS if k not in keys]
        cut = [k for k, n in keys.items() if bounds(n) and (bounds(n)[1] < 0 or bounds(n)[3] > high)]
        if missing or cut:
            problem(f"{mode}: sideways, the PIN pad's {', '.join(missing + cut)} can't be reached (every key on screen "
                    f"at every text size: Plenty Core 0.34.8)")
            back()
            return
        # the title and the digit line inside the page's 16 dp side margins at every text size (Connect's large-text
        # Screens: "Enter PIN" and "No digits entered" ran to the right edge)
        dp = dp_scale()
        for n in nodes(root):
            words = label(n)
            b = bounds(n)
            if b and (words in LOCK_TITLES or words.endswith("digits entered")):
                if b[0] < 16 * dp - 2 or b[2] > wide - 16 * dp + 2:
                    problem(f"{mode}: the app lock's {words!r} runs from x {b[0]} to {b[2]} of {wide}: outside the "
                            f"page's 16 dp margins (Plenty Core 0.34.8)")
        since = shell("date '+%m-%d %H:%M:%S.000'").strip()
        for k in "2580":
            tap(keys[k])
        said = next((w for n in nodes(dump()) for w in (n.get("text") or "", n.get("content-desc") or "")
                     if w.endswith("digits entered")), "")
        if said != "4 digits entered":
            problem(f"{mode}: after 2 5 8 0 the PIN field says {said or 'nothing'}; it says \"4 digits entered\"")
        tap(keys["OK"])
        time.sleep(1.5)
        log = shell(f"logcat -d -b main -t '{since}' | grep -o 'sample lock: .*'") if since else ""
        lines = [ln.strip() for ln in log.splitlines() if ln.strip()]
        if lines and lines[-1] == "sample lock: unlocked":
            report.append("  - the app lock sideways: every key on screen, the digits counted, 2580 unlocked")
        else:
            problem(f"{mode}: the app lock sideways didn't unlock with 2580 ({lines[-1] if lines else 'nothing said'})")
    finally:
        if widened:
            shell(f"wm size {sized[0]}; wm density {sized[1]}")
        if widened:
            time.sleep(2)


def lock_and_bin_checks(mode):
    """The sample's Lock again after and reminder-while-locked checks, and its big recycle bin, each in its own shard
    (special_shard)."""
    if not PKG.startswith("org.plentysoftware.sample"):
        return
    if over_budget[0] and SHARD_K in (special_shard("relock"), special_shard("big bin")):
        # past the shard's time already (a problem said): its 12-minute check after it ran the job into GitHub's 120
        # minutes, and nothing was kept (round 2, dark and small-phone shard 3)
        problem(f"{mode}: shard {SHARD_K} of {SHARD_N}: the sample's own lock or big bin check left, past the time")
        return
    if SHARD_K == special_shard("relock"):
        relock_check(mode)
        notice_lock_check(mode)
    if SHARD_K == special_shard("big bin"):
        big_bin_check(mode)


def from_launcher():
    """The app brought forward from the launcher, as the home screen does (not started again)."""
    activity = launcher_activity()
    if activity:
        # the launcher's own intent (MAIN, LAUNCHER, new task and reset if needed), which brings the app's task
        # forward; a bare `am start -n` started a second screen over it on the tablet, showing Welcome over the
        # lock (Screens 51886662565, tablet 6/6, picture 074)
        shell(f"am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -f 0x10200000 "
              f"-n {activity} >/dev/null 2>&1")
    else:
        shell(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1")


BIG_BIN_ROW = "Empty a big recycle bin"
# "empty" keeps the walk from tapping it (SKIP): only big_bin_check opens it, as the bulk delete row


def tap_named(name, last=False):
    """Taps the button or row with these words (the last one on screen with `last`); False when there's none."""
    found = [n for words, n in tappables(dump()) if words == name]
    if not found:
        return False
    tap(found[-1] if last else found[0])
    time.sleep(1)
    return True


def wait_bin_log(mode, since, what):
    """Waits up to 30 seconds for the sample's "bin: 3,000 deleted", the app staying and answering all the while."""
    until = time.monotonic() + 30
    while time.monotonic() < until:
        time.sleep(1)
        if not alive():
            problem(f"{mode}: {BIG_BIN_ROW}: the app closed while {what} (Plenty Core 0.34.9)")
            return False
        if answer_not_responding():
            problem(f"{mode}: {BIG_BIN_ROW}: Android said the app wasn't responding while {what} (Plenty Core 0.34.9)")
            return False
        log = shell(f"logcat -d -b main -t '{since}' | grep -o 'bin: .*'") if since else ""
        if any(ln.strip().startswith("bin: 3,000 deleted") for ln in log.splitlines()):
            return True
    problem(f"{mode}: {BIG_BIN_ROW}: {what} never said \"3,000 deleted\" within 30 seconds")
    return False


def open_big_bin(mode):
    """Settings › Sample checks › Core 0.34.8 pieces › A big recycle bin; False when it isn't there."""
    if not open_settings(mode):
        return False
    row = find_row(LOOK_ROW, tries=60)
    if row is None:
        return False
    tap(row)
    time.sleep(1)
    row = find_row(BIG_BIN_ROW)
    if row is None:
        problem(f"{mode}: {LOOK_ROW} has no {BIG_BIN_ROW} row (Plenty Core 0.34.9's recycle bin check)")
        return False
    tap(row)
    time.sleep(2)
    return True


def big_bin_check(mode):
    """A recycle bin of 3,000 (Plenty Core 0.34.9; Declan's phone, 26 Dec 2026: a big bin froze the app, and there was
    no way to select or empty it): the bin opens with the app answering, ⋮ › Select, Select all says "3,000
    selected", Delete for good asks "Delete 3,000 items for good?" and deletes them off the screen's thread; then the
    bin filled again and Empty bin does the same."""
    if not open_big_bin(mode):
        return
    if not alive() or answer_not_responding():
        problem(f"{mode}: {BIG_BIN_ROW}: the app didn't open a bin of 3,000 (Plenty Core 0.34.9)")
        return
    if not tap_named("More options") or not tap_named("Select"):
        problem(f"{mode}: {BIG_BIN_ROW}: no ⋮ › Select on the recycle bin (Plenty Core 0.34.9)")
        return
    if not tap_named("Select all"):
        problem(f"{mode}: {BIG_BIN_ROW}: selecting, the bar has no Select all")
        return
    words = {label(n) for n in nodes(dump())}
    if "3,000 selected" not in words:
        problem(f"{mode}: {BIG_BIN_ROW}: Select all didn't say \"3,000 selected\"")
    if not tap_named("Delete for good"):
        problem(f"{mode}: {BIG_BIN_ROW}: selecting, the bar has no Delete for good")
        return
    asked = " ".join(label(n) for n in nodes(dump()))
    if "Delete 3,000 items for good?" not in asked:
        problem(f"{mode}: {BIG_BIN_ROW}: Delete for good didn't ask with the count (\"Delete 3,000 items for good? "
                f"You can't bring them back.\")")
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    if not tap_named("Delete for good", last=True):
        problem(f"{mode}: {BIG_BIN_ROW}: the question has no Delete for good")
        return
    if not wait_bin_log(mode, since, "deleting the 3,000 chosen"):
        return
    if not open_big_bin(mode):
        return
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    # scrolled to: sideways, Empty bin sits under the bin's card, below the screen (Screens 52000318436, sideways 5/8)
    empty = find_named("Empty bin")
    if empty is not None:
        tap(empty)
    if empty is None or not tap_named("Delete for good", last=True):
        problem(f"{mode}: {BIG_BIN_ROW}: Empty bin, at the top of a full bin, didn't ask and empty it")
        return
    if wait_bin_log(mode, since, "emptying the bin"):
        report.append("  - a recycle bin of 3,000: opened at once, ⋮ › Select, Select all, Delete for good asked with "
                      "the count and deleted them; Empty bin did the same")


def notice_lock_check(mode):
    """Back over a second screen, from a notification (Plenty Core 0.34.9): Core 0.34.8 pieces › A reminder while
    locked posts a reminder-style notification carrying data (a place to open) and arms Lock again after 2 seconds;
    Home for 5 seconds, then the notification tapped in Android's shade: App lock must be up with nothing under it in
    Android's tree, and Back must leave it locked or leave the app, never show the sample unlocked. 2580 then opens
    it."""
    if not open_settings(mode):
        return
    row = find_row(LOOK_ROW, tries=60)
    if row is None:
        return
    tap(row)
    time.sleep(1)
    row = find_row(NOTICE_LOCK_ROW)
    if row is None:
        problem(f"{mode}: {LOOK_ROW} has no {NOTICE_LOCK_ROW} row (Plenty Core 0.34.9's notification lock check)")
        return
    under = {label(n) for n in nodes(dump())} - {""}
    # the sample's notifications, allowed as the person would (Android 13 and later ask)
    shell(f"pm grant {PKG} android.permission.POST_NOTIFICATIONS >/dev/null 2>&1")
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    tap(row)
    time.sleep(1)
    shell("input keyevent KEYCODE_HOME")
    time.sleep(5)
    shell("cmd statusbar expand-notifications")
    time.sleep(2)
    shade = fresh_dump()
    note = next((n for n in shade.iter("node") if LOCKED_NOTICE in (n.get("text") or "")), None)
    if note is None or not bounds(note):
        log = shell(f"logcat -d -b main -t '{since}' | grep -o 'sample lock: .*'") if since else ""
        problem(f"{mode}: {NOTICE_LOCK_ROW}: the reminder wasn't in Android's shade "
                f"({', '.join(ln.strip() for ln in log.splitlines() if ln.strip()) or 'nothing said'})")
        shell("cmd statusbar collapse")
        from_launcher()
        return
    tap(note)
    time.sleep(2.5)
    root = dump()
    keys = [name for name, _ in tappables(root) if name in LOCK_KEYS]
    if len(keys) != len(LOCK_KEYS):
        problem(f"{mode}: {NOTICE_LOCK_ROW}: opened from the reminder after 5 seconds away (lock after 2), the "
                f"sample wasn't locked ({len(keys)} PIN keys on screen)")
        back()
        return
    leaked = not under_lock_leak(mode, under, root, "opened from the reminder")
    shell("input keyevent KEYCODE_BACK")
    time.sleep(1.5)
    after = dump()
    keys = [name for name, _ in tappables(after) if name in LOCK_KEYS]
    if in_front() and len(keys) != len(LOCK_KEYS):
        problem(f"{mode}: {NOTICE_LOCK_ROW}: Back on App lock (opened from the reminder) showed the sample unlocked; "
                f"Back leaves the app or stays on the lock, never past it (Plenty Core 0.34.9)")
        return
    if not in_front():
        from_launcher()
        # Back closed Android's screen, so the app's screen is made again and opens locked; that takes longer than
        # 2.5 seconds on a slow emulator (Screens 52016784550: small phone and dark 4/6 looked before the PIN pad was
        # drawn, and the picture straight after showed it), so up to 12 seconds for it
        # Every look before the PIN pad must show nothing the app draws (blank, or the lock coming up): a slow lock
        # that lets the app show first still fails, by name
        until = time.monotonic() + 12
        after = dump()
        while not app_lock_up(after) and time.monotonic() < until:
            shown = sorted(drawn_words(after) - lock_words(after))
            if shown:
                problem(f"{mode}: {NOTICE_LOCK_ROW}: back in the sample after Back, the app showed before App lock "
                        f"({', '.join(repr(w) for w in shown[:6])}): App lock is up before anything shows")
                return
            time.sleep(1)
            after = dump()
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    if not unlock_2580(after):
        problem(f"{mode}: {NOTICE_LOCK_ROW}: back in the sample after Back, App lock's keys weren't there to unlock")
        return
    log = shell(f"logcat -d -b main -t '{since}' | grep -o 'sample lock: .*'") if since else ""
    if "sample lock: unlocked" in log and not leaked:
        report.append("  - a reminder tapped while locked: App lock up, nothing under it in the tree, Back never "
                      "past it, 2580 opened it")
    elif "sample lock: unlocked" not in log:
        problem(f"{mode}: {NOTICE_LOCK_ROW}: 2580 didn't open App lock after the reminder")


def relock_check(mode):
    """Lock again after (Plenty Core 0.34.8; Connect's phone check: an app that locked only at a cold start): Core
    0.34.8 pieces › Lock again after 2 seconds, then Home for 5 seconds and the app brought back from the launcher
    (not started again): the PIN pad must be up, with nothing under it in Android's tree (Plenty Core 0.34.9, which
    locks on Android's Start), and 2580 must open it (the sample's log: "sample lock: unlocked")."""
    if not open_settings(mode):
        return
    row = find_row(LOOK_ROW, tries=60)
    if row is None:
        return
    tap(row)
    time.sleep(1)
    row = find_row(RELOCK_ROW)
    if row is None:
        problem(f"{mode}: {LOOK_ROW} has no {RELOCK_ROW} row (Plenty Core 0.34.8's Lock again after check)")
        return
    under = {label(n) for n in nodes(dump())} - {""}
    tap(row)
    time.sleep(1)
    shell("input keyevent KEYCODE_HOME")
    time.sleep(5)
    from_launcher()
    time.sleep(2.5)
    root = dump()
    keys = [name for name, _ in tappables(root) if name in LOCK_KEYS]
    if len(keys) != len(LOCK_KEYS):
        problem(f"{mode}: Lock again after 2 seconds, away 5: not locked when it came back "
                f"({len(keys)} PIN keys on screen)")
        back()
        return
    leaked = not under_lock_leak(mode, under, root, "Lock again after, back from the launcher")
    since = shell("date '+%m-%d %H:%M:%S.000'").strip()
    unlock_2580(root)
    log = shell(f"logcat -d -b main -t '{since}' | grep -o 'sample lock: .*'") if since else ""
    lines = [ln.strip() for ln in log.splitlines() if ln.strip()]
    if "sample lock: unlocked" in lines and not leaked:
        report.append("  - Lock again after: away 5 seconds (lock after 2), back from the launcher: locked, nothing "
                      "under it in the tree, 2580 opened it")
    elif "sample lock: unlocked" not in lines:
        problem(f"{mode}: Lock again after: locked, but 2580 didn't open it ({', '.join(lines) or 'nothing said'})")


def back_out(mode):
    """The Back rule (Plenty Core 0.34.7; Talk's loop on the Pixel 9a, 25 Dec 2026: Back from a conversation's
    details opened the conversation again, and its Back the details, so the app could never be left): from the
    deepest page the walk reached, Back pressed until the app leaves. Each Back goes up (a Back the page takes for
    itself, closing a search or a panel, leaves the title as it was), no page comes twice, and Back leaves the app
    within the page's depth and a few more."""
    route, page = deepest
    if not route or not alive():
        return
    if not recover(mode, route, page):
        note(f"(the Back check: {page} couldn't be opened again, so it wasn't checked)")
        return
    seen = [page]
    most = len(route) + 6
    for _ in range(most):
        shell("input keyevent KEYCODE_BACK")
        root = wait_still()
        if not in_front():
            report.append(f"  - Back from {page}: {' › '.join(seen)}, then out of the app")
            return
        now = title(root)
        if not now or now == seen[-1]:
            continue
        if now in seen:
            problem(f"{mode}: Back from {page} came to {now} again ({' › '.join(seen + [now])}): Back only ever goes "
                    f"up a page (the Back rule, Plenty Core 0.34.7)")
            return
        seen.append(now)
    problem(f"{mode}: Back from {page} pressed {most} times and the app never closed ({' › '.join(seen)})")


def tabs(root):
    """The bottom bar's tabs: checkable buttons side by side, level with each other, in the lowest quarter of the
    screen (three to six of them). An action tab (Voice Recorder's Record) isn't checkable, so it's never tapped."""
    _, h = screen()
    low = [(name, n) for name, n in tappables(root)
           if n.get("checkable") == "true" and bounds(n) and bounds(n)[1] >= h * 0.75 and on_screen(root, n)]
    rows = {}
    for name, n in low:
        rows.setdefault(bounds(n)[3] // 12, []).append((name, n))
    best = max(rows.values(), key=len, default=[])
    if not 3 <= len(best) <= 6:
        return []
    return sorted(best, key=lambda t: bounds(t[1])[0])


# the main screen's bottom-bar tabs (walk_tabs): only these are left out of a page's rows, so a page's own row of
# choices near its bottom is still walked
BAR = set()


MORE = re.compile(r"^(more|more options|⋮)$", re.I)
pressed_lists = set()


def first_row(root, box):
    """The first row in sight in the list `box` (top to bottom), with its words, or None."""
    for name, n in tappables(root):
        b = bounds(n)
        if b and box[0] <= b[0] and b[2] <= box[2] and box[1] <= b[1] and b[3] <= box[3] and on_screen(root, n):
            return name, n
    return None


def came_back(mode, where, what, root):
    """After a hold, a ⋮ or a text box: a crash, or the app gone, is a problem; whatever it opened is closed with
    Back. False when the walk can't carry on here (it says why)."""
    if not alive():
        problem(f"{mode}: {where}: {what}: the app closed")
        launch()
        first_open(mode)
        return False
    if not in_front():
        if not bring_back():
            problem(f"{mode}: {where}: {what}: opened another app or Android's own screen, and the app couldn't "
                    f"be brought back")
            return False
        note(f"{where}: {what}: opened another app or Android's own screen")
    now = dump()
    if signature(now) != signature(root):
        back()
        if signature(dump()) != signature(root):
            back()
    return True


def press_rows(mode, where):
    """D.7 (Plenty Core 0.34.4): the first row of each list on this screen held (its hold menu, if it has one) and,
    when the row has a ⋮ of its own, that ⋮ pressed; each closed again. A crash, or the app going away, is a problem.
    Rows the walk never taps (the skip list) are never held either. Once per list (by screen and the row's words)."""
    if SHARD_K != 1:
        return  # the tabs are the same in every shard: pressed in the first only
    root = dump()
    lists = [bounds(n) for n in nodes(root) if n.get("scrollable") == "true"]
    for box in [b for b in lists if b]:
        got = first_row(root, box)
        if got is None:
            continue
        name, n = got
        if skipped(name) or f"{where}|{name}" in pressed_lists:
            continue
        pressed_lists.add(f"{where}|{name}")
        b = bounds(n)
        x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
        shell(f"input swipe {x} {y} {x} {y} 800")
        wait_still()
        if not came_back(mode, where, f"held {name}", root):
            return
        note(f"{where}: held the first row ({name})")
        root = dump()
        more = [(w, m) for w, m in tappables(root) if MORE.match(w) and bounds(m)
                and b[1] <= bounds(m)[1] and bounds(m)[3] <= b[3]]
        if more:
            tap(more[0][1])
            if not came_back(mode, where, f"{name}'s ⋮", root):
                return
            note(f"{where}: pressed the first row's ⋮ ({name})")
            root = dump()


def keyboard_check(mode, where):
    """D.7's keyboard check (Standard §0b.7): each text box on this screen tapped; with the keyboard up, the box must
    still be in sight (not under the keyboard, not scrolled away). The keyboard is closed again after each."""
    if SHARD_K != 1:
        return  # the tabs are the same in every shard: pressed in the first only
    root = dump()
    boxes = [n for n in nodes(root) if "EditText" in (n.get("class") or "") and on_screen(root, n)]
    for n in boxes[:3]:
        name = label(n) or n.get("hint") or "a text box"
        if skipped(name):
            continue
        tap(n)
        if not came_back_typing(mode, where, name):
            return
        # a box that opened a page of its own (a search that opens Search) is closed again like any tap
        if not came_back(mode, where, f"the text box {name}", root):
            return
        root = dump()


def came_back_typing(mode, where, name):
    if not alive():
        problem(f"{mode}: {where}: the text box {name}: the app closed")
        launch()
        first_open(mode)
        return False
    if keyboard_up():
        now = dump()
        here = [m for m in nodes(now) if "EditText" in (m.get("class") or "") and m.get("focused") == "true"]
        if not here or not on_screen(now, here[0]):
            problem(f"{mode}: {where}: the text box {name} is hidden once the keyboard is up")
        else:
            note(f"{where}: {name} stays in sight with the keyboard up")
        shell("input keyevent KEYCODE_BACK")
        wait_still()
    return True


def walk_tabs(mode):
    """Every bottom-bar tab opened and pictured (the walk only ever pictured the first: the alignment findings), then
    back to the tab the app started on."""
    root = dump()
    bar = tabs(root)
    BAR.update(name for name, _ in bar)
    if not bar:
        return
    was = next((name for name, n in bar if n.get("checked") == "true"), bar[0][0])
    press_rows(mode, f"the {was} tab")
    keyboard_check(mode, f"the {was} tab")
    for name, _ in bar:
        if name == was or skipped(name):
            continue
        go = dict(tabs(dump())).get(name)
        if go is None:
            problem(f"{mode}: the {name} tab wasn't found again on the bottom bar")
            continue
        tap(go)
        if not alive():
            # the next tab still gets its turn (Plenty Core 0.33.0: this ended the walk)
            problem(f"{mode}: the {name} tab: the app closed")
            launch()
            first_open(mode)
            continue
        if not in_front():
            time.sleep(1.5)
        if not in_front():
            problem(f"{mode}: the {name} tab: opened another app or Android's own screen")
            if not bring_back():
                launch()
                first_open(mode)
            continue
        shot(f"{mode}: the {name} tab")
        note(f"{name} tab: pictured")
        press_rows(mode, f"the {name} tab")
        keyboard_check(mode, f"the {name} tab")
    home = dict(tabs(dump())).get(was)
    if home is not None:
        tap(home)


def scroll_moved(before):
    """One scroll down from the look `before`: True when the page moved (list_moved). A scroll that changes
    nothing gets a short settle and one more try before the page counts as ended: sideways, one scroll sometimes left
    the list where it was (Talk's Screens on 2d2202d read Settings as 5 rows of 20; Plenty Core 0.35.0's round 3 had
    two of Settings' last rows "not found on Settings from its top to its end")."""
    scroll()
    if list_moved(before, dump()):
        return True
    time.sleep(0.8)
    scroll()
    return list_moved(before, dump())


def scroll_moved_patient(before, more=2):
    """scroll_moved for a search that ends at the page's end (find_row, find_named): a scroll that moved nothing gets
    the screen settled and up to `more` scrolls again before it counts as the end. The emulator's screen can stall
    after "bad color buffer handle": the swipe check's search stopped at Settings' "end" with its row on the screen a
    moment later (Plenty Core 0.35.3, Screens 53015177275, sideways 9/13, picture 024). A row that isn't there still
    ends the search, at most `more` scrolls later."""
    if scroll_moved(before):
        return True
    for _ in range(more):
        wait_still(least=1.0)
        now = dump()
        if list_moved(before, now):
            return True
        if scroll_moved(now):
            return True
    return False


def settings_rows():
    """Every row and button on the Settings page now on screen, from its top to its end."""
    scroll_to_top()
    names = []
    bar = set()
    for _ in range(40):
        root = dump()
        bar |= {name for name, _ in tabs(root)} & BAR
        for name, _ in tappables(root):
            if name not in names:
                names.append(name)
        # the end is two unchanged scrolls in a row (scroll_moved)
        if not scroll_moved(root):
            break
    return [n for n in names if n not in ("Back", "Search settings") and n not in bar and not skipped(n)]


def why_not_tapped(root, n):
    """Why the walk holds `n` back from a tap, in words: None when nothing does."""
    b = bounds(n)
    if not b:
        return "no box"
    x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
    whole = extent(root)
    if whole and not (whole[0] <= x < whole[2] and whole[1] <= y < whole[3]):
        return f"its middle ({x}, {y}) is off the app's window {whole}"
    if whole and any(o[0] <= x < o[2] and o[1] <= y < o[3] for o in system_bars(whole)):
        return f"its middle ({x}, {y}) is under Android's bars"
    parent = {c: p for p in root.iter("node") for c in p}
    up = parent.get(n)
    while up is not None:
        if up.get("scrollable") == "true":
            o = bounds(up)
            if o and not (o[0] <= x < o[2] and o[1] <= y < o[3]):
                return f"its middle ({x}, {y}) is outside its list's box {o}"
        up = parent.get(up)
    if under_header(root, n):
        # what over its middle was drawn before it (the page's header, or a box squeezed over it)
        over = [m for m in nodes(root) if m is not n and (lambda o: o[0] <= x < o[2] and o[1] <= y < o[3])(
            bounds(m) or (0, 0, 0, 0)) and label(m)]
        return ("under the page's header: " + ", ".join(
            f"{label(m)} ({m.get('class')}, {m.get('bounds')})" for m in over[:2])) if over else "under the page's header"
    if covered(root, n):
        def over_it(m):
            o = bounds(m) or (0, 0, 0, 0)
            return o[0] <= x < o[2] and o[1] <= y < o[3]
        over = [m for m in nodes(root) if m is not n and over_it(m)
                and (m.get("clickable") == "true" or (m.get("class") or "") in TAPPABLE)]
        if not over:
            # nothing of the app's over it: Android's own window was (round 3, sideways: the page's last look was the
            # home screen, and the reason read "under " with nothing after it)
            return "covered, with nothing of the app's over it: the app wasn't in front"
        return "under " + ", ".join(
            f"{label(m) or '(no words)'} ({m.get('class')}, {m.get('bounds')})" for m in over[-3:])
    return None


def walk_missed(mode, page, done, name):
    """Settings' row `name`, passed by the walk: found from Settings' top and walked as the walk would have. None when
    walked (or gone), else why it couldn't be tapped."""
    scroll_to_top()
    for _ in range(40):
        root = dump()
        n = dict(tappables(root)).get(name)
        if n is not None:
            why = why_not_tapped(root, n)
            if why is None:
                done.add((page, name))
                walked.append(f"{mode}: {page} › {name}")
                rows_walked.add(walked[-1])
                print(f"walk: {walked[-1]} (passed, walked at the end)", flush=True)
                tap(n)
                time.sleep(1.5)
                if not in_front():
                    note(f"{name}: opened another app or Android's own screen")
                    bring_back()
                elif title(dump()) != page:
                    shot(f"{mode}: {page} › {name}")
                    note(f"{name}: opened {title(dump())} (passed by the walk, walked at the end)")
                    explore(mode, [page, name], 2, done, (page, name), (page,), ((page, name),))
                else:
                    shot(f"{mode}: {page} › {name} (over the page)")
                for _ in range(4):
                    if not in_front() or title(dump()) == page:
                        break
                    back()
                return None
            if not scroll_moved(root):
                return why
            continue
        if not scroll_moved(root):
            return None if (page, name) in done else "not found on Settings from its top to its end"
    return "not reached in 40 swipes"


def walked_to_the_end(mode, page, done):
    """After the walk: back on Settings, every row there was opened, Privacy and security and About among them. A
    walk that stopped early is a problem, never "None" (the alignment findings, 17 Dec 2026)."""
    for _ in range(4):
        if title(dump()) == page or not in_front():
            break
        back()
    if not in_front() or title(dump()) != page:
        problem(f"{mode}: the walk didn't come back to {page} (it ended on {title(dump()) or 'another app'})")
        # brought back to Settings, so the rows never reached are still listed
        if not recover(mode, (), page):
            return
    missed = [n for n in settings_rows() if (page, n) not in done]
    # a row of this shard's the walk passed without tapping (sideways Settings' last rows, in sight, in every shard,
    # Screens 50978736821 and 50995218233): found from the top and walked now, or said exactly why it can't be tapped
    for name in [n for n in missed if owned(n)]:
        reason = walk_missed(mode, page, done, name)
        if reason:
            problem(f"{mode}: {page} › {name}: passed by the walk and can't be tapped: {reason}")
        elif (page, name) in done:
            shard_owns(name)
    # only this shard's own rows: the others' are theirs, and the joiner checks every row was walked by one (every
    # sideways shard listed the rows past its share as never reached, Screens 51034702942)
    missed = [n for n in missed if (page, n) not in done and owned(n)]
    for must in ("Privacy and security", "About"):
        if must in missed:
            problem(f"{mode}: {page} › {must} was never opened")
    if missed:
        shown = ", ".join(missed[:5]) + (f" and {len(missed) - 5} more" if len(missed) > 5 else "")
        problem(f"{mode}: the walk ended before {page}' last row: never reached {shown}")


# why a row seen on a page may be left unwalked: the buttons of a dialog or a message, gone with it (the walk closes a
# dialog without choosing)
GONE_WITH_IT = DIALOG_BUTTONS | {"Undo", "Dismiss", "Retry", "Try again"}


# Minutes each of the sample's Settings rows took to walk (the median over the seven screens, Plenty Core 0.35.0's
# round 2, Screens 52154434956), for dealing the rows out evenly; a row not here counts as UNKNOWN_MINUTES. Dealt by
# count alone, one shard got "Core 0.34.0 pieces" (52 minutes at large text) and others besides and ran 119 minutes of
# its 120; with 0.35.0's new rows counted as 4 minutes each (Core 0.35.0 pages took 31), two shards ran past 100.
# Round 6 (Screens 52220566001): the longest rows weighed by the long screens, where they take longest (sideways:
# Core 0.34.0 pieces 51, Core 0.35.0 pages 47, Core 0.33.0 pieces 36, Core 0.34.8 pieces 24; A sync clash 10 to 12).
# Plenty Core 0.35.3: measured again from 0.35.2's round 5 (Screens 52814406884, all 75 shards), each row from its
# walk line to the next; a shard's last row less that screen's usual time after the rows (the old table had put the
# time after the rows, about 14 minutes in every shard, on whichever row came last: "Keep changes for" 14.5, "Fetch a
# home address from outside" 16.5, each really under a minute, so the shards holding them got too little and shard 8
# of every nine ran 95 to 98 minutes while shard 6 ran 63). The median over the seven screens; where the long screens
# take over half as long again, halfway between.
ROW_MINUTES = {
    'Core 0.34.0 pieces': 30.5,
    'Core 0.35.0 pages': 27.5,
    'Weather pieces': 20.5,
    'People and calls': 19.0,
    'Core 0.33.0 pieces': 18.5,
    "Core 0.35.2 settings and I'm OK": 15.5,
    'To Do pieces': 15.0,
    'Core 0.35.1 pieces': 14.0,
    'Mode picker': 14.0,
    'Tool screen: Pay': 13.5,
    'Warranty pieces': 13.0,
    'Budget pieces': 12.5,
    'Core 0.35.2 pieces': 12.5,
    # the guide and its five step pages, each about 2 minutes (0.35.3 round 1's Screens, before its Back fault)
    'Switching guide': 11.0,
    'Your data': 11.0,
    'Clock pieces': 10.5,
    'Plants pieces': 9.5,
    'Notes pieces': 9.0,
    'Accessibility': 8.5,
    'A sync clash: two versions': 8.0,
    'Core 0.34.8 pieces': 8.0,
    'Voice Recorder pieces': 8.0,
    'Make it yours': 7.5,
    'The screenshot notice': 7.0,
    'The screenshot notice, twice': 7.0,
    'Other ways to sync': 6.5,
    'Music pieces': 6.0,
    'Wallet pieces': 6.0,
    'Recipes pieces': 5.5,
    'Recycle bin': 5.5,
    'Format': 5.0,
    'Permissions': 4.5,
    'About': 4.0,
    'Privacy and security': 3.5,
    'Backups': 3.0,
    'Language and region': 2.5,
    'Notifications': 2.5,
    'Camera pieces': 2.0,
    'Share a test file': 2.0,
    'Pick a date': 1.5,
    'Plenty Connect': 1.5,
    'Send once: a note': 1.5,
    'Share a contact': 1.5,
    'Swipe a row that holds': 1.5,
    'Emergency numbers': 1.0,
    'A new password that seals data': 0.5,
    "A transcript's language": 0.5,
    "App lock's waits": 0.5,
    'Fetch a home address from outside': 0.5,
    'Help': 0.5,
    'Keep changes for': 0.5,
    'Lock the data on this phone': 0.5,
    'Look for TVs': 0.5,
    'Plenty Software': 0.5,
    'Push apps for instant sync': 0.5,
    'Send once: a long recipe': 0.5,
    'Share sheet': 0.5,
}
UNKNOWN_MINUTES = 4
# what a shard spends before its rows, beyond the others: the first walks the tabs, the held rows, the keyboard check
# and the join
FIRST_EXTRA = 10
# the sample's own checks, each in a shard of its own from the last back (Plenty Core 0.34.9: all four in the last
# shard ran it 110 to 119 minutes of its 120, Screens 51978368535), with the minutes each takes
# (round 3, Screens 52173784662, against the shards' other rows: the look took 21 to 24 minutes, the relock 25, about
# half before the rows and half after; its shard ran 108 to 111 of its 120 minutes on four screens)
# (round 8, Screens 52269820550: the big bin took 27, 13 before the rows and 14 after; its shard ran 102 to 105)
# Plenty Core 0.35.3, from round 5's shards (each special shard's time before and after its rows, beyond the others'):
# the look 24, the bulk delete 5, the relock 18, the big bin 14; and the swipe check (a swipe row around a row that
# holds) about 2
SPECIAL_MINUTES = (("look", 24), ("bulk", 5), ("relock", 18), ("big bin", 14), ("swipe", 2), ("rerun back", 1))


def special_shard(name):
    """The shard that runs the sample's own check `name`: the last, the one before it, and so on, never before the
    first."""
    at = [n for n, _ in SPECIAL_MINUTES].index(name)
    return max(1, SHARD_N - at)
_dealt = {}


def shard_of(i):
    """Which shard walks Settings' i-th top-level row: the longest rows first, each to the shard with the least so far
    (counting FIRST_EXTRA and SPECIAL_MINUTES), ties to the lower shard. Every shard deals the same SHARD_ORDER the same
    way, so between them each row is walked once."""
    if SHARD_N == 1:
        return 1
    key = tuple(SHARD_ORDER)
    if key not in _dealt:
        load = [0.0] * (SHARD_N + 1)
        load[1] += FIRST_EXTRA
        for name, minutes in SPECIAL_MINUTES:
            load[special_shard(name)] += minutes
        by_length = sorted(range(len(key)), key=lambda j: (-ROW_MINUTES.get(key[j], UNKNOWN_MINUTES), j))
        dealt = {}
        for j in by_length:
            k = min(range(1, SHARD_N + 1), key=lambda n: (load[n], n))
            dealt[j] = k
            load[k] += ROW_MINUTES.get(key[j], UNKNOWN_MINUTES)
        _dealt.clear()
        _dealt[key] = dealt
    return _dealt[key].get(i, 1)


def owned(name):
    """Whether this shard walks Settings' top-level row `name`, without noting anything (see shard_owns)."""
    if name in SHARD_ORDER:
        return shard_of(SHARD_ORDER.index(name)) == SHARD_K
    return SHARD_K == 1


def see(mode, path, depth, names):
    """The rows on a page the walk is walking, noted as seen (each once, with why it's left when it is): on Settings
    itself only this shard's own rows (the others' are in rows.txt for screens-merge.py)."""
    for name in names:
        if depth == 1 and not owned(name):
            continue
        line = f"{mode}: {' › '.join(path + [name])}"
        if line in rows_seen:
            continue
        if name in ("Back", "Search settings"):
            why = name
        elif skipped(name):
            why = "the skip list"
        else:
            why = None
        rows_seen[line] = why


def unwalked(mode):
    """The rows seen in this screen's walk and neither walked nor left for a stated reason."""
    out = []
    # a row whose words changed while the walk was on its page ("Last backup, 2 minutes ago", then "3 minutes ago")
    # is the same row: known by its page and its first words
    by_name = {(w.rsplit(" › ", 1)[0], first_words(w.rsplit(" › ", 1)[-1])) for w in rows_walked}
    # and a row whose numbers changed ("Speed 1.25×" then "Speed 1.5×", "Each person, weekly: $617.50" then
    # "$1,235.00"): the same row, known by its page and its words with every number as # (Screens 50978736821)
    by_shape = {(w.rsplit(" › ", 1)[0], shape(w.rsplit(" › ", 1)[-1])) for w in rows_walked}

    for line, why in rows_seen.items():
        if not line.startswith(f"{mode}: ") or why is not None or line in rows_walked:
            continue
        here, name = line.rsplit(" › ", 1)
        if first_words(name) and (here, first_words(name)) in by_name:
            # said in seen-rows.txt too, so the joiner of shards agrees (Pick your look's "Planner. … Selected",
            # Weather's "Cairns, showing": walked under their first words, "seen, never walked" when joined,
            # Screens 50959885288)
            rows_seen[line] = "the row walked, its words changed with what it shows"
            continue
        if (here, shape(name)) in by_shape:
            rows_seen[line] = "the row walked, its number changed"
            continue

        if name in GONE_WITH_IT:
            rows_seen[line] = "a dialog's or message's button, gone with it"
            continue
        out.append(line)
    return out


# a shard's own time limit (Plenty Core 0.34.9): past it, the walk stops before its next top-level row and says where,
# so the report and pictures are kept, rather than GitHub ending the job at its 120 minutes with nothing kept
STARTED = time.time()
BUDGET_MINUTES = float(os.environ.get("PLENTY_SCREENS_BUDGET_MIN", "") or 100)
over_budget = [False]


def shard_owns(name):
    """Whether this shard walks Settings' top-level row `name` (PLENTY_SCREENS_SHARD): dealt by shard_of over
    SHARD_ORDER, and shard 1 for a row that wasn't there at the start. Every row asked about is noted as seen, and
    each one owned as walked. Past BUDGET_MINUTES none is owned: each is left seen and never walked, which fails the
    merge, and the first is named."""
    if name not in shard_seen:
        shard_seen.append(name)
    if name in SHARD_ORDER:
        owns = shard_of(SHARD_ORDER.index(name)) == SHARD_K
    else:
        owns = SHARD_K == 1
    spent = (time.time() - STARTED) / 60
    if owns and spent > BUDGET_MINUTES:
        if not over_budget[0]:
            over_budget[0] = True
            problem(f"{current[0]}: shard {SHARD_K} of {SHARD_N} ran {spent:.0f} minutes, past its "
                    f"{BUDGET_MINUTES:.0f}: stopped before Settings › {name} (shards are kept well under 90 minutes)")
        return False
    if owns and name not in shard_walked:
        shard_walked.append(name)
    return owns


def write_shard_lists():
    seen = [line + (f" (left: {why})" if why else "") for line, why in rows_seen.items()]
    for f, rows in (("rows.txt", SHARD_ORDER + [r for r in shard_seen if r not in SHARD_ORDER]),
                    ("top-walked-rows.txt", shard_walked),
                    ("seen-rows.txt", seen),
                    ("walked-rows.txt", sorted(rows_walked))):
        with open(os.path.join(OUT, f), "w") as fh:
            fh.write("".join(f"{r}\n" for r in rows))


def run(mode):
    report.append(f"\n## {mode}\n")
    current[0] = mode
    deepest[0], deepest[1] = (), ""
    join_check(mode)
    bulk_check(mode)
    look_check(mode)
    lock_and_bin_checks(mode)
    swipe_check(mode)
    rerun_back_check(mode)
    launch()
    join_first(mode)
    first_open(mode)
    # the extra pages first, while the app is as first open left it: after the walk the sample's own checks (a mode
    # chosen in its Mode picker) left the tablet's main screen with no Settings button to start from
    if ALSO and SHARD_K == 1:
        for name in ALSO:
            also(mode, name)
        # an app that starts with first open again each time (the sample) goes through it again
        launch()
        first_open(mode)
    shot(f"{mode}: main screen")
    walk_tabs(mode)
    # another app's "isn't responding" left over (the join check's permission controller) waited out first, and the
    # app brought back if it went behind: the main screen's Settings was looked for on the home screen (Screens
    # 52951039782). Not recovering is a problem of its own (wait_out_others)
    if wait_out_others() and not in_front():
        bring_back()
    root = dump()
    settings = [n for name, n in tappables(root) if name == "Settings"]
    if settings:
        tap(settings[0])
    else:
        problem(f"{mode}: no Settings button on the main screen")
        # the app opened again (first open, then its Settings button) before the walk is given up
        if not open_settings(mode):
            print(f"{mode}: no Settings to walk: this screen's walk ends here", flush=True)
            return
    shot(f"{mode}: Settings")
    page, done = title(dump()), set()
    if SHARD_N > 1:
        # Settings' rows in its own order, the same in every shard, so each takes its share; then back to the top
        SHARD_ORDER[:] = settings_rows()
        # back to Settings' top, and still there: the list may still be moving from the last swipe, and a tap then
        # only stops it (Backups "did nothing" at large text, 20 Dec 2026). The swipes start inside the list:
        # scroll_to_top's start, 30% down, is on the top bar's search box on the sideways screen (1080 high), so
        # the list never moved and the walk began at its bottom
        at_top = not SHARD_ORDER
        for _ in range(4):
            time.sleep(1.5)
            w, h = screen()
            for _ in range(40):
                before = dump()
                shell(f"input swipe {w // 2} {int(h * 0.5)} {w // 2} {int(h * 0.9)} 250")
                time.sleep(0.8)
                if not list_moved(before, dump()):
                    break
            time.sleep(1.5)
            if SHARD_ORDER[0] in [name for name, _ in tappables(dump())]:
                at_top = True
                break
        if not at_top:
            problem(f"{mode}: shard {SHARD_K} of {SHARD_N}: Settings didn't come back to its top "
                    f"({SHARD_ORDER[0]} not on screen) before its share was walked")
        note(f"(shard {SHARD_K} of {SHARD_N}: walks {', '.join(r for i, r in enumerate(SHARD_ORDER) if shard_of(i) == SHARD_K) or 'none'} "
             f"of Settings' {len(SHARD_ORDER)} rows)")
    for attempt in range(4):
        try:
            explore(mode, ["Settings"], 1, done)
            break
        except Exception as e:
            # the check itself stopped on something it didn't expect: a problem, and the walk carries on from
            # Settings (the row it was on stays done, so it's skipped)
            problem(f"{mode}: {walked[-1] if walked else 'Settings'}: the check itself stopped there "
                    f"({type(e).__name__}: {e})")
            if attempt == 3 or not recover(mode, (), page):
                break
    if alive():
        walked_to_the_end(mode, page, done)
    back_out(mode)
    # every row seen on a page the walk opened was walked, or left for a stated reason (faster checks 6.6: a row two
    # levels deep dropped out with nothing said, large text's Privacy and security › Close open locked notes)
    for line in unwalked(mode):
        why = held_back.get(line)
        problem(f"{line}: seen, never walked" + (f" (in sight at the page's end, held back: {why})" if why else ""))
    again_met = [d for d in met_again if d.startswith(f"{mode}: ")]
    if again_met:
        report.append(f"\n### {mode}: pages met again by another way, walked the first time ({len(again_met)})\n")
        report.extend(f"- {d}" for d in again_met)
    off = sorted(d for d in unusable if d.startswith(f"{mode}: "))
    if off:
        report.append(f"\n### {mode}: buttons that can't be used now, not tapped ({len(off)})\n")
        report.extend(f"- {d}" for d in off)
    again = [d for d in chosen_again if d.startswith(f"{mode}: ")]
    if again:
        report.append(f"\n### {mode}: choices already chosen, tapped again ({len(again)})\n")
        report.extend(f"- {d}" for d in again)
    shown = sorted(d for d in read_only if d.startswith(f"{mode}: "))
    if shown:
        report.append(f"\n### {mode}: boxes read only to Android, not tapped ({len(shown)})\n")
        report.extend(f"- {d}" for d in shown)
    unread = [d for d in unread_switch if d.startswith(f"{mode}: ")]
    if unread:
        report.append(f"\n### {mode}: switches whose on or off can't be read ({len(unread)})\n")
        report.extend(f"- {d}" for d in unread)
    mine = [d for d in inert_met if d.startswith(f"{mode}: ")]
    if INERT:
        report.append(f"\n### {mode}: inert by the app's list, did nothing as listed ({len(mine)} of {len(INERT)})\n")
        report.extend(f"- {d}" for d in mine)


ALSO = [a.strip() for a in os.environ.get("PLENTY_SCREENS_ALSO", "").split(",") if a.strip()]


def also(mode, name):
    """One Settings row the walk may not have reached: opened from Settings' top, pictured, then scrolled to its end
    and pictured again."""
    launch()
    first_open(mode)
    settings = [n for label_, n in tappables(dump()) if label_ == "Settings"]
    if not settings:
        problem(f"{mode}: no Settings button on the main screen")
        return
    tap(settings[0])
    row = None
    for _ in range(20):
        root = dump()
        row = next((n for label_, n in tappables(root) if label_ == name and not covered(root, n)), None)
        if row is not None:
            break
        if not scroll_moved(root):
            break
    if row is None:
        problem(f"{mode}: Settings › {name} wasn't found")
        return
    tap(row)
    shot(f"{mode}: Settings › {name}")
    for _ in range(10):
        before = signature(dump())
        scroll()
        if signature(dump()) == before:
            break
    shot(f"{mode}: Settings › {name} (scrolled to its end)")


def variant(mode):
    if "+" in mode:
        for part in mode.split("+"):
            variant(part)
        return
    if mode == "large-text":
        shell("settings put system font_scale 1.5")
    elif mode == "small-phone":
        shell("wm size 720x1280; wm density 320")
    elif mode == "tablet":
        shell("wm size 1600x2560; wm density 320")
    elif mode == "sideways":
        # turn the screen, and check it turned from a picture's own size (Android said it had while every picture
        # stayed upright: the alignment findings); if it won't, a wider-than-tall screen instead
        shell(TURN)
        time.sleep(3)
        # judged from the app itself: the home screen once turned while the app then opened upright in every picture
        launch()
        size = picture_size(picture())
        if size and size[0] < size[1]:
            make_wide()
            size = picture_size(picture())
            report.append("\n(sideways: Android didn't turn the screen; it's made 2400 × 1080 instead)")
        if size and size[0] < size[1]:
            problem(f"sideways: the screen couldn't be turned ({size[0]} × {size[1]})")
    elif mode == "dark":
        shell("cmd uimode night yes")
    elif mode != "normal":
        problem(f"{mode}: not a screen this check knows")
    time.sleep(3)
    # the launcher hangs a while after the screen changes
    shell("input keyevent KEYCODE_HOME")
    time.sleep(2)


def restore():
    shell("settings put system font_scale 1.0")
    shell("wm size reset; wm density reset; cmd window user-rotation lock 0; settings put system user_rotation 0")
    shell("cmd uimode night no")


LOCALE = os.environ.get("PLENTY_SCREENS_LOCALE", "en-AU").strip()
BEFORE = os.environ.get("PLENTY_SCREENS_BEFORE", "").strip()
FILES = os.environ.get("PLENTY_SCREENS_FILES", "").strip()
WHERE = [(re.compile(r"\.(png|jpe?g|webp|gif|heic|dng)$", re.I), "/sdcard/Pictures"),
         (re.compile(r"\.(mp3|m4a|ogg|opus|flac|wav|aac)$", re.I), "/sdcard/Music"),
         (re.compile(r"\.(mp4|webm|mkv|3gp)$", re.I), "/sdcard/Movies"),
         (re.compile(r"\.(pdf|txt|md|csv|json|odt|docx)$", re.I), "/sdcard/Documents")]


def made_up_content():
    """Before the walks, on an emulator: the app's language, its made-up records and the test files (see the top)."""
    # Android's one-time "Viewing full screen" notice, shown the first time an app hides the system bars (Clock's
    # Nightstand), took the walk's Back and ended the tablet and sideways walks: marked as seen
    shell("settings put secure immersive_mode_confirmations confirmed")
    if LOCALE:
        shell(f"cmd locale set-app-locales {PKG} --user 0 --locales {LOCALE}")
        report.append(f"\nThe app's language: {LOCALE}.")
    if FILES and os.path.isdir(FILES):
        pushed = 0
        for name in sorted(os.listdir(FILES)):
            path = os.path.join(FILES, name)
            if not os.path.isfile(path):
                continue
            to = next((d for pattern, d in WHERE if pattern.search(name)), "/sdcard/Download")
            shell(f"mkdir -p {to}")
            sh(ADB, "push", path, f"{to}/{name}", timeout=300)
            pushed += 1
        shell("content call --method scan_volume --uri content://media --arg external_primary")
        report.append(f"Test files pushed to the emulator: {pushed}.")
    elif FILES:
        problem(f"PLENTY_SCREENS_FILES: {FILES} isn't a folder")
    if BEFORE:
        env = dict(os.environ, PLENTY_PKG=PKG, ADB=ADB)
        done = subprocess.run(["bash", BEFORE, PKG], env=env, capture_output=True, text=True, timeout=900)
        report.append(f"Made-up content: {BEFORE} ({'done' if done.returncode == 0 else 'failed'}).")
        if done.returncode != 0:
            problem(f"PLENTY_SCREENS_BEFORE: {BEFORE} failed: {(done.stderr or done.stdout).strip()[-300:]}")


def selftest_passed():
    """PLENTY_SCREENS_SELFTEST=1 as one shard: the sample's planted problems each listed, the walk brought back after
    each lost place, Recovery self-test's last row and the rest of Settings walked, and no other problem
    (tools/screens_selftest.py, the same judge the join uses for a self-test in shards)."""
    ok, lines = screens_selftest.judge(problems, recovered[0], walked, read_only)
    for line in lines:
        print(line, flush=True)
    return ok


def main():
    """The walk itself, every variant asked for; the report and the shard lists after (tools/test_screens_offline.py
    imports this file to drive explore() with a made-up phone, so nothing runs on import past the set-up)."""
    modes = [m.strip() for m in os.environ.get("PLENTY_SCREEN_VARIANTS", "normal").split(",") if m.strip()]
    if PHONE:
        if os.environ.get("PLENTY_SCREENS_ON_PHONE") != "1" or modes != ["normal"]:
            print("This is a real phone: only PLENTY_SCREEN_VARIANTS=normal with PLENTY_SCREENS_ON_PHONE=1 (no settings are changed).")
            sys.exit(2)
    if not PHONE:
        made_up_content()
    try:
        for m in modes:
            if not PHONE:
                variant(m)
            try:
                run(m)
            except Exception as e:
                # a problem with the check itself: listed, and the next screen still walked
                import traceback
                traceback.print_exc()
                problem(f"{m}: the check itself stopped ({type(e).__name__}: {e})")
            if not PHONE:
                restore()
    finally:
        if not PHONE:
            restore()
    report.append(f"- adb's own failures, tried again: {adb_glitches[0]}")
    if adb_glitches[0] > ADB_GLITCH_LIMIT:
        problem(f"adb failed {adb_glitches[0]} times on this walk (over {ADB_GLITCH_LIMIT}; each an ADB line in the "
                f"log): the emulator's link was unsteady, so this walk isn't trusted")
    write_report()
    write_shard_lists()
    print(f"looks at the screen: {looks[0]}; shard {SHARD_K} of {SHARD_N} walked "
          f"{len(shard_walked)} of the {len(shard_seen)} top-level Settings rows it saw", flush=True)
    print(f"{shot_no[0]} screenshots, {len(problems)} problems: {os.path.join(OUT, 'report.md')}")
    if problems:
        print(f"Every problem found ({len(problems)}, each printed as PROBLEM when found):")
        for i, p in enumerate(problems, 1):
            print(f"  {i}. {p}")
    if SELFTEST:
        # what this shard found, for the join (tools/screens-merge.py --selftest) to judge with the other shards'
        screens_selftest.write(OUT, problems, recovered[0], walked, read_only)
        if SHARD_N == 1:
            sys.exit(0 if selftest_passed() else 1)
        # in shards (Plenty Core 0.34.5) each finds only its share of the planted problems: the join judges them all;
        # a shard fails here only on a problem that wasn't planted
        others = screens_selftest.unplanted(problems)
        for x in others:
            print(f"SELFTEST: a problem that wasn't planted: {x}", flush=True)
        print(f"SELFTEST: shard {SHARD_K} of {SHARD_N}: {len(problems) - len(others)} planted problems found here, "
              f"brought back {recovered[0]} times; judged with the other shards when they're joined", flush=True)
        sys.exit(1 if others else 0)
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
