#!/usr/bin/env bash
# The speed check (Plenty Standard §0b.1; moved into Plenty Core 0.34.1 from Plenty Talk's tools/screens_timing.sh,
# Declan's TF-02 and TF-03), shared by every app through app-screens.yml's `timing` input: on the emulator, with the
# app filled with its made-up data, how long it takes to show its first frame (cold, and coming back after Back) and
# to switch tabs. The times go to the job's summary, and the check fails above the limits:
#   a warm first frame (coming back after Back) over 1,000 ms, or a tab switch over 300 ms.
# The cold start is reported, not limited (the emulator draws in software).
#
# The app logs "time: first frame <ms> ms" (its start), "time: back <ms> ms" (coming back) and "time: tab <ms> ms"
# (a tab chosen), each once the frame after it is drawn: plenty_ui::timing with plenty_ui::timing_glue!. The first
# frame is timed from Android's START line to that line, both read from the log's own clock. An app that logs none
# of them fails, saying so.
#
#   screens-timing.sh <package>
#
# PLENTY_TIMING_SEED   what the app is opened with first (its plenty_open), to fill it with made-up data: Talk's
#                      "seed:1500:2000"; "" or "-" opens it plainly
# PLENTY_TIMING_READY  the app's log line (a pattern) that says the data is in (default "time: lists filled"); waited
#                      for after the seed and after each start, when there's a seed
# PLENTY_TIMING_TABS   the tabs to time, by their words, space separated, each a button in the lowest quarter (all must
#                      be there); "" finds them on the screen (the bottom bar: checkable buttons side by side in the
#                      lowest quarter, three to six)
# PLENTY_TIMING_GRANT  permissions granted first, as plain names (READ_CONTACTS POST_NOTIFICATIONS)
set -euo pipefail
pkg="${1:?the package of the app}"
seed="${PLENTY_TIMING_SEED:-}"
[ "$seed" = "-" ] && seed=""
ready="${PLENTY_TIMING_READY:-time: lists filled}"
warm_limit=1000
tab_limit=300
summary="${GITHUB_STEP_SUMMARY:-/dev/stdout}"
act="$(adb shell cmd package resolve-activity --brief "$pkg" | tail -1 | tr -d '\r')"
fail=0

for p in ${PLENTY_TIMING_GRANT:-} POST_NOTIFICATIONS; do
  adb shell pm grant "$pkg" "android.permission.$p" 2>/dev/null || true
done

# waits up to $2 seconds for a log line matching $1; prints it
wait_line() {
  local pattern="$1" secs="$2" line=""
  for _ in $(seq 1 $((secs * 2))); do
    line="$(adb logcat -d -v epoch | grep -E "$pattern" | tail -1 || true)"
    if [ -n "$line" ]; then
      echo "$line"
      return 0
    fi
    sleep 0.5
  done
  return 1
}

# the epoch time (ms) a log line was written
at_ms() { awk '{ printf "%d", $1 * 1000 }' <<<"$1"; }

# after a start: the data in (with a seed), or a moment for the app to settle
settled() {
  if [ -n "$seed" ]; then
    wait_line "$ready" 60 >/dev/null || true
  fi
  sleep 2
}

# no made-up data to open it with: its first open is passed the way the screens walk passes it (the plain choice
# each time, tools/screens.py's first_open), so it's on its main screen and its tabs (Plenty Core 0.35.0: the
# sample's own timing, Core's baseline). Nothing is tapped when the app is on its main screen already.
# Another app's "isn't responding" in front (Android's System UI or Permission controller) is waited out first, each Wait
# logged, and the app is given up to 60 s to draw something to tap (screens.py's pass_first_open; round 7's timing,
# Screens 53063699724, saw nothing of the sample's for over a minute). None of this is inside a measured time: the
# starts are timed from Android's START line to the app's own "time:" line. The app under test frozen, or another
# app's question still up after 2 minutes, fails the check.
screens_py() {
  python3 -I - "$(dirname "$0")/screens.py" "$pkg" "$1" <<'PY'
import importlib.util, sys, tempfile
path, pkg, what = sys.argv[1], sys.argv[2], sys.argv[3]
sys.argv = ["screens.py", pkg, tempfile.mkdtemp()]
spec = importlib.util.spec_from_file_location("screens_walk", path)
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)
s.shot = lambda name: None
s.current[0] = "normal"
if what == "first-open":
    got = s.pass_first_open("normal")
    if got is False:
        sys.exit(3)
    print("first open passed: on", got or "a page with no title")
elif not s.wait_out_others():
    sys.exit(3)
PY
}
pass_first_open() {
  local rc=0
  screens_py first-open || rc=$?
  if [ "$rc" = 3 ]; then
    echo "first open: the app froze, or another app's \"isn't responding\" never went (above)"
    exit 1
  fi
}
wait_others() {
  local rc=0
  screens_py others || rc=$?
  if [ "$rc" = 3 ]; then
    echo "the tabs: the app froze, or another app's \"isn't responding\" never went (above)"
    exit 1
  fi
}

