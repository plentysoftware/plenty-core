#!/usr/bin/env python3
"""The screens walk (tools/screens.py) driven offline, with a made-up phone in place of adb, over real looks the
emulators saved (tools/test-screens/, the sample's made-up data from Plenty Core 0.34.9's Screens runs). Run by
Check, so a change to the walk is tried in seconds, not in a two-hour Screens round (Plenty Core 0.35.0).

- A page's end with rows not walked: sideways Weather pieces, where the place dots and the header reach 61% down the
  screen and a swipe from the middle passes the rows under them (Screens 52036210232, 52065478333). Every row must be
  walked, through the slow pulls in the page's margin, with nothing "seen, never walked".
- A sideways header: a row whose middle is under the header's place dots waits (covered), one clear of it doesn't.
- App lock up: the PIN pad's words aren't the page under it, Android's own title bar beside the app isn't either, a
  word of the page under it is caught, and Back on the lock types 2580 and lands on the page under it.
- The contrast check (DES-05) on made-up pictures: plain white on the app colour passes, the old hint grey on the
  field's grey fails, and anti-aliased edges don't count against the words.
- Only what's on top is measured (Plenty Core 0.35.0 round 1's real looks with their pictures): what a list, menu or
  sheet is drawn over, behind its dimming backdrop, is left; a faint hint in the menu still fails; a box with nothing
  visibly drawn (under 1.5:1) is left, not failed.
- Round 1's other false readings on real looks with their pictures (tools/test-screens/contrast, blanked outside the
  boxes measured): Android's own date picker, rows partly under the top bar, round keys and swatches, the bottom
  bar's pills, a switch's track, words over a picture, words under the keyboard, a faded arrow marked disabled, and
  the self-test's looks, and round 2's Next under the top bar and small white words on a card on True black: none
  fail. Faint words (3.7:1, 3.0:1) still fail at 1x, 2x and 3x, on dark and light.
- The app gone: the crash log goes into the report, each line once.
- Other shards' rows, one to a screen, don't end Settings before this shard's last row.
- The screen's pixels come squeezed on the phone (gzip), or raw where it has none.
- adb's own failures ("error: closed") are tried again, not taken for the app gone (round 2: three calls empty in
  7 ms, and "the app went away" while it was there); a command that ran and failed isn't.
- Settings' rows read to the end when one scroll leaves the list where it was (Talk's Screens on 2d2202d: sideways,
  5 rows of 20).
- The self-test's five shards: every Settings row dealt to one of them, the sample's own checks spread from the last.
- A row that leaves the app (Weather pieces' Add the widget to the home screen: the home screen's pin question in
  front, Screens 52916499439), first on its page and last: the app comes back on the page scrolled elsewhere, and
  every other row is still walked, with nothing "seen, never walked" and no problem.
- Rows passed under a tall header on the way down (large text's Weather pieces on a normal phone, Screens
  53170669793, from that job's last look): a drag on the header or in the margin moves nothing while the header's
  words change with every look, and stepping up from the page's end a third of the list at a time still walks them;
  the sweep to the page's top tries again from between the rows when a swipe on the header moves nothing, and
  reaches the top.
- A swipe never begins on a row (first open's privacy step at large text, Screens 53203558639): its second scroll
  must not land on Read the full privacy policy, and first open reaches the main screen.
- Back from another app (round 2's self-test, Screens 53203569254): the page is swept from its top and no swipe
  begins on the row that left, so the walk doesn't leave again and again ("lost its place 40 times").

Usage: python3 tools/test_screens_offline.py
"""
import importlib.util
import os
import re
import struct
import sys
import tempfile
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
LOOKS = os.path.join(HERE, "test-screens")
PKG = "org.plentysoftware.sample"


class Clock:
    """time for screens.py: sleeping only moves the made-up clock on, so the walk's waits cost nothing."""

    def __init__(self):
        self.now = 1000.0

    def sleep(self, s):
        self.now += max(s, 0.001)

    def monotonic(self):
        self.now += 0.001
        return self.now

    def time(self):
        return self.monotonic()


def look(name):
    return ET.parse(os.path.join(LOOKS, name)).getroot()


def boxes(n):
    m = re.findall(r"-?\d+", n.get("bounds") or "")
    return [int(v) for v in m] if len(m) == 4 else None


def words(n):
    return (n.get("text") or n.get("content-desc") or "").strip()


def shifted(root, below, by):
    """A look with the list's rows (as wide as the list) from `below` down moved down by `by` (the list pulled down
    a little; the header's place dots stay)."""
    out = ET.fromstring(ET.tostring(root))
    for n in out.iter("node"):
        b = boxes(n)
        if b and b[1] >= below and b[3] - b[1] < 400 and b[2] - b[0] > 1000:
            n.set("bounds", f"[{b[0]},{b[1] + by}][{b[2]},{b[3] + by}]")
    # whatever now hangs off the screen's bottom is gone from Android's tree, as a list's row out of sight is
    parent = {c: p for p in out.iter() for c in p}
    for n in list(out.iter("node")):
        b = boxes(n)
        if b and b[1] >= 1080 and n in parent:
            parent[n].remove(n)
    return out


def page_of(base, title, rows):
    """A plain page drawn like the sample's (Android's frame from a real look): Back, a title, a list of rows."""
    out = ET.fromstring(ET.tostring(base))
    # the app's drawing: the innermost of Android's views as big as the window, which holds every row
    app = [n for n in out.iter("node") if n.get("class") == "android.view.View" and n.get("bounds") == "[0,0][1920,1080]"][-1]
    for c in list(app):
        app.remove(c)

    def add(cls, b, w, click):
        e = ET.SubElement(app, "node", {"text": w, "class": cls, "package": PKG, "content-desc": "",
                                        "clickable": "true" if click else "false", "enabled": "true",
                                        "scrollable": "false", "checkable": "false", "checked": "false",
                                        "bounds": f"[{b[0]},{b[1]}][{b[2]},{b[3]}]"})
        return e
    add("android.widget.Button", (10, 63, 136, 189), "Back", True)
    add("android.widget.TextView", (136, 63, 1909, 189), title, False)
    y = 220
    for r in rows:
        add("android.widget.Button", (31, y, 1888, y + 126), r, True)
        y += 150
    return out


class Phone:
    """A made-up phone: pages, each a list of looks one swipe apart (a long swipe moves two, a slow pull one); a tap
    on a row opens the page named for it, or a page of its own with only Back; Back closes the top page."""

    def __init__(self, pages, opens, start, size=(1920, 1080)):
        self.pages = pages          # name: [look, look, ...]
        self.opens = opens          # row words: page name (rows not listed open a page of their own)
        self.stack = [[start, 0]]
        self.size = size
        self.taps = []

    def root(self):
        name, at = self.stack[-1]
        return self.pages[name][at]

    def node_at(self, x, y):
        hit = None
        for n in self.root().iter("node"):
            b = boxes(n)
            if b and b[0] <= x < b[2] and b[1] <= y < b[3] and n.get("clickable") == "true":
                hit = n  # drawn last wins, as on the screen
        return hit

    def sh(self, *args, timeout=60):
        args = list(args)[1:]
        if args[:1] == ["exec-out"] and "uiautomator" in args:
            return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                    + ET.tostring(self.root(), encoding="unicode") + "UI hierchary dumped to: /dev/tty")
        if args[:1] == ["get-serialno"]:
            return "emulator-5554"
        if args[:1] != ["shell"]:
            return ""
        cmd = args[1]
        if cmd.startswith("getprop ro.kernel.qemu"):
            return "1"
        if cmd.startswith("pidof"):
            return "4242"
        if "topResumedActivity" in cmd:
            return f"topResumedActivity=ActivityRecord{{1 u0 {PKG}/org.plentysoftware.shell.PlentyActivity t9}}"
        if cmd == "dumpsys window":
            # Android's bars as the emulator reports them: the status bar, and the gesture bar along the bottom
            w, h = self.size
            return (f"  type=statusBars frame=[0,0][{w},63] visible=true\n"
                    f"  type=navigationBars frame=[0,{h - 42}][{w},{h}] visible=true\n")
        if cmd.startswith("wm size"):
            return f"Physical size: {self.size[0]}x{self.size[1]}"
        if cmd.startswith("wm density"):
            return "Physical density: 420"
        if cmd.startswith("input tap"):
            x, y = (int(v) for v in cmd.split()[2:4])
            n = self.node_at(x, y)
            if n is None:
                return ""
            w = words(n)
            self.taps.append(w)
            if w == "Back":
                self.back()
                return ""
            target = self.opens.get(w, f"page:{w}")
            if target is None:
                return ""
            if target not in self.pages:
                self.pages[target] = [page_of(self.root(), f"{w} page", [])]
            self.stack.append([target, 0])
            return ""
        if cmd.startswith("input keyevent"):
            self.back()
            return ""
        if cmd.startswith("input swipe"):
            x1, y1, x2, y2 = (int(v) for v in cmd.split()[2:6])
            far = abs(y2 - y1) >= 0.3 * self.size[1]
            step = (2 if far else 1) * (1 if y2 < y1 else -1)
            name, at = self.stack[-1]
            self.stack[-1][1] = max(0, min(len(self.pages[name]) - 1, at + step))
            return ""
        return ""

    def back(self):
        if len(self.stack) > 1:
            self.stack.pop()


