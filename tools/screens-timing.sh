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
# PLENTY_TIMING_TABS   the tabs to time, by their words, space separated; "" finds them on the screen (the bottom bar:
#                      checkable buttons side by side in the lowest quarter, three to six)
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

# the made-up data, past first open (only a debug build takes it)
adb logcat -c
if [ -n "$seed" ]; then
  adb shell am start -n "$act" --es plenty_open "$seed" >/dev/null
  wait_line "$ready" 240 >/dev/null || { echo "the app never said its made-up data was in ($ready)"; exit 1; }
else
  adb shell am start -n "$act" >/dev/null
  sleep 8
  # no made-up data to open it with: its first open is passed the way the screens walk passes it (the plain choice
  # each time, tools/screens.py's first_open), so the starts below open on its main screen and its tabs (Plenty Core
  # 0.35.0: the sample's own timing, Core's baseline)
  python3 -I - "$(dirname "$0")/screens.py" "$pkg" <<'PY' || true
import importlib.util, sys, tempfile
path, pkg = sys.argv[1], sys.argv[2]
sys.argv = ["screens.py", pkg, tempfile.mkdtemp()]
spec = importlib.util.spec_from_file_location("screens_walk", path)
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)
s.shot = lambda name: None
s.current[0] = "normal"
s.first_open("normal")
print("first open passed: on", s.title(s.dump()) or "a page with no title")
PY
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

# the tabs: their middles, from one look at the screen
adb shell uiautomator dump /sdcard/plenty-timing.xml >/dev/null
adb shell cat /sdcard/plenty-timing.xml > "${RUNNER_TEMP:-/tmp}/plenty-timing.xml"
adb shell rm -f /sdcard/plenty-timing.xml
mapfile -t places < <(python3 -I - "${RUNNER_TEMP:-/tmp}/plenty-timing.xml" "$pkg" "${PLENTY_TIMING_TABS:-}" <<'EOF'
import re, sys
import xml.etree.ElementTree as ET
path, pkg, wanted = sys.argv[1], sys.argv[2], sys.argv[3].split()
try:
    root = ET.parse(path).getroot()
except (ET.ParseError, OSError):
    sys.exit(0)
def box(n):
    m = re.findall(r"\d+", n.get("bounds") or "")
    return tuple(int(v) for v in m) if len(m) == 4 else None
nodes = [n for n in root.iter("node") if n.get("package") == pkg and box(n)]
words = lambda n: (n.get("text") or n.get("content-desc") or "").strip()
if wanted:
    found = {}
    for n in nodes:
        if words(n) in wanted and n.get("clickable") == "true":
            found[words(n)] = n
    tabs = [(w, found[w]) for w in wanted if w in found]
else:
    h = max(box(n)[3] for n in nodes) if nodes else 0
    low = [n for n in nodes if n.get("checkable") == "true" and words(n) and box(n)[1] >= h * 0.75]
    rows = {}
    for n in low:
        rows.setdefault(box(n)[3] // 12, []).append(n)
    best = max(rows.values(), key=len, default=[])
    tabs = [(words(n), n) for n in sorted(best, key=lambda n: box(n)[0])] if 3 <= len(best) <= 6 else []
for w, n in tabs:
    b = box(n)
    print(f"{(b[0] + b[2]) // 2} {(b[1] + b[3]) // 2} {w}")
EOF
)
[ "${#places[@]}" -gt 0 ] || { echo "no tabs found at the bottom"; exit 1; }
names=()
declare -A pos tab_times
for line in "${places[@]}"; do
  read -r x y name <<<"$line"
  echo "$name at $x,$y"
  names+=("$name")
  pos[$name]="$x $y"
done
# the app opens on its first tab: start from the next one, so every tap changes the tab
order=("${names[@]:1}" "${names[0]}")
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
