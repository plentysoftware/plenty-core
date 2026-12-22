#!/usr/bin/env bash
# cargo deny on Plenty Core (Plenty Core 0.34.2, plan 5.2), with deny.toml: advisories (a vulnerability or a yanked
# crate fails; an unmaintained one fails when a Core crate uses it directly), licences (the family's list),
# duplicates (a warning) and sources (crates.io only). Run by Check on every push and by Advisories every week.
#
#   bash tools/deny.sh     (with cargo-deny installed, and Slint beside the repo for the sample: tools/slint.sh)
#
# 1. Every ignored advisory has a reason and a review date to come (tools/deny_dates.py).
# 2. The workspace, as its Cargo.lock says (--locked: a stale lock fails here too).
# 3. The sample app, which builds everything an app does, Slint included.
# 4. The proof: a made-up crate whose lock holds crypto-bigint 0.5.5 (tools/test-locks) must be refused for
#    RUSTSEC-2026-0387, so this check would catch Core's lock going back to it.
# Every part runs; it fails if any did.
set -uo pipefail
cd "$(dirname "$0")/.."
bad=0
python3 tools/deny_dates.py deny.toml templates/app/deny.toml || bad=1
cargo deny --locked --manifest-path Cargo.toml --config deny.toml check advisories licenses bans sources || bad=1
cargo deny --locked --manifest-path samples/plenty-sample/Cargo.toml --config deny.toml check advisories licenses bans sources || bad=1
out=$(cargo deny --locked --manifest-path tools/test-locks/old-crypto-bigint/Cargo.toml --config deny.toml check advisories 2>&1)
status=$?
if [ "$status" = 0 ] || ! grep -q 'RUSTSEC-2026-0387' <<< "$out"; then
  printf '%s\n' "$out"
  echo "::error::cargo deny didn't refuse crypto-bigint 0.5.5 (RUSTSEC-2026-0387) in tools/test-locks/old-crypto-bigint"
  bad=1
else
  echo "cargo deny refuses tools/test-locks/old-crypto-bigint for RUSTSEC-2026-0387, as it must."
fi
exit "$bad"