def load_screens(out):
    """screens.py imported with the made-up phone: adb answered in Python, no sleeping."""
    fake = os.path.join(out, "adb")
    with open(fake, "w") as fh:
        fh.write("#!/bin/sh\ncase \"$*\" in *getprop*) echo 1;; *get-serialno*) echo emulator-5554;; esac\n")
    os.chmod(fake, 0o755)
    os.environ["ADB"] = fake
    for k in ("PLENTY_SCREENS_SHARD", "PLENTY_SCREENS_INERT", "PLENTY_SCREENS_SELFTEST"):
        os.environ.pop(k, None)
    argv = sys.argv
    sys.argv = ["screens.py", PKG, out]
    try:
        spec = importlib.util.spec_from_file_location("screens_walk", os.path.join(HERE, "screens.py"))
        s = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(s)
    finally:
        sys.argv = argv
    s.time = Clock()
    s.picture = lambda: b""
    s.current[0] = "sideways"
    return s


failures = []


def check(ok, what):
    print(("ok: " if ok else "FAILED: ") + what)
    if not ok:
        failures.append(what)


def weather_end(s):
    """(a) and (b): sideways Weather pieces, its header over the list's top."""
    top, end = look("sideways-weather-top.xml"), look("sideways-weather-end.xml")
    # the list pulled down a little from its end: its rows come out from under the place dots
    nudged = shifted(end, 520, 230)
    phone = Phone({"weather": [top, nudged, end], "places": [look("sideways-your-places-end.xml")]},
                  {"London. Your places": "places", "Canberra": None, "Cairns": None, "London, showing": None},
                  "weather")
    s.sh = phone.sh
    root = s.dump()
    rows = dict(s.tappables(end))
    check(s.title(root) == "My location", "the pager's place isn't the page's title")
    check(s.under_header(end, rows["Add the widget to the home screen"]),
          "sideways: a row under the place dots counts as under the page's header")
    check(s.covered(end, rows["Add the widget to the home screen"]), "… and waits, covered")
    check(not s.covered(end, rows["What was shared in"]), "a row clear of the header is free to tap")
    # the place dots change what's shown, not a page of their own: walked elsewhere, so left here
    done = {("My location", w) for w in ("Canberra", "Cairns", "London, showing")}
    s.explore("sideways", ["Settings", "Weather pieces"], 2, done, ("Settings", "Weather pieces"), ("Settings",),
              (("Settings", "Weather pieces"),))
    want = {"Play", "Pick on a map", "Add the widget to the home screen", "What was shared in",
            "A notice with Open radar"}
    walked = {w.rsplit(" › ", 1)[-1] for w in s.walked if w.startswith("sideways: Settings › Weather pieces › ")
              and w.count(" › ") == 2}
    check(want <= walked, f"every row of the page walked, the ones under the header included (missing: "
                          f"{sorted(want - walked) or 'none'})")
    left = s.unwalked("sideways")
    check(not left, f"nothing seen and never walked ({left[:3]})")
    check(not [p for p in s.problems if "Weather pieces" in p], f"no problem on the page ({s.problems[:2]})")


def your_places_end(s):
    """(a) again: Your places' end, where the walk once left Enter coordinates under the search box."""
    phone = Phone({"places": [look("sideways-your-places-end.xml")]}, {}, "places")
    s.sh = phone.sh
    done = set()
    s.explore("sideways", ["Settings", "Places"], 2, done, ("Settings", "Places"), ("Settings",),
              (("Settings", "Places"),))
    walked = {w.rsplit(" › ", 1)[-1] for w in s.walked if w.startswith("sideways: Settings › Places › ")
              and w.count(" › ") == 2}
    for row in ("London, England, United Kingdom, 6°, showing", "Pick on a map",
                "Enter coordinates or paste a map link"):
        check(row in walked, f"Your places: {row} walked")
    why = s.rows_seen.get("sideways: Settings › Places › Change the order, share or remove")
    check(why == "the skip list", f"Your places: a row that removes things is left, by the skip list ({why})")
    check(not s.unwalked("sideways"), "Your places: nothing seen and never walked")


def app_lock(s):
    """(c): App lock up, from Plenty Core 0.34.9's dark walk (51978368535)."""
    lock = look("lock-up.xml")
    under = page_of(lock, "Core 0.34.8 pieces", ["The app lock", "Lock again after 2 seconds"])
    check(s.app_lock_up(lock), "the PIN pad is seen as App lock")
    check(not s.app_lock_up(under), "a page isn't App lock")
    words_under = {s.label(n) for n in s.nodes(under)} | {"Plenty sample"}
    before = len(s.problems)
    check(s.under_lock_leak("dark", words_under, lock, "the app lock"),
          "Android's own title bar beside the app isn't the page under the lock")
    check(len(s.problems) == before, "… and no problem said")
    leaky = ET.fromstring(ET.tostring(lock))
    host = [n for n in leaky.iter("node") if n.get("class") == "android.view.View"][-1]
    ET.SubElement(host, "node", {"text": "Lock again after 2 seconds", "class": "android.widget.TextView",
                                 "package": PKG, "clickable": "false", "bounds": "[42,700][928,760]"})
    check(not s.under_lock_leak("dark", words_under, leaky, "the app lock"), "a row of the page under it is caught")
    check(any("still in Android's accessibility tree" in p for p in s.problems[before:]), "… as a problem")
    # Back on App lock: 2580 typed and OK, back on the page it covered
    phone = Phone({"under": [under], "lock": [lock]}, {k: None for k in s.LOCK_KEYS}, "under")
    phone.stack.append(["lock", 0])

    def sh(*args, timeout=60):
        out = phone.sh(*args, timeout=timeout)
        if phone.taps[-1:] == ["OK"] and phone.stack[-1][0] == "lock":
            phone.stack.pop()
        return out
    s.sh = sh
    s.back()
    check(phone.taps[-5:] == ["2", "5", "8", "0", "OK"], f"Back on App lock types 2580 and OK ({phone.taps[-5:]})")
    check(s.title(s.dump()) == "Core 0.34.8 pieces", "… and lands on the page under it, not past it")


# ---- the contrast check's made-up pictures

def raw(width, height, pixel):
    """A picture as adb's `screencap` gives it without -p: width, height, format and colour space, then RGBA."""
    head = struct.pack("<IIII", width, height, 1, 0)
    return head + b"".join(bytes(pixel(x, y)) + b"\xff" for y in range(height) for x in range(width))