# the made-up data, past first open (only a debug build takes it)
adb logcat -c
if [ -n "$seed" ]; then
  adb shell am start -n "$act" --es plenty_open "$seed" >/dev/null
  wait_line "$ready" 240 >/dev/null || { echo "the app never said its made-up data was in ($ready)"; exit 1; }
else
  adb shell am start -n "$act" >/dev/null
  sleep 8
  pass_first_open
fi
sleep 3

# one start: the ms from Android's START to the app's first drawn frame
start_ms() {
  adb logcat -c
  adb shell am start -n "$act" >/dev/null
  local start frame
  start="$(wait_line "START u0 .*${pkg}/" 20)" || return 1
  frame="$(wait_line 'time: (first frame|back) [0-9]+ ms' 30)" || return 1
  echo $(($(at_ms "$frame") - $(at_ms "$start")))
}

median() { sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }'; }

cold=()
for _ in 1 2 3; do
  adb shell am force-stop "$pkg"
  sleep 2
  cold+=("$(start_ms || echo 99999)")
  settled
done
warm=()
warm_lines=""
for _ in 1 2 3; do
  adb shell input keyevent BACK
  sleep 3
  warm+=("$(start_ms || echo 99999)")
  settled
  # the app's own times for this start (how the first frame's time is made up)
  warm_lines="$(adb logcat -d | grep -oE 'time: .*' | head -12 || true)"
done
cold_m="$(printf '%s\n' "${cold[@]}" | median)"
warm_m="$(printf '%s\n' "${warm[@]}" | median)"
if [ "$cold_m" = 99999 ] && [ "$warm_m" = 99999 ]; then
  echo "the app logs no \"time: first frame <ms> ms\" or \"time: back <ms> ms\" (plenty_ui::timing, Standard §0b.1)"
  fail=1
fi

