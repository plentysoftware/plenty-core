#!/usr/bin/env bash
# tools/ci-result.sh --tidy --dry-run on a made-up ci-results tree (plan 4.3's proof): it would remove exactly the
# folders the current workflows don't write and those of gone branches, and keeps tags' and pull requests' folders.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
t="$(mktemp -d)"
trap 'rm -rf "$t"' EXIT
mk() { mkdir -p "$t/$1"; [ -z "${2:-}" ] || printf -- '# %s: success\n\n- ref: %s\n' "$1" "$2" > "$t/$1/latest.md"; }
mk build main
mk screens main
mk screens-dark main
mk screens-core-0343 core-0343
mk screens-core-0343-tablet core-0343
mk screens-rust rust                      # Talk's from 17 Dec: its branch is gone
mk household-old-branch old-branch        # gone too
mk release v0.34.3                        # a tag's run
mk check 12/merge                         # a pull request's
mk screenshots-kotlin                     # a name no workflow writes now
mk household                              # no latest.md: kept
mk restore main                           # the shared Restore's (Plenty Core 0.34.7): kept
mk restore-talk-0246 talk-0246            # a work branch's: kept
got="$(CI_RESULTS_BRANCHES="main core-0343 talk-0246" bash "$here/ci-result.sh" --tidy --dry-run "$t" | LC_ALL=C sort | tr '\n' ' ')"
want="household-old-branch screens-rust screenshots-kotlin "
[ "$got" = "$want" ] || { echo "tidy would remove: '$got'; wanted '$want'"; exit 1; }
# branches that can't be read: nothing removed
got="$(CI_RESULTS_BRANCHES="" bash "$here/ci-result.sh" --tidy --dry-run "$t")"
[ -z "$got" ] || { echo "with no branch list it would remove: $got"; exit 1; }
# the dry run changed nothing
[ -d "$t/screens-rust" ] || { echo "the dry run removed a folder"; exit 1; }
# for real
CI_RESULTS_BRANCHES="main core-0343 talk-0246" bash "$here/ci-result.sh" --tidy "$t"
[ ! -d "$t/screens-rust" ] && [ -d "$t/screens-core-0343-tablet" ] && [ -d "$t/restore-talk-0246" ] || { echo "the tidy removed the wrong folders"; exit 1; }
echo "ci-result --tidy: right"