def text_like(bg, fg, x, y):
    """Made-up words: strokes of `fg` on `bg`, with a soft (anti-aliased) edge beside each stroke."""
    if 4 <= y < 16 and x % 6 in (1, 2):
        return fg
    if 4 <= y < 16 and x % 6 == 3:
        return tuple((a + b) // 2 for a, b in zip(fg, bg))
    return bg


def contrast(s):
    if not hasattr(s, "contrast_problems"):
        check(False, "screens.py has the contrast check (contrast_problems)")
        return
    blue, white = (0x1E, 0x5A, 0xA8), (255, 255, 255)
    field, old_hint, new_hint = (0x30, 0x31, 0x35), (0x87, 0x89, 0x8C), (0x9A, 0x9C, 0x9F)
    pic = s.raw_pixels(raw(200, 60, lambda x, y: (text_like(blue, white, x, y) if y < 20 else
                                     text_like(field, old_hint, x, y - 20) if y < 40 else
                                     text_like(field, new_hint, x, y - 40))))
    root = ET.fromstring(
        f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' bounds='[0,0][200,60]'>"
        f"<node class='android.widget.TextView' package='{PKG}' text='Calls' bounds='[0,0][200,20]'/>"
        f"<node class='android.widget.EditText' package='{PKG}' text='Search contacts' bounds='[0,20][200,40]'/>"
        f"<node class='android.widget.TextView' package='{PKG}' text='Search messages' bounds='[0,40][200,60]'/>"
        f"<node class='android.widget.Button' package='{PKG}' text='Off for now' enabled='false' "
        "bounds='[0,20][200,40]'/>"
        "</node></hierarchy>")
    found = s.contrast_problems(root, pic)
    said = " | ".join(found)
    check(not any("'Calls'" in f for f in found), f"white on the app colour passes ({said})")
    check(any("'Search contacts'" in f for f in found), f"the old hint grey on the field fails ({said})")
    check(not any("'Search messages'" in f for f in found), f"the new hint grey #9A9C9F on the field passes ({said})")
    check(not any("'Off for now'" in f for f in found), "a control that can't be used now isn't measured")
    check(abs(s.contrast_ratio((255, 255, 255), (0, 0, 0)) - 21) < 0.01, "black and white are 21:1")


# real looks from Plenty Core 0.35.0's round 1 (run 52125448800, large-text-3), each with its picture (RGBA, zlib):
# nothing in them is too faint to read, but the check said so
OVER_THE_PAGE = (
    ("large-text-backups-keep", "the page's title under Backups' Keep list"),
    ("large-text-note-more", "Notes' rows under its More menu"),
    ("large-text-share-sheet", "Settings' rows under Where it's kept"),
    ("large-text-find-in-note", "a note's last line under the keyboard while finding"),
)


def contrast_under_bar(s):
    """A row scrolled up under the top bar's lower part (its chips) is measured only where it shows below the bar,
    against what's behind it there: mostly under the bar it isn't measured (round 8: the Clock keypad's 7 read the
    bar's colour), and faint words on the part that shows still fail."""
    bar, page, key, white = (0x0B, 0x4F, 0x6C), (0, 0, 0), (0x2C, 0x2C, 0x2E), (255, 255, 255)
    faint = (0x4A, 0x4A, 0x4C)

    def colour(x, y, key_top, words):
        if y < 20:
            return text_like(bar, white, x, y)
        if y < 40:
            return bar
        if key_top <= y < key_top + 60 or (y >= 40 and key_top < 40 <= y < key_top + 60):
            return text_like(key, words, x, y - max(key_top, 40))
        return page
    heading = (f"<node class='android.widget.TextView' package='{PKG}' text='Clock pieces' "
               f"bounds='[0,0][200,20]'/>")

    def look(key_box):
        return ET.fromstring(
            f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' bounds='[0,0][200,200]'>"
            f"{heading}<node class='android.widget.Button' package='{PKG}' clickable='true' content-desc='7' "
            f"bounds='{key_box}'/></node></hierarchy>")
    # mostly under the bar: 5 rows of 25 show, not measured
    pic = s.raw_pixels(raw(200, 200, lambda x, y: colour(x, y, 20, white) if y < 45 else page))
    found = s.contrast_problems(look("[0,20][200,45]"), pic)
    check(not found, f"contrast: a key mostly under the bar isn't measured ({' | '.join(found)})")
    # partly under it, faint words on the part that shows: still measured, and failing, against the key
    pic = s.raw_pixels(raw(200, 200, lambda x, y: colour(x, y, 30, faint)))
    found = s.contrast_problems(look("[0,30][200,90]"), pic)
    check(any("'7'" in f and "#2C2C2E" in f for f in found),
          f"contrast: faint words partly under the bar still fail, against what shows ({' | '.join(found)})")


def contrast_on_top(s):
    """Only what's on top is measured: what a menu, list or sheet is drawn over (behind its dimming backdrop, a view
    as big as the window with no words) is left. Nothing visibly drawn (under 1.5:1) is left, not failed."""
    import zlib
    for name, what in OVER_THE_PAGE:
        root = ET.parse(os.path.join(LOOKS, name + ".xml")).getroot()
        with open(os.path.join(LOOKS, name + ".rgba.z"), "rb") as f:
            pic = s.raw_pixels(zlib.decompress(f.read()))
        found = s.contrast_problems(root, pic)
        check(not found, f"contrast: {what} isn't measured ({' | '.join(found)})")
    # made up: a faint hint on the page, then a dimming backdrop and a menu over it
    field, old_hint, white, dim = (0x30, 0x31, 0x35), (0x87, 0x89, 0x8C), (255, 255, 255), (0x26, 0x27, 0x2A)
    pic = s.raw_pixels(raw(200, 60, lambda x, y: (text_like(dim, (0x44, 0x5F, 0x6A), x, y) if y < 20 else
                                     text_like(field, white, x, y - 20) if y < 40 else
                                     text_like(field, old_hint, x, y - 40))))
    page = (f"<node class='android.widget.TextView' package='{PKG}' text='Backups' bounds='[0,0][200,20]'/>")
    menu = (f"<node class='android.widget.TextView' package='{PKG}' text='Keep' bounds='[0,20][200,40]'/>"
            f"<node class='android.widget.TextView' package='{PKG}' text='Search keeps' bounds='[0,40][200,60]'/>")
    over = ET.fromstring(
        f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' bounds='[0,0][200,60]'>{page}"
        f"<node class='android.view.View' package='{PKG}' bounds='[0,0][200,60]'/>{menu}</node></hierarchy>")
    found = s.contrast_problems(over, pic)
    said = " | ".join(found)
    check(not any("'Backups'" in f for f in found), f"contrast: the page under a menu's backdrop is left ({said})")
    check(not any("'Keep'" in f for f in found), f"contrast: the menu's white words pass ({said})")
    check(any("'Search keeps'" in f for f in found), f"contrast: a faint hint in the menu still fails ({said})")
    alone = ET.fromstring(f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' "
                          f"bounds='[0,0][200,60]'>{page}</node></hierarchy>")
    check(any("'Backups'" in f for f in s.contrast_problems(alone, pic)),
          "contrast: the same dim words with nothing over them still fail")
    ghost = s.raw_pixels(raw(200, 20, lambda x, y: text_like((0xF1, 0xF0, 0xF7), white, x, y)))
    gone = ET.fromstring(f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' "
                         f"bounds='[0,0][200,20]'><node class='android.widget.TextView' package='{PKG}' "
                         "text='not *formatted*' bounds='[0,0][200,20]'/></node></hierarchy>")
    check(not s.contrast_problems(gone, ghost), "contrast: a box with nothing visibly drawn (1.1:1) is left")


def png_pixels(path):
    """A PNG (8-bit RGB or RGBA, not interlaced) as adb's raw `screencap` gives the screen: width, height, format,
    colour space, then RGBA. The standard library only, as the check job has it."""
    import zlib
    with open(path, "rb") as f:
        data = f.read()
    pos, idat, w = 8, b"", 0
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + n]
        if kind == b"IHDR":
            w, h, depth, colour, _, _, lace = struct.unpack(">IIBBBBB", body)
            assert depth == 8 and colour in (2, 6) and lace == 0, f"{path}: not an 8-bit RGB(A) PNG"
            bpp = 4 if colour == 6 else 3
        elif kind == b"IDAT":
            idat += body
        pos += 12 + n
    raw = zlib.decompress(idat)
    stride = w * bpp
    out, prev = bytearray(), bytearray(stride)
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b, c = prev[i], prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        prev = line
        if bpp == 4:
            out += line
        else:
            for i in range(0, stride, 3):
                out += line[i:i + 3] + b"\xff"
    return struct.pack("<IIII", w, h, 1, 0) + bytes(out)


def contrast_real_looks(s):
    """Round 1's false readings on real looks (Plenty Core 0.35.0, tools/test-screens/contrast/looks.txt): Android's
    own date picker, rows partly under the top bar, round keys and swatches, the bottom bar's pills, a switch's track,
    words over a picture, words under the keyboard, a faded arrow Android is told can't be used, and the self-test's looks:
    none of their words fail. The self-test's judge sees no contrast problem that wasn't planted."""
    folder = os.path.join(LOOKS, "contrast")
    with open(os.path.join(folder, "looks.txt"), encoding="utf-8") as f:
        looks = [[p.strip() for p in line.split(" | ")] for line in f if line.strip() and not line.startswith("#")]
    check(len(looks) >= 40, f"contrast: {len(looks)} real looks to measure")
    for name, page, keyboard in looks:
        root = ET.parse(os.path.join(folder, name + ".xml")).getroot()
        pic = s.raw_pixels(png_pixels(os.path.join(folder, name + ".png")))
        hidden = [(0, int(keyboard), pic[0], pic[1])] if keyboard != "-" else []
        found = s.contrast_problems(root, pic, hidden)
        check(not found, f"contrast: {name} ({page}): nothing fails ({' | '.join(found)})")


def contrast_chosen_swatch(s):
    """A chosen colour swatch (round 10: 'Colour 1 of 8, chosen' read 1.9:1, the black gap round its maroon fill taken
    for an icon): its fill is no icon, and its mark is the ring round its edge, judged against the page. A white ring on
    the black page passes; a faint ring (#3A3A3A on black, 1.8:1) still fails, and so does a swatch whose ring is
    missing (its fill is all that's left to see, maroon on black, 1.9:1)."""
    side, pad = 120, 40
    w = h = side + 2 * pad
    page, fill, gap = (0, 0, 0), (0x6E, 0x1F, 0x33), (0, 0, 0)
    for ring, fails in (((0xF2, 0xF4, 0xF8), False), ((0x3A, 0x3A, 0x3A), True), (fill, True)):

        def pixel(x, y):
            d = ((x - w / 2) ** 2 + (y - h / 2) ** 2) ** 0.5 / side
            return fill if d < 0.38 else gap if d < 0.41 else ring if d < 0.5 else page
        pic = s.raw_pixels(raw(w, h, pixel))
        root = ET.fromstring(
            f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' bounds='[0,0][{w},{h}]'>"
            f"<node class='android.widget.RadioButton' package='{PKG}' content-desc='Colour 1 of 8, chosen' "
            f"checked='true' clickable='true' bounds='[{pad},{pad}][{pad + side},{pad + side}]'/></node></hierarchy>")
        found = s.contrast_problems(root, pic)
        what = "#{:02X}{:02X}{:02X}".format(*ring)
        check(bool(found) == fails, f"contrast: a chosen swatch's ring {what} {'fails' if fails else 'passes'} ({found})")


def words_past_box(s):
    """Words drawn past the bottom of their own box are a problem (Plenty Core 0.35.0 round 12, large text: Pay's
    Weekly "$1,235.00" drawn over Fortnightly's row, "Each person, weekly $617.50" past the card; Android's boxes,
    side by side, never overlapped). The real look says both, and nothing else: the Stepper's round − and + scrolled
    under the bar (whose title is a button, "Pay. Change") aren't measured against the bar. Made up: words inside
    their row pass; the same words a few pixels lower, crossing into the next row, fail; a pill whose round corners
    reach its box's edge passes."""
    folder = os.path.join(LOOKS, "contrast")
    root = ET.parse(os.path.join(folder, "r12-answers-spill.xml")).getroot()
    found = s.contrast_problems(root, s.raw_pixels(png_pixels(os.path.join(folder, "r12-answers-spill.png"))))
    said = " | ".join(found)
    check(any(f.startswith("'Weekly: $1,235.00': its words run past") for f in found),
          f"words past their box: Weekly's value over Fortnightly ({said})")
    check(any(f.startswith("'Each person, weekly: $617.50': its words run past") for f in found),
          f"words past their box: Each person past the card ({said})")
    check(len(found) == 2, f"words past their box: nothing else on Pay's look, not the Stepper under the bar ({said})")
    card, white = (0x1C, 0x1C, 0x1E), (0xF2, 0xF5, 0xF9)
    for drop, fails in ((0, False), (12, True)):
        def pixel(x, y):
            return text_like(card, white, x, y - drop) if 8 <= x < 192 and y < 40 else card
        rows = (f"<node class='android.widget.Button' package='{PKG}' text='Weekly' clickable='true' "
                f"bounds='[0,0][200,20]'/><node class='android.widget.Button' package='{PKG}' text='Fortnightly' "
                f"clickable='true' bounds='[0,20][200,40]'/>")
        root = ET.fromstring(f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' "
                             f"bounds='[0,0][200,120]'>{rows}</node></hierarchy>")
        found = s.contrast_problems(root, s.raw_pixels(raw(200, 120, pixel)))
        check(any("'Weekly': its words run past" in f for f in found) == fails,
              f"words past their box: words {drop} px down {'fail' if fails else 'pass'} ({found})")
    page, orange = (0x26, 0x27, 0x2A), (0xF4, 0x9A, 0x4A)

    def pill(x, y):
        # a pill as tall as its box, its ends round: the page shows at the box's bottom corners
        r = 14
        cx = min(max(x, 20 + r), 100 - r)
        return orange if 20 <= x < 100 and (x - cx) ** 2 + (y - 14) ** 2 <= r * r + 2 else page
    root = ET.fromstring(f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' "
                         f"bounds='[0,0][120,80]'><node class='android.widget.Button' package='{PKG}' text='Use' "
                         f"clickable='true' bounds='[16,0][104,28]'/></node></hierarchy>")
    found = s.contrast_problems(root, s.raw_pixels(raw(120, 80, pill)))
    check(not any("run past" in f for f in found), f"words past their box: a pill's round corners pass ({found})")


