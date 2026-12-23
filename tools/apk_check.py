#!/usr/bin/env python3
"""An app's APKs hold only the permissions it lists, and Android's own backup and transfer stay off (Plenty Core 0.34.2,
plan 5.4). Run by the shared Build (app-build.yml) on the debug APKs:

  python3 plenty-core/tools/apk_check.py android/permissions.txt android/app/build/outputs/apk/.../*.apk

permissions.txt has one permission a line, then why the app needs it (`android.permission.CAMERA  scanning a join
code`); `#` starts a comment, and `${applicationId}` stands for the APK's own package. Plenty Core's template
(templates/app/android/permissions.txt) is where an app starts; a permission it doesn't need is taken out of its
merged manifest with `tools:node="remove"` (templates/app/android/manifest-lines.xml).

It fails (exit 1, a line each) on a permission the list doesn't name, a line without its reason, or an APK whose
<application> doesn't have allowBackup and fullBackupContent false and Plenty Core's dataExtractionRules. It reads the
APKs with aapt2 from the newest Android build-tools ($AAPT2 to choose another).
"""
import glob
import os
import re
import subprocess
import sys

USES = re.compile(r"^uses-permission(?:-sdk-23)?:\s*(?:name=')?([^'\s]+)'?", re.M)
FLAGS = {
    "allowBackup": re.compile(r":allowBackup\(0x[0-9a-f]+\)=(false|\(type 0x12\)0x0)\s*$", re.M),
    "fullBackupContent": re.compile(r":fullBackupContent\(0x[0-9a-f]+\)=(false|\(type 0x12\)0x0)\s*$", re.M),
    "dataExtractionRules": re.compile(r":dataExtractionRules\(0x[0-9a-f]+\)=@", re.M),
}


def read_list(text):
    """The allowed names, and the lines that don't say why."""
    allowed, wrong = set(), []
    for n, line in enumerate(text.splitlines(), 1):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        name, *why = line.split(None, 1)
        if not why:
            wrong.append(f"permissions.txt line {n}: {name}: say why the app needs it, after the name")
        allowed.add(name)
    return allowed, wrong


def uses(dump):
    """The permissions `aapt2 dump permissions` says the APK asks for."""
    return set(USES.findall(dump))


def flags_missing(xmltree):
    """What `aapt2 dump xmltree --file AndroidManifest.xml` shows missing of backup and transfer being off."""
    return [name for name, pattern in FLAGS.items() if not pattern.search(xmltree)]


def problems(allowed, package, dump, xmltree, shown):
    out = []
    mine = {a.replace("${applicationId}", package) for a in allowed}
    for p in sorted(uses(dump) - mine):
        out.append(f"{shown}: {p} isn't in permissions.txt (add it with why, or remove it with tools:node=\"remove\")")
    for name in flags_missing(xmltree):
        out.append(f"{shown}: <application> needs Plenty Core's android:{name} (backup and device transfer off; an "
                   f"app's manifest leaves these to the shell)")
    return out


def aapt2():
    if os.environ.get("AAPT2"):
        return os.environ["AAPT2"]
    tools = sorted(glob.glob(os.path.join(os.environ.get("ANDROID_HOME", ""), "build-tools", "*", "aapt2")),
                   key=lambda p: [int(x) if x.isdigit() else 0 for x in re.split(r"[.-]", p.split(os.sep)[-2])])
    if not tools:
        raise SystemExit("No aapt2: set ANDROID_HOME (or AAPT2)")
    return tools[-1]


def run(*args):
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    listed, apks = argv[0], argv[1:]
    if not os.path.exists(listed):
        print(f"{listed}: no permissions list; start from plenty-core/templates/app/android/permissions.txt")
        return 1
    with open(listed, encoding="utf-8") as f:
        allowed, wrong = read_list(f.read())
    tool = aapt2()
    for apk in apks:
        package = run(tool, "dump", "packagename", apk).strip()
        dump = run(tool, "dump", "permissions", apk)
        xmltree = run(tool, "dump", "xmltree", "--file", "AndroidManifest.xml", apk)
        wrong += problems(allowed, package, dump, xmltree, os.path.basename(apk))
    for w in wrong:
        print(f"::error::{w}")
    if not wrong:
        print(f"{len(apks)} APK(s): every permission is in {listed}, and Android's backup and transfer are off.")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
