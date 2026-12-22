#!/usr/bin/env bash
# tools/gradle-retry.sh: a real fault stops at once with its code; a download failure is tried again; a success is
# a success. Waits are cut short with a fake `sleep` on the PATH.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/bin"
printf '#!/bin/sh\nexit 0\n' > "$tmp/bin/sleep"
chmod +x "$tmp/bin/sleep"
export PATH="$tmp/bin:$PATH"
cd "$tmp"
# a compile error: one try, its own code
set +e
bash "$here/gradle-retry.sh" 'echo "error: cannot find symbol"; exit 3' log1 > out1
rc=$?
set -e
[ "$rc" -eq 3 ] || { echo "a real fault gave $rc, not 3"; exit 1; }
[ "$(grep -c 'cannot find symbol' log1)" -eq 1 ] || { echo "a real fault was tried again"; exit 1; }
# a 429 on the first try only: tried again, then fine
echo 0 > n
bash "$here/gradle-retry.sh" 'n=$(cat n); echo $((n+1)) > n; if [ "$n" -eq 0 ]; then echo "Could not GET https://repo.maven.apache.org/x.pom. Received status code 429 from server: Too Many Requests"; exit 1; fi; echo BUILD SUCCESSFUL' log2 > out2
[ "$(cat n)" -eq 2 ] || { echo "a 429 wasn't tried again"; exit 1; }
# a 429 every time: three tries, then it fails
set +e
bash "$here/gradle-retry.sh" 'echo "Received status code 429 from server: Too Many Requests"; exit 1' log3 > out3
rc=$?
set -e
[ "$rc" -eq 1 ] || { echo "three 429s gave $rc"; exit 1; }
[ "$(grep -c '429' log3)" -eq 3 ] || { echo "not three tries"; exit 1; }
echo "gradle-retry: all three cases right"