def contrast_still_fails(s):
    """Real faint words still fail, at every size the variants draw them (normal, large text, the tablet's bold
    headings) and on dark and light: the old hint grey #87898C on the field (3.7:1), and #767676 on white (4.5:1
    passes, #949494 at 3.0:1 doesn't)."""
    cases = (((0x30, 0x31, 0x35), (0x87, 0x89, 0x8C), True), ((255, 255, 255), (0x94, 0x94, 0x94), True),
             ((255, 255, 255), (0x76, 0x76, 0x76), False), ((0x1C, 0x1C, 0x1E), (0x9A, 0x9C, 0x9F), False))
    for scale in (1, 2, 3):
        for bg, fg, fails in cases:
            h = 20 * scale

            def pixel(x, y):
                return text_like(bg, fg, x // scale, y // scale) if y < h else bg
            # the words' box a third of the picture (a box over 40% of the screen is a panel, not words)
            pic = s.raw_pixels(raw(240, 3 * h, pixel))
            root = ET.fromstring(
                f"<hierarchy rotation='0'><node class='android.view.View' package='{PKG}' bounds='[0,0][240,{3 * h}]'>"
                f"<node class='android.widget.TextView' package='{PKG}' text='Search contacts' "
                f"bounds='[0,0][240,{h}]'/></node></hierarchy>")
            found = s.contrast_problems(root, pic)
            what = "#{:02X}{:02X}{:02X} on #{:02X}{:02X}{:02X}".format(*fg, *bg)
            check(bool(found) == fails, f"contrast: {what} at {scale}x {'fails' if fails else 'passes'} ({found})")


def why_gone(s):
    """The app gone: Android's crash log, ActivityManager's lines and the app's own last lines go into the log and the
    report, each line once (Plenty Core 0.35.0 round 1: "the app went away" 9 times, its cause never saved)."""
    said = {"logcat -d -b crash -t 200": "12-27 15:30:13.489 F libc : Fatal signal 6 (SIGABRT) in tid 6597\n"}
    real = s.shell
    s.shell = lambda cmd, timeout=60: (said.get(cmd, "") if cmd.startswith("logcat") else
                                       "12-27 15:30:13.500 I ActivityManager: Process org.plenty.sample (pid 6379) "
                                       "has died\n" if "ActivityManager" in cmd or "has died" in cmd else real(cmd))
    try:
        before = len(s.report)
        s.why_gone("normal: Settings › Notes pieces › Find in note")
        added = "\n".join(s.report[before:])
        check("Fatal signal 6" in added, f"why gone: the crash log's lines are in the report ({added[:120]})")
        before = len(s.report)
        s.why_gone("normal: Settings › Italic")
        check("Fatal signal 6" not in "\n".join(s.report[before:]), "why gone: a line said once isn't said again")
    finally:
        s.shell = real


def five_shards(s):
    """The self-test's five shards (Plenty Core 0.35.0): every Settings row dealt to one of them, the sample's own
    checks each in a shard of its own from the last back, and the first carrying its extra start."""
    s.SHARD_N = 5
    rows = list(s.ROW_MINUTES) + ["Self-test: open Android's settings and stay away", "Recovery self-test",
                                  "Sample checks"]
    s.SHARD_ORDER[:] = rows
    s._dealt.clear()
    dealt = [s.shard_of(i) for i in range(len(rows))]
    check(all(1 <= k <= 5 for k in dealt), "five shards: every row dealt to one of the five")
    check(set(dealt) == {1, 2, 3, 4, 5}, "five shards: every shard walks some rows")
    check([s.special_shard(n) for n, _ in s.SPECIAL_MINUTES] == [5, 4, 3, 2, 1, 1],
          "five shards: the look, bulk, relock, big bin and swipe checks in shards 5, 4, 3, 2 and 1, and the rerun's "
          "Back check (Plenty Core 0.35.5) with the swipe in shard 1")
    load = {k: 0.0 for k in range(1, 6)}
    load[1] += s.FIRST_EXTRA
    for n, m in s.SPECIAL_MINUTES:
        load[s.special_shard(n)] += m
    for i, k in enumerate(dealt):
        load[k] += s.ROW_MINUTES.get(rows[i], s.UNKNOWN_MINUTES)
    check(max(load.values()) - min(load.values()) <= max(s.ROW_MINUTES.values()),
          f"five shards: the shares even, to within the longest row ({sorted(load.values())})")
    s.SHARD_N = 1
    s._dealt.clear()


def settings_one_still_scroll(s):
    """Settings' rows read to its end though one scroll moved nothing (Talk's Screens on 2d2202d, sideways shard 3/5:
    one unchanged scroll ended the read at 5 rows of 20, and 4 pages were "walked by no shard")."""
    base = look("sideways-weather-top.xml")
    rows = [f"Row {i} pieces" for i in range(1, 21)]
    looks = [page_of(base, "Settings", rows[i:i + 5]) for i in range(0, 20, 5)]
    phone = Phone({"settings": looks}, {}, "settings")
    dropped = []

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        if "input swipe" in cmd:
            x1, y1, x2, y2 = (int(v) for v in cmd.split("input swipe", 1)[1].split()[:4])
            name, at = phone.stack[-1]
            if y2 < y1 and at == 1 and not dropped:
                dropped.append(cmd)  # the list still settling: this scroll moves nothing
                return ""
            step = 1 if y2 < y1 else -1
            phone.stack[-1][1] = max(0, min(len(looks) - 1, at + step))
            return ""
        return phone.sh(*args, timeout=timeout)
    s.sh = sh
    read = s.settings_rows()
    check(dropped, "settings rows: one scroll moved nothing")
    check(read == rows, f"settings rows: all 20 read past it ({len(read)} read)")


def adb_glitch(s, out):
    """adb failing before the phone (round 2, sideways Italic: three calls back empty in 7 ms, "the app went away")
    is tried again; a command that ran on the phone and failed is said once, not tried again."""
    fake = os.path.join(out, "adb-glitchy")
    count = os.path.join(out, "adb-count")
    with open(fake, "w") as fh:
        fh.write(f"""#!/bin/sh
case "$*" in
  *wait-for-device*) echo wait >> {count}-waits; exit 0;;
  *uptime*) echo "4242.00 8000.00"; exit 0;;
esac
n=$(cat {count} 2>/dev/null || echo 0); n=$((n + 1)); echo $n > {count}
case "$*" in
  *nomatch*) exit 1;;
esac
if [ $n -le 2 ]; then echo "error: closed" >&2; exit 1; fi
echo "topResumedActivity=ActivityRecord{{1 u0 {PKG}/x t9}}"
""")
    os.chmod(fake, 0o755)
    real = s.ADB
    s.ADB = fake
    try:
        got = s.sh(fake, "shell", "dumpsys activity activities")
        check(PKG in got, f"adb glitch: tried again past two 'error: closed' ({got.strip()[:60]!r})")
        with open(count) as fh:
            check(fh.read().strip() == "3", "adb glitch: three tries in all")
        check(os.path.exists(count + "-waits"), "adb glitch: after the second, it waited for the phone")
        with open(count, "w") as fh:
            fh.write("10")
        check(s.sh(fake, "shell", "nomatch") == "", "adb glitch: a command that failed on the phone gives nothing")
        with open(count) as fh:
            check(fh.read().strip() == "11", "adb glitch: … and isn't tried again")
        # a real crash after a retry: asked again, the app isn't there, and in_front says so
        with open(fake, "w") as fh:
            fh.write(f"""#!/bin/sh
n=$(cat {count} 2>/dev/null || echo 0); n=$((n + 1)); echo $n > {count}
if [ $n -le 1 ]; then echo "error: device offline" >&2; exit 1; fi
echo "topResumedActivity=ActivityRecord{{1 u0 com.android.launcher3/.Launcher t1}}"
""")
        with open(count, "w") as fh:
            fh.write("0")
        check(not s.in_front(), "adb glitch: the app gone after a retry is still gone (a real crash still fails)")
        check(s.adb_glitches[0] == 3, f"adb glitch: each failed try counted ({s.adb_glitches[0]})")
    finally:
        s.ADB = real


def squeezed_pixels(s, out):
    """The contrast check's picture of the screen comes squeezed on the phone (gzip) and is read whole; a phone
    without gzip gives the raw pixels as before (round 3: the raw 10 MB through adb was followed by "device offline")."""
    import gzip
    w, h = 8, 4
    body = struct.pack("<IIII", w, h, 1, 0) + bytes([10, 20, 30, 255]) * (w * h)
    blob = os.path.join(out, "screen.gz")
    with open(blob, "wb") as fh:
        fh.write(gzip.compress(body))
    raw_file = os.path.join(out, "screen.raw")
    with open(raw_file, "wb") as fh:
        fh.write(body)
    real = s.ADB
    for gz, what in ((True, "squeezed"), (False, "raw, no gzip on the phone")):
        fake = os.path.join(out, f"adb-pixels-{gz}")
        with open(fake, "w") as fh:
            fh.write("#!/bin/sh\n"
                     + (f'case "$*" in *gzip*) cat {blob};; *) cat {raw_file};; esac\n' if gz else
                        f'case "$*" in *gzip*) echo "/system/bin/sh: gzip: inaccessible or not found" >&2; exit 127;;'
                        f' *) cat {raw_file};; esac\n'))
        os.chmod(fake, 0o755)
        s.ADB = fake
        try:
            got = s.screen_pixels()
        finally:
            s.ADB = real
        check(got is not None and got[:2] == (w, h) and got[2][got[3]:got[3] + 3] == bytes([10, 20, 30]),
              f"screen pixels: {what}")


def other_shards_rows(s):
    """A long Settings of other shards' rows, each on three screens running, and this shard's row last: the walk scrolls past them
    all to it (round 3, sideways 6/8: fifteen scrolls past other shards' rows ended Settings before its last two)."""
    base = look("sideways-weather-top.xml")
    rows = [f"Row {i} pieces" for i in range(1, 31)]
    # each row on three screens running, the words beside it moving on: the screen changes with every scroll, but
    # two scrolls in a row find no new row
    looks = []
    for i, r in enumerate(rows):
        for k in range(3):
            page = page_of(base, "Settings", [r])
            app = [n for n in page.iter("node") if n.get("class") == "android.view.View"
                   and n.get("bounds") == "[0,0][1920,1080]"][-1]
            ET.SubElement(app, "node", {"text": f"Part {3 * i + k + 1} of the list", "class": "android.widget.TextView",
                                        "package": PKG, "clickable": "false", "enabled": "true",
                                        "bounds": "[31,600][1888,660]"})
            looks.append(page)
    phone = Phone({"settings": looks}, {}, "settings")

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        if "input swipe" in cmd:
            x1, y1, x2, y2 = (int(v) for v in cmd.split("input swipe", 1)[1].split()[:4])
            name, at = phone.stack[-1]
            if name == "settings":
                phone.stack[-1][1] = max(0, min(len(looks) - 1, at + (1 if y2 < y1 else -1)))
            return ""
        return phone.sh(*args, timeout=timeout)
    s.sh = sh
    real = s.shard_owns
    s.shard_owns = lambda name: name == rows[-1]
    try:
        s.explore("sideways", ["Settings"], 1, set(), None, (), ())
    finally:
        s.shard_owns = real
    walked = {w.rsplit(" › ", 1)[-1] for w in s.walked if w.startswith("sideways: Settings › ")}
    check(rows[-1] in walked, f"other shards' rows: this shard's row past 29 of theirs is walked ({sorted(walked)[:3]})")


def leave_app_both_orders(out):
    """A row that leaves the app, walked before the page's other rows and after them (Plenty Core 0.35.3): the app is
    brought back by Back, on the page but scrolled elsewhere (to its end after the first, its top after the last), and
    every row is still walked, nothing seen and never walked, no problem."""
    base = look("sideways-weather-top.xml")
    rows = [f"Row {i}" for i in range(1, 11)]
    # ("leave" is in the walk's skip list: the rows say what Weather's does)
    for leave, order, come_back in (("Put the widget on the home screen first", [None] + rows, -1),
                                    ("Put the widget on the home screen last", rows + [None], 0)):
        s = load_screens(out)
        names = [leave if r is None else r for r in order]
        # one row further down at each look, so a long swipe (two looks) passes none
        looks = [page_of(base, "Leaving page", names[i:i + 5]) for i in range(len(names) - 4)]
        phone = Phone({"leaving": looks}, {leave: None}, "leaving")
        away = [False]
        other = look("lock-up.xml")

        def sh(*args, timeout=60, phone=phone, away=away, leave=leave, come_back=come_back, other=other):
            cmd = " ".join(str(a) for a in args)
            if away[0]:
                if "topResumedActivity" in cmd:
                    return "topResumedActivity=ActivityRecord{2 u0 com.android.launcher3/.Launcher t1}"
                if "uiautomator" in cmd:
                    # the home screen's own question: nothing of the app's
                    out = ET.fromstring(ET.tostring(other))
                    for n in out.iter("node"):
                        n.set("package", "com.android.launcher3")
                    return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                            + ET.tostring(out, encoding="unicode") + "UI hierchary dumped to: /dev/tty")
                if "input keyevent" in cmd:
                    # Back closes the question: the app again, on its page, scrolled elsewhere
                    away[0] = False
                    phone.stack[-1][1] = come_back % len(phone.pages["leaving"])
                    return ""
                if "input" in cmd:
                    return ""
            got = phone.sh(*args, timeout=timeout)
            if "input tap" in cmd and phone.taps and phone.taps[-1] == leave and not away[0]:
                phone.taps.append("(left)")
                away[0] = True
            return got
        s.sh = sh
        s.explore("sideways", ["Settings", "Leaving page"], 2, set(), ("Settings", "Leaving page"), ("Settings",),
                  (("Settings", "Leaving page"),))
        walked = {w.rsplit(" › ", 1)[-1] for w in s.walked if w.startswith("sideways: Settings › Leaving page › ")}
        missing = sorted(set(names) - walked)
        check(not missing, f"{leave}: every row of the page walked (missing: {missing or 'none'})")
        check("(left)" in phone.taps, f"{leave}: the row left the app and the app was brought back")
        left = s.unwalked("sideways")
        check(not left, f"{leave}: nothing seen and never walked ({left[:3]})")
        check(not [p for p in s.problems if "Leaving page" in p], f"{leave}: no problem on the page ({s.problems[:2]})")


