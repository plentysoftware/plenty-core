#!/usr/bin/env python3
"""The shared release's shape (Plenty Core 0.34.2, plan 5.3), checked in Check on every push:

  python3 tools/release_check.py

In .github/workflows/app-release.yml:
- `build` has no secrets and only reads the repo, and stops a release whose note names another version (its step
  "The release note names this version", run before anything is built: Plenty Core 0.34.7);
- `sign` needs build, runs in the plenty-release environment with no permissions, uses no action but
  actions/download-artifact and actions/upload-artifact (no cache, no setup), hands apksigner its passwords through
  the environment (never `pass:` on a command line) and checks the Plenty Apps key's fingerprint;
- `publish` needs sign, may write releases and holds no signing secret;
- only `sign` names the signing secrets.
And the app template's release.yml calls app-release.yml, pinned by commit, with nothing else in it.

Fails (exit 1) with a line for each thing that's wrong. A small reader of our own workflow files (no YAML library:
the runner's Python may not have one), so it expects their layout: jobs two spaces in, their keys four.
"""
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent
RELEASE = HERE / ".github/workflows/app-release.yml"
TEMPLATE = HERE / "templates/app/.github/workflows/release.yml"
FAMILY = "1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b"
SIGNING = ("PLENTY_KEYSTORE_B64", "PLENTY_KEYSTORE_PASSWORD", "PLENTY_KEY_ALIAS")


def jobs(text):
    """Each job's own lines, by name."""
    out = {}
    lines = text.splitlines()
    try:
        start = lines.index("jobs:")
    except ValueError:
        return out
    name = None
    for line in lines[start + 1:]:
        m = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
        if m:
            name = m.group(1)
            out[name] = []
        elif name and (line.startswith("    ") or not line.strip()):
            out[name].append(line)
        elif line.strip() and not line.startswith("  #"):
            name = None
    return {k: "\n".join(v) for k, v in out.items()}


def code(job):
    """A job's lines without comments."""
    return "\n".join(l for l in job.splitlines() if not l.strip().startswith("#"))


def check_release(text):
    wrong = []
    j = jobs(text)
    for name in ("build", "sign", "publish", "tell-fdroid"):
        if name not in j:
            wrong.append(f"app-release.yml: no {name} job")
    if wrong:
        return wrong
    build, sign, publish = code(j["build"]), code(j["sign"]), code(j["publish"])
    if not re.search(r"^    permissions:\n      contents: read\s*$", build, re.M):
        wrong.append("build: its permissions must be contents: read, and nothing more")
    if "secrets." in build:
        wrong.append("build: holds a secret (it runs the app's own build and other people's actions)")
    note = re.search(r"^      - name: The release note names this version\n(.*?)(?=^      - |\Z)", build, re.M | re.S)
    if not note:
        wrong.append("build: no step \"The release note names this version\" (a release must not go out with an old note)")
    else:
        step = note.group(1)
        if "steps.version.outputs.publish == 'true'" not in step:
            wrong.append("build: the release note's step must run for every release that publishes")
        if ".github/release-note.md" not in step or "exit 1" not in step:
            wrong.append("build: the release note's step must read .github/release-note.md and stop (exit 1)")
        if build.index("The release note names this version") > build.find("tools/slint.sh"):
            wrong.append("build: the release note's step must come before the build")
    if not re.search(r"^    needs: build\s*$", sign, re.M):
        wrong.append("sign: must need build")
    if not re.search(r"^    permissions: \{\}\s*$", sign, re.M):
        wrong.append("sign: must have no permissions (permissions: {})")
    if not re.search(r"^    environment: plenty-release\s*$", sign, re.M):
        wrong.append("sign: must run in the plenty-release environment")
    for uses in re.findall(r"uses:\s*(\S+)", sign):
        if not re.match(r"actions/(download|upload)-artifact@[0-9a-f]{40}$", uses):
            wrong.append(f"sign: uses {uses}: only actions/download-artifact and actions/upload-artifact, pinned")
    if re.search(r"cache", sign, re.I):
        wrong.append("sign: mentions a cache (nothing cached reaches the key's job)")
    if re.search(r"pass:(?!env\b|file\b)\S", sign):
        wrong.append("sign: a password on a command line (apksigner reads env:NAME)")
    if "--ks-pass env:" not in sign or "--key-pass env:" not in sign:
        wrong.append("sign: apksigner must read both passwords from the environment (--ks-pass env:, --key-pass env:)")
    if "apksigner\" verify --print-certs" not in sign and "apksigner verify --print-certs" not in sign:
        wrong.append("sign: every APK's certificate must be checked (apksigner verify --print-certs)")
    if FAMILY not in sign:
        wrong.append("sign: the Plenty Apps key's fingerprint isn't what the APKs are held to")
    if not re.search(r"^    needs: \[build, sign\]\s*$", publish, re.M):
        wrong.append("publish: must need build and sign")
    if not re.search(r"^    permissions:\n      contents: write\s*$", publish, re.M):
        wrong.append("publish: its permissions must be contents: write, and nothing more")
    for name, job in j.items():
        if name == "sign":
            continue
        for s in SIGNING:
            if f"secrets.{s}" in code(job):
                wrong.append(f"{name}: names {s} (only sign may)")
    notify = code(j["tell-fdroid"])
    if not re.search(r"uses: plentysoftware/\.github/\.github/workflows/plenty-release-notify\.yml@[0-9a-f]{40}", notify):
        wrong.append("tell-fdroid: plenty-release-notify.yml must be pinned to a commit id")
    if not re.search(r"^    permissions: \{\}\s*$", notify, re.M):
        wrong.append("tell-fdroid: must have no permissions (permissions: {})")
    return wrong


def check_template(text):
    wrong = []
    j = jobs(text)
    if list(j) != ["release"]:
        return [f"template release.yml: one job, release, calling app-release.yml (found {', '.join(j) or 'none'})"]
    job = code(j["release"])
    if not re.search(r"^    uses: plentysoftware/plenty-core/\.github/workflows/app-release\.yml@[0-9a-f]{40}", job, re.M):
        wrong.append("template release.yml: must call plenty-core's app-release.yml, pinned to a commit id")
    if re.search(r"^    (steps|runs-on):", job, re.M):
        wrong.append("template release.yml: no steps of its own (everything is in app-release.yml)")
    return wrong


def main():
    wrong = check_release(RELEASE.read_text(encoding="utf-8"))
    wrong += check_template(TEMPLATE.read_text(encoding="utf-8"))
    for w in wrong:
        print(w)
    if not wrong:
        print("The release's jobs keep the key to sign alone, and the template calls them pinned.")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
