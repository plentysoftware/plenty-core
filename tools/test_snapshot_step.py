#!/usr/bin/env python3
"""The clean emulator snapshot step in app-screens.yml, offline (Plenty Core 0.35.4).

Talk's Screens 53168088409 (1 Jan 2027) hung in that step for the walk's whole 90 minutes: the emulator runner's
"adb emu kill" printed "OK: killing emulator, bye bye" and never came back. The step now has its own limit, its
script closes the emulator itself with limits and tries once more from a cold boot, and a step after it says plainly
that the snapshot wasn't made. This checks the workflow still says all of that, and runs the step's own script
against a made-up emulator (made-up adb, pgrep, pkill and emulator in a folder of their own) three ways: it closes
the first time, it hangs once, and it hangs twice.

    python3 tools/test_snapshot_step.py
"""

import os
import re
import subprocess
import sys
import tempfile
import textwrap

HERE = os.path.dirname(os.path.abspath(__file__))
WORKFLOW = os.path.join(HERE, "..", ".github", "workflows", "app-screens.yml")
SNAPSHOT = "      - name: The clean emulator snapshot (only when it isn't cached yet)\n"
SCRIPT = "      - name: The clean emulator snapshot's script\n"
HUNG = "      - name: The clean emulator snapshot wasn't made\n"
LONGEST_MINUTES = 15

failures = []


def check(ok, what):
    print(("ok   " if ok else "FAIL ") + what)
    if not ok:
        failures.append(what)


def step(text, name):
    """The step that starts with `name`, up to the next step or job."""
    if text.count(name) != 1:
        return ""
    start = text.index(name)
    rest = text[start + len(name):]
    end = re.search(r"^      - |^  [a-z]", rest, re.M)
    return name + (rest[: end.start()] if end else rest)


def the_workflow(text):
    snap = step(text, SNAPSHOT)
    check(snap != "", "the clean emulator snapshot step is there, once")
    check("        id: snapshot\n" in snap, "the snapshot step has id: snapshot")
    limit = re.search(r"^        timeout-minutes: (\d+)$", snap, re.M)
    check(limit is not None, "the snapshot step has its own timeout-minutes")
    if limit:
        minutes = int(limit.group(1))
        check(0 < minutes <= LONGEST_MINUTES, f"its limit ({minutes} min) is at most {LONGEST_MINUTES} minutes")
    check('script: bash "$RUNNER_TEMP/snapshot.sh"' in snap, "the snapshot step runs the snapshot script")
    check("continue-on-error" not in snap, "the snapshot step has no continue-on-error")
    made = step(text, SCRIPT)
    check(made != "", "the snapshot script's step is there, once")
    check(text.find(SCRIPT) < text.find(SNAPSHOT), "the script is written before the snapshot step")
    hung = step(text, HUNG)
    check("if: failure() && steps.snapshot.outcome == 'failure'" in hung, "a step says plainly when the snapshot wasn't made")
    check("exit 1" in hung, "and fails the job")
    walk = step(text.replace("\n  walk:\n", "\n      - name: walk job\n", 1), "      - name: walk job\n")
    check("timeout-minutes: ${{ inputs.walk-timeout }}" in walk, "the walk's own limit is still inputs.walk-timeout")
    return made


def the_script(made):
    body = re.search(r"<<'EOF'\n(.*?)\n\s*EOF\n", made, re.S)
    check(body is not None, "the snapshot script is a here-document")
    return textwrap.dedent(body.group(1)) + "\n" if body else ""


FAKES = {
    # the made-up emulator is "running" while its flag file is there; "emu kill" closes it, or hangs when the
    # next line of hangs.txt says so
    "adb": """#!/usr/bin/env bash
case "$*" in
  *"emu kill"*)
    n=$(cat "$FAKE/kills" 2> /dev/null || echo 0); echo $((n + 1)) > "$FAKE/kills"
    if [ "$(sed -n "$((n + 1))p" "$FAKE/hangs.txt")" = hang ]; then exec sleep 1000; fi
    rm -f "$FAKE/running"; echo "OK: killing emulator, bye bye" ;;
  *"getprop sys.boot_completed"*) [ -f "$FAKE/running" ] && echo 1 ;;
  *) : ;;
esac
""",
    "pgrep": '#!/usr/bin/env bash\n[ -f "$FAKE/running" ]\n',
    "pkill": '#!/usr/bin/env bash\nrm -f "$FAKE/running"\n',
    "emulator": '#!/usr/bin/env bash\necho "$*" >> "$FAKE/boots"\ntouch "$FAKE/running"\n',
}


def run(script, hangs):
    with tempfile.TemporaryDirectory() as fake:
        bin_ = os.path.join(fake, "bin")
        emu = os.path.join(fake, "sdk", "emulator")
        avd = os.path.join(fake, "avd", "test.avd", "snapshots", "default_boot")
        for d in (bin_, emu, avd):
            os.makedirs(d)
        for name, text in FAKES.items():
            path = os.path.join(emu if name == "emulator" else bin_, name)
            with open(path, "w") as f:
                f.write(text)
            os.chmod(path, 0o755)
        with open(os.path.join(fake, "hangs.txt"), "w") as f:
            f.write("\n".join(hangs) + "\n")
        open(os.path.join(fake, "running"), "w").close()
        path = os.path.join(fake, "snapshot.sh")
        with open(path, "w") as f:
            f.write(script)
        env = dict(os.environ, FAKE=fake, PATH=bin_ + os.pathsep + os.environ.get("PATH", ""),
                   ANDROID_HOME=os.path.join(fake, "sdk"), ANDROID_AVD_HOME=os.path.join(fake, "avd"),
                   RUNNER_TEMP=fake, EMULATOR_PORT="5554", EMULATOR_OPTIONS="-no-window -noaudio",
                   PLENTY_SNAPSHOT_KILL_S="1", PLENTY_SNAPSHOT_GONE_S="1", PLENTY_SNAPSHOT_BOOT_S="4")
        done = subprocess.run(["bash", path], env=env, capture_output=True, text=True, timeout=60)
        boots = open(os.path.join(fake, "boots")).read().splitlines() if os.path.exists(os.path.join(fake, "boots")) else []
        return done.returncode, done.stdout + done.stderr, boots, os.path.exists(avd), os.path.exists(os.path.join(fake, "running"))


def main():
    with open(WORKFLOW) as f:
        text = f.read()
    script = the_script(the_workflow(text))
    if script:
        code, said, boots, kept, running = run(script, [])
        check(code == 0 and "snapshot is made." in said, "it closes the first time: the snapshot is made")
        check(boots == [] and kept and not running, "with no second boot, and the snapshot kept")
        code, said, boots, kept, running = run(script, ["hang"])
        check(code == 0 and "made (the second time)" in said, "it hangs once: made the second time")
        check(len(boots) == 1 and "-port 5554 -avd test -no-window -noaudio" in boots[0], "from one cold boot with the walk's options")
        check(not kept and not running, "the half-made snapshot thrown away, the emulator closed")
        code, said, boots, kept, running = run(script, ["hang", "hang"])
        check(code == 1 and "snapshot step hung" in said and "twice" in said, "it hangs twice: it fails, saying the snapshot step hung")
        check(not kept and not running, "nothing left to cache, no emulator left running")
    if failures:
        print(f"\n{len(failures)} of the snapshot step's checks failed")
        sys.exit(1)
    print("\nthe clean emulator snapshot step: every check passed")


if __name__ == "__main__":
    main()