def leave_after_end_pulls(out):
    """A row that leaves the app, found by the page's end pulls (Plenty Core 0.35.3, Weather pieces' Through Do Not
    Disturb after Add the widget, Screens 52916499439): the page's 12 slow pulls are shared by the whole page, and 3
    went on finding the leaving row; back from the home screen at the page's end, the row still to walk needs 11. The
    walk must sweep the page again with its end pulls afresh; with the pulls left over from before it left, the row
    is "seen, never walked"."""
    base = look("sideways-weather-top.xml")
    leave, hidden = "Put the widget on the home screen", "Through Do Not Disturb"

    def with_row(root, words_, top):
        app = [n for n in root.iter("node") if n.get("class") == "android.view.View"
               and n.get("bounds") == "[0,0][1920,1080]"][-1]
        ET.SubElement(app, "node", {"text": words_, "class": "android.widget.Button", "package": PKG,
                                    "content-desc": "", "clickable": "true", "enabled": "true", "scrollable": "false",
                                    "checkable": "false", "checked": "false",
                                    "bounds": f"[31,{top}][1888,{top + 126}]"})
        return root
    # 13 looks one slow pull apart; the walk down takes the even ones (a swipe moves two looks), so a row in an odd
    # look only is passed: seen in the look before it under Android's gesture bar, gone in the look after it, back in
    # sight only by pulls from the page's end (12 to 9 for the leaving row, 12 to 1 for the other)
    looks = []
    for k in range(13):
        root = page_of(base, "Pulled page", [f"Row {k}"] if k % 2 == 0 else [])
        if k == 8:
            with_row(root, leave, 1000)
        if k == 9:
            with_row(root, leave, 520)
        if k == 0:
            with_row(root, hidden, 1000)
        if k == 1:
            with_row(root, hidden, 520)
        looks.append(root)
    s = load_screens(out)
    phone = Phone({"pulled": looks}, {leave: None}, "pulled")
    away = [False]
    other = look("lock-up.xml")
    swipes = {"pulls": 0}

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        if away[0]:
            if "topResumedActivity" in cmd:
                return "topResumedActivity=ActivityRecord{2 u0 com.android.launcher3/.Launcher t1}"
            if "uiautomator" in cmd:
                o = ET.fromstring(ET.tostring(other))
                for n in o.iter("node"):
                    n.set("package", "com.android.launcher3")
                return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                        + ET.tostring(o, encoding="unicode") + "UI hierchary dumped to: /dev/tty")
            if "input keyevent" in cmd:
                # Back closes the home screen's question: the app again, at the page's end
                away[0] = False
                phone.stack[-1][1] = len(looks) - 1
                return ""
            if "input" in cmd:
                return ""
        if "input swipe" in cmd and cmd.endswith(" 600"):
            swipes["pulls"] += 1
        got = phone.sh(*args, timeout=timeout)
        if "input tap" in cmd and phone.taps and phone.taps[-1] == leave and not away[0]:
            phone.taps.append("(left)")
            away[0] = True
        return got
    s.sh = sh
    s.explore("sideways", ["Settings", "Pulled page"], 2, set(), ("Settings", "Pulled page"), ("Settings",),
              (("Settings", "Pulled page"),))
    walked = {w.rsplit(" › ", 1)[-1] for w in s.walked if w.startswith("sideways: Settings › Pulled page › ")}
    check("(left)" in phone.taps, f"pulls shared: {leave} found by the end pulls, and the app was brought back")
    check(hidden in walked, f"pulls shared: {hidden} walked after coming back (end pulls: {swipes['pulls']})")
    left = s.unwalked("sideways")
    check(not left, f"pulls shared: nothing seen and never walked ({left[:3]})")


