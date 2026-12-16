#!/usr/bin/env bash
# Applies vendor/slint-private-keyboard.patch to a Slint download (the privacy round's private keyboard). Safe to
# run again: a Slint already patched is left as it is.
# Usage: tools/slint-private-keyboard.sh "$RUNNER_TEMP/slint"
set -euo pipefail
slint="${1:?the Slint folder}"
here="$(cd "$(dirname "$0")/.." && pwd)"
java="$slint/internal/backends/android-activity/java/SlintAndroidJavaHelper.java"
[ -f "$java" ] || { echo "No Slint Android helper at $java" >&2; exit 1; }
if grep -q 'org.plentysoftware.private-keyboard' "$java"; then
  echo "Slint already has the private keyboard."
  exit 0
fi
(cd "$slint" && git apply -p1 "$here/vendor/slint-private-keyboard.patch")
echo "Slint patched for the private keyboard."
