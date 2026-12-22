#!/usr/bin/env bash
# Runs a Gradle command (one string, as the workflows' build-apk inputs give it) and, only when it failed on a
# download (Maven Central's 429 Too Many Requests, a dropped or timed-out download), runs it again after 60 s and
# then 120 s (Plenty Core 0.34.3: Calendar's and Plants' 0.22.0 releases and Talk's Screens were each lost to a 429).
# Any other failure stops at once with its own exit code, so no real fault is retried or hidden. Gradle's own
# retries are raised too (8 tries, from 4 s apart) for the downloads inside one run.
# Usage: tools/gradle-retry.sh "<command>" [log]   (the log gets every try's output; default gradle-retry.log)
set -uo pipefail
cmd="$1"
log="${2:-gradle-retry.log}"
export GRADLE_OPTS="${GRADLE_OPTS:-} -Dorg.gradle.internal.repository.max.tentatives=8 -Dorg.gradle.internal.repository.initial.backoff=4000"
pattern='429|Too Many Requests|Could not GET|Could not HEAD|Read timed out|Connect timed out|Connection reset|Premature EOF|Remote host terminated the handshake'
rc=1
for wait in 0 60 120; do
  if [ "$wait" -gt 0 ]; then
    echo "::warning::Gradle couldn't download a library (Maven Central's 429 or a dropped download): trying again in ${wait} s"
    sleep "$wait"
  fi
  try="$(mktemp)"
  bash -c "$cmd" 2>&1 | tee "$try"
  rc=${PIPESTATUS[0]}
  cat "$try" >> "$log"
  if [ "$rc" -eq 0 ]; then
    rm -f "$try"
    exit 0
  fi
  if ! grep -qE "$pattern" "$try"; then
    rm -f "$try"
    exit "$rc"
  fi
  rm -f "$try"
done
echo "::error::Gradle still couldn't download after three tries"
exit "$rc"