def frozen_scroll(out):
    """A search for a row (find_row) when the emulator's screen stalls for one scroll (Plenty Core 0.35.3, Screens
    53015177275, sideways 9/13: "Settings has no Swipe a row that holds" after "bad color buffer handle", the row on
    picture 024): the looks stay as they were for a few seconds while the list still scrolls, and the row, on the
    page's last look, is still found. A row that isn't on the page is still not found."""
    base = look("sideways-weather-top.xml")
    names = [f"Row {i}" for i in range(1, 15)]
    for missing in (False, True):
        rows = names + ([] if missing else ["Swipe a row that holds"])
        looks = [page_of(base, "Settings", rows[i:i + 5]) for i in range(len(rows) - 4)]
        s = load_screens(out)
        phone = Phone({"settings": looks}, {}, "settings")
        frozen = {"look": None, "until": 0.0, "done": False}

        def sh(*args, timeout=60, phone=phone, frozen=frozen, s=s):
            cmd = " ".join(str(a) for a in args)
            if "input swipe" in cmd and not frozen["done"] and phone.stack[-1][1] >= 4:
                # the screen stalls from this scroll on, for 4 seconds; the list still moves under it
                frozen["done"] = True
                frozen["look"] = ET.tostring(phone.root(), encoding="unicode")
                frozen["until"] = s.time.now + 4.0
            if "uiautomator" in cmd and frozen["look"] is not None and s.time.now < frozen["until"]:
                return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>" + frozen["look"]
                        + "UI hierchary dumped to: /dev/tty")
            return phone.sh(*args, timeout=timeout)
        s.sh = sh
        row = s.find_row("Swipe a row that holds")
        if missing:
            check(row is None, "frozen scroll: a row not on the page is still not found")
        else:
            check(row is not None and frozen["done"], "frozen scroll: the row on the page's last look found after "
                  "the screen stalled for a scroll")


def long_page_search(out):
    """A search for a row far down a long page (Plenty Core 0.35.3, Screens 53015177275 and 53040983420, sideways
    9/13: the sample's Settings has 57 rows, one scroll moved about two, and 20 scrolls stopped with Swipe a row that
    holds, row 45, just brought on screen and never looked at): found however many scrolls it takes to the page's end,
    and a row that isn't on the page is still not found."""
    base = look("sideways-weather-top.xml")
    names = [f"Row {i}" for i in range(1, 58)]
    for missing in (False, True):
        rows = list(names)
        if not missing:
            rows[44] = "Swipe a row that holds"
        # looks one row apart: a scroll (a far swipe) moves two rows
        looks = [page_of(base, "Settings", rows[i:i + 5]) for i in range(len(rows) - 4)]
        s = load_screens(out)
        phone = Phone({"settings": looks}, {}, "settings")
        s.sh = phone.sh
        row = s.find_row("Swipe a row that holds")
        if missing:
            check(row is None, "long page: a row not on it is still not found")
        else:
            check(row is not None, "long page: row 45 of 57 found, two rows a scroll")


def first_open_behind_other_app(out):
    """The speed check's first open (tools/screens-timing.sh through screens.py's pass_first_open) with another app's
    "isn't responding" in front at the start (Plenty Core 0.35.3: round 7's timing, Screens 53063699724, saw nothing
    of the sample's for over a minute and gave up at first open): Wait pressed and logged, then first open passed to
    the tab page. The app under test frozen still fails."""
    base = look("sideways-weather-top.xml")
    asking = page_of(base, "System UI isn't responding", ["Close app", "Wait"])
    for n in asking.iter("node"):
        if n.get("package") == PKG:
            n.set("package", "com.android.systemui")
    welcome = page_of(base, "Welcome", ["Let's start"])
    # the tab page: its title the tab chosen, and a Settings button (first open ends where Settings is)
    tabs = page_of(base, "Done", ["Things", "Later", "Settings"])
    for who in ("com.android.systemui", PKG):
        s = load_screens(out)
        s.shot = lambda name: None
        phone = Phone({"welcome": [welcome], "tabs": [tabs]}, {"Let's start": "tabs"}, "welcome")
        state = {"waits": 0}

        def sh(*args, timeout=60, phone=phone, state=state, who=who):
            cmd = " ".join(str(a) for a in args)
            up = state["waits"] < 3
            if up and "uiautomator" in cmd:
                return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                        + ET.tostring(asking, encoding="unicode") + "UI hierchary dumped to: /dev/tty")
            if up and "Application Not Responding" in cmd:
                return f"  mAppNotResponding: Application Not Responding: {who}"
            if up and "input tap" in cmd:
                state["waits"] += 1
                return ""
            return phone.sh(*args, timeout=timeout)
        s.sh = sh
        # 0.35.3's timing passed first open with first_open alone
        run = getattr(s, "pass_first_open", None) or (lambda mode: (s.first_open(mode), s.title(s.dump()))[1])
        got = run("normal")
        if who == PKG:
            check(got is False and any("the app froze" in p for p in s.problems),
                  f"first open behind a question: the app itself frozen fails ({s.problems[:1]})")
            continue
        logged = [r for r in s.report if "another app: Wait" in r]
        check(got == "Done" and "Let's start" in phone.taps, f"first open behind another app's question: passed to "
              f"the tab page (on {got!r}, taps {phone.taps})")
        check(len(logged) == 3, f"first open behind another app's question: each Wait in the report ({len(logged)})")


def row_under_card(s):
    """A row slid under the header's card (Plenty Core 0.35.3, Screens 53084433735, small phone at large text,
    picture 077: Through Do Not Disturb hidden under Weather pieces' card, the place dots inside its box, its middle on
    the header's words, which are narrower than the row): held back as under the header, never tapped; the row below
    the card is still free."""
    root = look("small-phone-weather-under-card.xml")
    rows = dict(s.tappables(root))
    check(s.under_header(root, rows["Through Do Not Disturb"]), "under the card: Through Do Not Disturb is under the "
          "header")
    check(not s.under_header(root, rows["Add the widget to the home screen"]), "under the card: the row below the "
          "card is free")


def two_backs(s):
    """The rerun's foot Back under the top bar's own Back (Plenty Core 0.35.5, round 2: small phone 4/9 and two
    large-text shards): tappables keeps one button per name, the top bar's, so the check tapped it and left the rerun;
    tap_lowest taps the foot's, the lowest with those words, and Next the same way."""
    root = page_of(look("sideways-weather-top.xml"), "Set-up", ["What you have"])
    app = [n for n in root.iter("node") if n.get("class") == "android.view.View"
           and n.get("bounds") == "[0,0][1920,1080]"][-1]
    for w, b in (("Back", "[31,950][940,1040]"), ("Next", "[980,950][1888,1040]")):
        ET.SubElement(app, "node", {"text": w, "class": "android.widget.Button", "package": PKG, "content-desc": "",
                                    "clickable": "true", "enabled": "true", "scrollable": "false",
                                    "checkable": "false", "checked": "false", "bounds": b})
    names = [w for w, _ in s.tappables(root)]
    check(names.count("Back") == 1, "two Backs: tappables keeps one Back, the cause of round 2's miss")
    tapped = []
    s.dump = lambda: root
    s.tap = lambda n: tapped.append(n.get("bounds"))
    s.time = type("T", (), {"sleep": staticmethod(lambda _: None), "monotonic": staticmethod(lambda: 0.0)})
    check(s.tap_lowest("Back") and tapped[-1] == "[31,950][940,1040]", "two Backs: the foot's Back is tapped, not "
          f"the top bar's ({tapped})")
    check(s.tap_lowest("Next") and tapped[-1] == "[980,950][1888,1040]", "two Backs: the foot's Next is tapped")
    check(not s.tap_lowest("Skip"), "two Backs: a button that isn't there isn't tapped")


def slow_back(out):
    """Back from a page below Settings to Settings on a slow emulator (Plenty Core 0.35.3, Screens 53084433735,
    large-text, picture 075: the Backs from Weather pieces went past Settings and out of the app): each Back shows 3 s
    after it's pressed, and the walk stops on Settings."""
    base = look("sideways-weather-top.xml")
    settings = page_of(base, "Settings", ["Weather pieces", "Your data"])
    weather = page_of(base, "My location", ["Rough location, once"])
    s = load_screens(out)
    phone = Phone({"settings": [settings], "weather": [weather]}, {}, "settings")
    phone.stack.append(["weather", 0])
    state = {"due": [], "gone": False}

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        while state["due"] and state["due"][0] <= s.time.now:
            state["due"].pop(0)
            if len(phone.stack) > 1:
                phone.stack.pop()
            else:
                state["gone"] = True
        if state["gone"]:
            if "topResumedActivity" in cmd:
                return "topResumedActivity=ActivityRecord{2 u0 com.android.launcher3/.Launcher t1}"
            if "uiautomator" in cmd:
                o = ET.fromstring(ET.tostring(look("lock-up.xml")))
                for n in o.iter("node"):
                    n.set("package", "com.android.launcher3")
                return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                        + ET.tostring(o, encoding="unicode") + "UI hierchary dumped to: /dev/tty")
            return ""
        if "input keyevent" in cmd:
            state["due"].append(s.time.now + 3.0)
            return ""
        return phone.sh(*args, timeout=timeout)
    s.sh = sh
    lost_said = []
    ok = s.settle("large-text", "Settings", (), lambda what: lost_said.append(what) or False)
    check(ok and not state["gone"] and not lost_said, f"slow Back: stopped on Settings, still in the app "
          f"({'left the app' if state['gone'] else 'in the app'}, {lost_said[:1]})")


