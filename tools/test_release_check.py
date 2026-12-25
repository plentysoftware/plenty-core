#!/usr/bin/env python3
"""tools/release_check.py refuses a release that lets the key out of its job (made-up changes to the real file)."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import release_check as rc  # noqa: E402

REAL = rc.RELEASE.read_text(encoding="utf-8")
SIGN_STEPS = "      - uses: actions/download-artifact@"


def refused(changed, what):
    if changed == REAL:
        raise SystemExit(f"the made-up change for {what} didn't apply")
    if not rc.check_release(changed):
        raise SystemExit(f"release_check.py passed {what}")
    print(f"refused: {what}")


def main():
    assert not rc.check_release(REAL), rc.check_release(REAL)
    sign_at = REAL.index("\n  sign:\n")
    head, tail = REAL[:sign_at], REAL[sign_at:]
    refused(head + tail.replace(SIGN_STEPS, "      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2\n" + SIGN_STEPS, 1),
            "a cache action in the sign job")
    refused(head + tail.replace("--ks-pass env:PLENTY_KS_PASS", "--ks-pass pass:\"$PLENTY_KS_PASS\"", 1),
            "a password on apksigner's command line")
    refused(head + tail.replace("    permissions: {}\n    environment: plenty-release", "    permissions: {}", 1),
            "signing outside the plenty-release environment")
    refused(REAL.replace("          GH_TOKEN: ${{ github.token }}\n          DRY_RUN: ${{ inputs.dry-run }}",
                         "          GH_TOKEN: ${{ github.token }}\n          DRY_RUN: ${{ inputs.dry-run }}\n"
                         "          KEY: ${{ secrets.PLENTY_KEYSTORE_B64 }}", 1),
            "the key in the build job")
    refused(head + tail.replace("FAMILY: 1a5e1a45", "FAMILY: 0a5e1a45", 1), "another fingerprint")
    note_at = REAL.index("      - name: The release note names this version\n")
    note_end = REAL.index("      - uses: actions/setup-java@", note_at)
    refused(REAL[:note_at] + REAL[note_end:], "a release with no release note check")
    refused(REAL.replace("            exit 1\n          fi\n          echo \"$note names $v.\"",
                         "            true\n          fi\n          echo \"$note names $v.\"", 1),
            "a release note check that never stops the release")
    print("release_check.py refuses each made-up change.")


if __name__ == "__main__":
    main()