# the tabs: their middles, from a look at the screen. A tab is a node the screens walk would tap (clickable, or one of
# Android's button classes: Slint's tabs reach Android as checkable buttons that aren't always marked clickable) in
# the lowest quarter. The look is taken again, up to 6 times, while it's empty or has no tabs yet (the sample's first
# timing run, Plenty Core 0.35.0 round 1, found none in one look though its bar was on screen). With
# PLENTY_TIMING_TABS, every tab named must be found, or the check fails saying which. The tab chosen now comes last
# (the sample opens on its third), so every tap changes the tab.
# an app that shows its first open again on every start (the sample keeps no "first open done": round 2's timing
# found nothing at the bottom after the starts, Screens 52154434956) is past it again first
[ -n "$seed" ] || pass_first_open
look="${RUNNER_TEMP:-/tmp}/plenty-timing.xml"
places=()
# up to 30 s for the tabs themselves (15 looks, 2 s apart; another app's question in front waited out between looks).
# Only this look for the tabs waits: no measured time (the starts above, each tab switch below) includes it
for k in $(seq 1 15); do
  [ "$k" = 1 ] || wait_others
  adb exec-out uiautomator dump /dev/tty > "$look" 2>/dev/null || true
  if ! grep -q '</hierarchy>' "$look"; then
    adb shell uiautomator dump /sdcard/plenty-timing.xml >/dev/null 2>&1 || true
    adb shell cat /sdcard/plenty-timing.xml > "$look" 2>/dev/null || true
    adb shell rm -f /sdcard/plenty-timing.xml
  fi
  mapfile -t places < <(python3 -I - "$look" "$pkg" "${PLENTY_TIMING_TABS:-}" <<'EOF'
import re, sys
import xml.etree.ElementTree as ET
path, pkg, wanted = sys.argv[1], sys.argv[2], sys.argv[3].split()
try:
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    # from adb exec-out, uiautomator's "UI hierchary dumped to: /dev/tty" follows the tree
    root = ET.fromstring(text[text.find("<?xml") if "<?xml" in text else 0:text.rindex("</hierarchy>") + 12])
except (ET.ParseError, OSError, ValueError):
    sys.exit(0)
def box(n):
    m = re.findall(r"\d+", n.get("bounds") or "")
    return tuple(int(v) for v in m) if len(m) == 4 else None
BUTTONS = ("android.widget.Button", "android.widget.CheckBox", "android.widget.Switch", "android.widget.RadioButton",
           "android.widget.ToggleButton", "android.widget.ImageButton")
nodes = [n for n in root.iter("node") if n.get("package") == pkg and box(n)]
words = lambda n: (n.get("text") or n.get("content-desc") or "").strip()
h = max(box(n)[3] for n in nodes) if nodes else 0
low = [n for n in nodes if box(n)[1] >= h * 0.75 and words(n)
       and (n.get("clickable") == "true" or n.get("checkable") == "true" or (n.get("class") or "") in BUTTONS)]
if wanted:
    found = {}
    for n in low:
        if words(n) in wanted and (words(n) not in found or box(n)[1] > box(found[words(n)])[1]):
            found[words(n)] = n
    if len(found) < len(wanted):
        print("missing " + ", ".join(w for w in wanted if w not in found) + "; at the bottom: "
              + (", ".join(f"{words(n)} ({(n.get('class') or '').split('.')[-1]}, clickable {n.get('clickable')}, "
                           f"checkable {n.get('checkable')})" for n in low) or "nothing"))
        sys.exit(0)
    tabs = [(w, found[w]) for w in wanted]
else:
    rows = {}
    for n in low:
        if n.get("checkable") == "true":
            rows.setdefault(box(n)[3] // 12, []).append(n)
    best = max(rows.values(), key=len, default=[])
    tabs = [(words(n), n) for n in sorted(best, key=lambda n: box(n)[0])] if 3 <= len(best) <= 6 else []
for w, n in tabs:
    b = box(n)
    print(f"{(b[0] + b[2]) // 2} {(b[1] + b[3]) // 2} {'*' if n.get('checked') == 'true' else '-'} {w}")
EOF
)
  if [ "${#places[@]}" -gt 0 ] && [[ "${places[0]}" != missing* ]]; then break; fi
  sleep 2
done
# what the last look held, when the tabs weren't found: each app's words on the screen, and a picture beside the look
# (the timing job keeps both), so the next failure says what was in front
what_was_there() {
  adb exec-out screencap -p > "${RUNNER_TEMP:-/tmp}/plenty-timing.png" 2>/dev/null || true
  echo "the last look, by app (kept as plenty-timing.xml and plenty-timing.png):"
  python3 -I - "$look" <<'LOOK' || true
import sys
import xml.etree.ElementTree as ET
text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
if "</hierarchy>" not in text:
    print("  no look at all")
    sys.exit(0)
root = ET.fromstring(text[text.find("<?xml") if "<?xml" in text else 0:text.rindex("</hierarchy>") + 12])
by = {}
for n in root.iter("node"):
    w = (n.get("text") or n.get("content-desc") or "").strip()
    by.setdefault(n.get("package") or "?", []).append(w)
for pkg, ws in by.items():
    said = [w for w in ws if w]
    print(f"  {pkg}: {len(ws)} nodes; words: {', '.join(said[:12]) or 'none'}")
LOOK
}
if [ "${#places[@]}" -gt 0 ] && [[ "${places[0]}" == missing* ]]; then
  echo "the tabs named (PLENTY_TIMING_TABS: ${PLENTY_TIMING_TABS:-}) aren't all on the screen: ${places[0]}"
  what_was_there
  exit 1
fi
[ "${#places[@]}" -gt 0 ] || { echo "no tabs found at the bottom"; what_was_there; exit 1; }
names=()
chosen=0
declare -A pos tab_times
for line in "${places[@]}"; do
  read -r x y mark name <<<"$line"
  if [ "$mark" = "*" ]; then
    chosen="${#names[@]}"
    echo "$name at $x,$y (chosen now)"
  else
    echo "$name at $x,$y"
  fi
  names+=("$name")
  pos[$name]="$x $y"
done
# from the tab after the one chosen now, round to it, so every tap changes the tab
order=("${names[@]:$((chosen + 1))}" "${names[@]:0:$((chosen + 1))}")
for _ in 1 2 3; do
  for tab in "${order[@]}"; do
    adb logcat -c
    # shellcheck disable=SC2086
    adb shell input tap ${pos[$tab]}
    line="$(wait_line 'time: tab [0-9]+ ms' 10)" || line="time: tab 99999 ms"
    ms="$(grep -oE 'tab [0-9]+' <<<"$line" | grep -oE '[0-9]+')"
    tab_times[$tab]="${tab_times[$tab]:-} $ms"
    sleep 1.5
  done
done

{
  echo "### Timing: ${pkg}${seed:+ (made-up data: $seed)}"
  echo
  echo "| What | Each (ms) | Median (ms) | Limit (ms) |"
  echo "|---|---|---|---|"
  echo "| Cold start, first frame | ${cold[*]} | $cold_m | (reported) |"
  echo "| Back, then open (warm), first frame | ${warm[*]} | $warm_m | $warm_limit |"
} >>"$summary"
if [ "$warm_m" -gt "$warm_limit" ]; then
  echo "warm first frame $warm_m ms is over $warm_limit ms"
  fail=1
fi
for tab in "${names[@]}"; do
  # shellcheck disable=SC2086
  m="$(printf '%s\n' ${tab_times[$tab]} | median)"
  echo "| Switch to $tab | ${tab_times[$tab]} | $m | $tab_limit |" >>"$summary"
  if [ "$m" -gt "$tab_limit" ]; then
    if [ "$m" = 99999 ]; then
      echo "switching to $tab: the app logged no \"time: tab <ms> ms\" (plenty_ui::timing, Standard §0b.1)"
    else
      echo "switching to $tab took $m ms, over $tab_limit ms"
    fi
    fail=1
  fi
done
{
  echo
  echo "The app's own times on the last warm start:"
  echo
  echo '```'
  echo "${warm_lines:-none}"
  echo '```'
  echo
} >>"$summary"
echo "cold: ${cold[*]} (median $cold_m); warm: ${warm[*]} (median $warm_m)"
for tab in "${names[@]}"; do echo "tab $tab: ${tab_times[$tab]}"; done
exit "$fail"