def pull_inside_list(out):
    """The page's end pulls when the side margin is outside the list (Plenty Core 0.35.3, Screens 53103994719, small
    phone at large text, 4/13: 12 pulls in the margin moved nothing, and Weather pieces' last three rows, passed under
    the card on the way down, were seen, never walked): a drag that begins left of the rows moves nothing here, and
    the row passed on the way down is still brought out and walked."""
    base = look("sideways-weather-top.xml")
    hidden = "Through Do Not Disturb"

    def with_row(root, top):
        app = [n for n in root.iter("node") if n.get("class") == "android.view.View"
               and n.get("bounds") == "[0,0][1920,1080]"][-1]
        ET.SubElement(app, "node", {"text": hidden, "class": "android.widget.Button", "package": PKG,
                                    "content-desc": "", "clickable": "true", "enabled": "true", "scrollable": "false",
                                    "checkable": "false", "checked": "false",
                                    "bounds": f"[31,{top}][1888,{top + 126}]"})
        return root
    # 9 looks one pull apart; the walk down takes the even ones, so the row, under Android's gesture bar in look 6 and
    # gone in look 8, is in sight only in look 7: one pull from the page's end
    looks = []
    for k in range(9):
        root = page_of(base, "Pulled page", [f"Row {k}"] if k % 2 == 0 else [])
        if k == 6:
            with_row(root, 1000)
        if k == 7:
            with_row(root, 520)
        looks.append(root)
    s = load_screens(out)
    phone = Phone({"pulled": looks}, {}, "pulled")

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        if "input swipe" in cmd and int(cmd.split("input swipe", 1)[1].split()[0]) < 24:
            # left of the list's rows (they begin at 31): nothing takes the drag
            return ""
        return phone.sh(*args, timeout=timeout)
    s.sh = sh
    s.explore("sideways", ["Settings", "Pulled page"], 2, set(), ("Settings", "Pulled page"), ("Settings",),
              (("Settings", "Pulled page"),))
    walked = {w.rsplit(" › ", 1)[-1] for w in s.walked if w.startswith("sideways: Settings › Pulled page › ")}
    check(hidden in walked, f"pull inside the list: {hidden} brought out and walked")
    left = s.unwalked("sideways")
    check(not left, f"pull inside the list: nothing seen and never walked ({left[:3]})")
    check(any("pulled again inside the list" in r for r in s.report), "pull inside the list: the report says so")


def step_up_from_end(out):
    """Rows passed under the header on the way down, brought back by stepping up from the page's end (Plenty Core
    0.35.4, Screens 53170669793, large text on a normal phone, 4/13, this job's last look at Weather pieces): the
    header (the place, its temperature in large words, the place dots) reaches 410 of the screen's 640, and the list's
    rows show only below it; a drag that begins on the header, or in the margin left of the rows, moves nothing, and
    the header's words change with every look, so a pull that moved nothing looked as if it had. Rough location, once
    and Through Do Not Disturb, seen and passed on the way down, must be walked, with nothing "seen, never walked"."""
    end = look("large-text-weather-end.xml")
    top_of_list, bottom = 410, 640
    # the list's rows from Open Alerts to the last line, as the page lays them out at large text (56 to 73 px, 12
    # apart), placed so that at the page's end What was shared in is where this job's look has it (418)
    names = ["Open Alerts", "Play", "Pick on a map", "Rough location, once", "Through Do Not Disturb",
             "Add the widget to the home screen", "What was shared in", "A notice with Open radar"]
    heights = [56, 56, 56, 56, 56, 73, 56, 73]
    tops, y = [], 0
    for hgt in heights:
        tops.append(y)
        y += hgt + 12
    # how far the list is scrolled: most at the page's end
    most = tops[names.index("What was shared in")] - 418 + top_of_list
    state = {"at": most, "looks": 0, "opened": None}
    app = [n for n in end.iter("node") if n.get("class") == "android.view.View"
           and n.get("bounds") == "[0,0][320,640]"][-1]
    rows = [n for n in app if (n.get("bounds") or "").startswith("[12,")]
    header = [n for n in app if n not in rows]
    temp = [n for n in header if words(n).startswith("33°")][0]

    def drawn():
        """The page's look at the list's place: the header as the job saw it, its words a second on each time, and
        the rows below it (a row whose top is under the header is gone from Android's tree, as in the job's look)."""
        o = ET.fromstring(ET.tostring(end))
        host = [n for n in o.iter("node") if n.get("class") == "android.view.View"
                and n.get("bounds") == "[0,0][320,640]"][-1]
        for c in list(host):
            host.remove(c)
        for n in header:
            c = ET.fromstring(ET.tostring(n))
            if n is temp:
                c.set("text", f"{words(n)} Updated {state['looks']} s ago")
                c.set("content-desc", "")
            host.append(c)
        for name, t, hgt in zip(names, tops, heights):
            at = t - state["at"] + top_of_list
            if top_of_list <= at < bottom:
                ET.SubElement(host, "node", {"text": name, "class": "android.widget.Button", "package": PKG,
                                             "content-desc": "", "clickable": "true", "enabled": "true",
                                             "scrollable": "false", "checkable": "false", "checked": "false",
                                             "bounds": f"[12,{at}][309,{at + hgt}]"})
        state["looks"] += 1
        return o

    other = page_of(look("sideways-weather-top.xml"), "Opened page", [])

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        if "uiautomator" in cmd:
            root = other if state["opened"] else drawn()
            return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                    + ET.tostring(root, encoding="unicode") + "UI hierchary dumped to: /dev/tty")
        if "input swipe" in cmd:
            x1, y1, x2, y2 = (int(v) for v in cmd.split("input swipe", 1)[1].split()[:4])
            if state["opened"] or x1 < 12 or y1 < top_of_list:
                # on the header or left of the list: nothing takes the drag
                return ""
            state["at"] = max(0, min(most, state["at"] - (y2 - y1)))
            return ""
        if "input tap" in cmd:
            x, y_ = (int(v) for v in cmd.split("input tap", 1)[1].split()[:2])
            if state["opened"]:
                if y_ < 189:
                    state["opened"] = None
                return ""
            if y_ >= top_of_list:
                # a row opens a page of its own; the header takes a tap on it (nothing here opens from there)
                hit = [n for n in drawn().iter("node") if n.get("clickable") == "true"
                       for b in [boxes(n)] if b[1] >= top_of_list and b[0] <= x < b[2] and b[1] <= y_ < b[3]]
                if hit:
                    state["opened"] = words(hit[-1])
            return ""
        if "input keyevent" in cmd:
            state["opened"] = None
            return ""
        return phone.sh(*args, timeout=timeout)

    s = load_screens(out)
    s.current[0] = "large-text"
    phone = Phone({"p": [drawn()]}, {}, "p", size=(320, 640))
    s.sh = sh
    path = ["Settings", "Weather pieces"]
    # what this shard walked before the page's end, and the two rows it saw on the way down and passed
    done = {("My location", w) for w in ("Canberra", "Cairns", "London, showing", "London. Your places", "Open Alerts",
                                         "Play", "Pick on a map", "Add the widget to the home screen",
                                         "What was shared in", "A notice with Open radar")}
    for w in ("Rough location, once", "Through Do Not Disturb"):
        s.rows_seen[f"large-text: Settings › Weather pieces › {w}"] = None
    s.explore("large-text", path, 2, done, ("Settings", "Weather pieces"), ("Settings",),
              (("Settings", "Weather pieces"),))
    walked = {w.rsplit(" › ", 1)[-1] for w in s.walked if w.startswith("large-text: Settings › Weather pieces › ")}
    for w in ("Rough location, once", "Through Do Not Disturb"):
        check(w in walked, f"step up from the end: {w} walked")
    left = s.unwalked("large-text")
    check(not left, f"step up from the end: nothing seen and never walked ({left[:3]})")
    check(any("stepping up from the page's end" in r for r in s.report), "step up from the end: the report says so")
    # the sweep to the page's top: its swipe from the screen's middle (320) would begin on the header, so it begins
    # on the rows in sight, and the header's changing words aren't taken for the list moving
    state["at"], state["opened"] = most, None
    check(not s.list_moved(drawn(), drawn()), "header's words: two looks a second apart aren't the list moving")
    s.dump()
    s.scroll_to_top()
    check(state["at"] == 0, f"header over the middle: the sweep to the top reaches it (left {state['at']} px down)")


def swipe_off_rows(out):
    """A swipe never begins on a row (Plenty Core 0.35.4, round 2's large-text 4/13, Screens 53203558639): first open's
    privacy step at large text on a normal phone is cards of words with nothing to tap, then Read the full privacy
    policy (which opens the browser) and I agree, carry on below them. With the swipe moved onto the list's rows
    whenever they sat below the screen's middle, the second scroll began on Read the full privacy policy, the browser
    came in front, and the walk never got past first open ("no Settings button on the main screen", four times). The
    swipe must begin where it always has, and first open must get to the main screen without leaving the app."""
    frame = look("large-text-weather-end.xml")

    def page(nodes_):
        o = ET.fromstring(ET.tostring(frame))
        host = [n for n in o.iter("node") if n.get("class") == "android.view.View"
                and n.get("bounds") == "[0,0][320,640]"][-1]
        for c in list(host):
            host.remove(c)
        for cls, (x0, y0, x1, y1), w in nodes_:
            ET.SubElement(host, "node", {"text": w, "class": cls, "package": PKG, "content-desc": "",
                                         "clickable": "true" if cls.endswith("Button") else "false",
                                         "enabled": "true", "scrollable": "false", "checkable": "false",
                                         "checked": "false", "bounds": f"[{x0},{y0}][{x1},{y1}]"})
        return o
    text, button = "android.widget.TextView", "android.widget.Button"
    read, agree = "Read the full privacy policy", "I agree, carry on"
    looks = [
        page([(text, (20, 40, 300, 140), "Your privacy, in plain words"),
              (text, (20, 225, 300, 425), "It stays on your phone"), (text, (20, 441, 300, 600), "No ads, no tracking")]),
        page([(text, (20, 20, 300, 200), "It stays on your phone"), (text, (20, 216, 300, 376), "No ads, no tracking"),
              (text, (20, 392, 300, 544), "Nothing leaves without you"), (button, (20, 560, 300, 610), read)]),
        page([(text, (20, 100, 300, 280), "Nothing leaves without you"), (button, (20, 300, 300, 350), read),
              (button, (20, 380, 300, 430), agree)]),
    ]
    main = page([(text, (20, 40, 300, 140), "Plenty sample"), (button, (240, 24, 300, 80), "Settings")])
    s = load_screens(out)
    s.current[0] = "large-text"
    phone = Phone({"first": looks, "main": [main]}, {agree: "main", read: None}, "first", size=(320, 640))
    away = [False]

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        if away[0]:
            if "topResumedActivity" in cmd:
                return "topResumedActivity=ActivityRecord{2 u0 com.android.browser/.Browser t3}"
            if "uiautomator" in cmd:
                return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?><hierarchy rotation=\"0\"/>"
                        "UI hierchary dumped to: /dev/tty")
            return ""
        if "input swipe" in cmd:
            x1, y1 = (int(v) for v in cmd.split("input swipe", 1)[1].split()[:2])
            n = phone.node_at(x1, y1)
            if n is not None and words(n) == read:
                # a drag begun on the link, taken for a tap on it: the browser in front
                away[0] = True
                return ""
            # any other swipe moves the page one look (the long cards: one swipe brings the link, the next I agree)
            y2 = int(cmd.split("input swipe", 1)[1].split()[3])
            name, at = phone.stack[-1]
            phone.stack[-1][1] = max(0, min(len(phone.pages[name]) - 1, at + (1 if y2 < y1 else -1)))
            return ""
        return phone.sh(*args, timeout=timeout)
    s.sh = sh
    s.first_open("large-text")
    check(not away[0], "swipe off rows: no swipe began on Read the full privacy policy (the browser never came in front)")
    check("Settings" in dict(s.tappables(s.dump())), "swipe off rows: first open got to the main screen at large text")


def back_from_other_app(out):
    """Back from another app, the walk's swipes never tap the row that left (Plenty Core 0.35.4, round 2's self-test,
    Screens 53203569254: Make it yours › Widgets, tiles and shortcuts, Weather pieces › Through Do Not Disturb and the
    Switching guide's Open contacts.google.com each "went away", then "lost its place 40 times"). A page whose only row
    is the one that leaves the app (Android's own page in front), below long words: the row is walked once, the app
    brought back, the page swept from its top, and no swipe begins on that row, which would take the walk away again."""
    frame = look("large-text-weather-end.xml")
    leave = "Add the widget to the home screen"
    o = ET.fromstring(ET.tostring(frame))
    host = [n for n in o.iter("node") if n.get("class") == "android.view.View"
            and n.get("bounds") == "[0,0][320,640]"][-1]
    for c in list(host):
        host.remove(c)
    for cls, (x0, y0, x1, y1), w in (("android.widget.Button", (4, 24, 60, 80), "Back"),
                                      ("android.widget.TextView", (60, 24, 300, 80), "Widgets, tiles and shortcuts"),
                                      ("android.widget.TextView", (20, 96, 300, 480), "Ways to reach the app without "
                                                                                     "opening it, in long words"),
                                      ("android.widget.Button", (12, 500, 309, 560), leave)):
        ET.SubElement(host, "node", {"text": w, "class": cls, "package": PKG, "content-desc": "",
                                     "clickable": "true" if cls.endswith("Button") else "false", "enabled": "true",
                                     "scrollable": "false", "checkable": "false", "checked": "false",
                                     "bounds": f"[{x0},{y0}][{x1},{y1}]"})
    s = load_screens(out)
    s.current[0] = "normal"
    phone = Phone({"widgets": [o]}, {leave: None}, "widgets", size=(320, 640))
    away = [False]
    left = [0]
    other = look("lock-up.xml")

    def sh(*args, timeout=60):
        cmd = " ".join(str(a) for a in args)
        if away[0]:
            if "topResumedActivity" in cmd:
                return "topResumedActivity=ActivityRecord{2 u0 com.android.launcher3/.Launcher t1}"
            if "uiautomator" in cmd:
                x = ET.fromstring(ET.tostring(other))
                for n in x.iter("node"):
                    n.set("package", "com.android.launcher3")
                return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                        + ET.tostring(x, encoding="unicode") + "UI hierchary dumped to: /dev/tty")
            if "input keyevent" in cmd or "am start" in cmd or "monkey" in cmd:
                away[0] = False
            return ""
        if "input swipe" in cmd or "input tap" in cmd:
            x1, y1 = (int(v) for v in cmd.split("input ", 1)[1].split()[1:3])
            n = phone.node_at(x1, y1)
            if n is not None and words(n) == leave:
                # a tap on the row, or a drag begun on it taken for one: Android's own page in front
                away[0] = True
                left[0] += 1
                if "input tap" in cmd:
                    phone.taps.append(leave)
                return ""
        return phone.sh(*args, timeout=timeout)
    s.sh = sh
    s.explore("normal", ["Settings", "Widgets"], 2, set(), ("Settings", "Widgets"), ("Settings",),
              (("Settings", "Widgets"),))
    gone = [p for p in s.problems if "went away" in p or "lost its place" in p]
    check(left[0] == 1, f"back from another app: the row that leaves was tapped once, no swipe began on it ({left[0]})")
    check(not gone, f"back from another app: the walk never lost its place ({gone[:2]})")
    check(any(w.endswith(leave) for w in s.walked), "back from another app: the row was walked")


def other_app_not_responding(out):
    """Android's "isn't responding" about another app (its permission controller, Plenty Core 0.35.3: over the join
    check's camera question, small-phone+large-text 6/13, Screens 52951039782): Wait is pressed and logged each time
    and the walk carries on once it's gone; still asking after the set time is a problem; the app under test frozen
    is a problem at once."""
    base = look("sideways-weather-top.xml")
    asking = page_of(base, "Permission controller isn't responding", ["Close app", "Wait"])
    for n in asking.iter("node"):
        if n.get("package") == PKG:
            n.set("package", "com.google.android.permissioncontroller")
    page = page_of(base, "Join Plenty Connect", ["Scan the QR code", "Paste"])
    for who, waits, most in (("com.google.android.permissioncontroller", 2, None),
                             ("com.google.android.permissioncontroller", None, 30), (PKG, None, None)):
        s = load_screens(out)
        phone = Phone({"join": [page]}, {}, "join")
        state = {"waits": 0}

        def sh(*args, timeout=60, phone=phone, state=state, waits=waits, who=who):
            cmd = " ".join(str(a) for a in args)
            up = waits is None or state["waits"] < waits
            if up and "uiautomator" in cmd:
                return ("<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>"
                        + ET.tostring(asking, encoding="unicode") + "UI hierchary dumped to: /dev/tty")
            if up and "Application Not Responding" in cmd:
                return f"  mAppNotResponding: Application Not Responding: {who}"
            if up and "input tap" in cmd:
                state["waits"] += 1
                return ""
            return phone.sh(*args, timeout=timeout)
        s.sh = sh
        what = f"{who} frozen" + (f", gone after {waits} Waits" if waits else ", never gone")
        got = s.wait_out_others(most) if most else s.wait_out_others()
        froze = [p for p in s.problems if "isn't responding" in p]
        if who == PKG:
            check(not got and any("the app froze" in p for p in froze), f"{what}: a problem at once ({froze[:1]})")
            continue
        logged = [r for r in s.report if "another app: Wait" in r]
        check(len(logged) == state["waits"] and logged, f"{what}: each Wait in the report ({len(logged)} of "
              f"{state['waits']})")
        if waits:
            check(got and not froze, f"{what}: waited out, the walk carries on, no problem ({froze[:1]})")
        else:
            check(not got and any("didn't recover" in p for p in froze), f"{what}: a problem after {most} s ({froze[:1]})")


def main():
    with tempfile.TemporaryDirectory() as out:
        s = load_screens(out)
        weather_end(s)
        s2 = load_screens(out)
        your_places_end(s2)
        s3 = load_screens(out)
        app_lock(s3)
        contrast(s3)
        contrast_on_top(s3)
        contrast_under_bar(s3)
        contrast_real_looks(s3)
        contrast_still_fails(s3)
        contrast_chosen_swatch(s3)
        words_past_box(s3)
        why_gone(s3)
        five_shards(s3)
        s4 = load_screens(out)
        settings_one_still_scroll(s4)
        adb_glitch(load_screens(out), out)
        squeezed_pixels(load_screens(out), out)
        other_shards_rows(load_screens(out))
        leave_app_both_orders(out)
        leave_after_end_pulls(out)
        frozen_scroll(out)
        long_page_search(out)
        first_open_behind_other_app(out)
        row_under_card(load_screens(out))
        two_backs(load_screens(out))
        slow_back(out)
        pull_inside_list(out)
        step_up_from_end(out)
        swipe_off_rows(out)
        back_from_other_app(out)
        other_app_not_responding(out)
    if failures:
        print(f"{len(failures)} failed")
        sys.exit(1)
    print("every offline check passed")


if __name__ == "__main__":
    main()
