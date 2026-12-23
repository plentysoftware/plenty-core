#!/usr/bin/env bash
# Every action and shared workflow a workflow uses is pinned to a full commit id (Plenty Core 0.34.2, plan 5.3): a tag
# or a branch can be moved to other code after it was checked, a commit id can't. Third-party actions also say which
# version the commit is, in a comment (`uses: actions/checkout@<40 hex> # v4`), so Dependabot and people can read it.
# Local workflows (`uses: ./.github/workflows/...`) come with the commit itself and need no pin.
#
#   bash tools/pins.sh                      Plenty Core's own workflows and the app template's
#   bash plenty-core/tools/pins.sh .github  an app's own (its Build runs this, through app-build.yml)
#
# Fails (exit 1) with a line for each `uses:` that isn't pinned.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
if [ "$#" -eq 0 ]; then
  set -- "$here/.github/workflows" "$here/templates/app/.github/workflows"
fi
bad=0
count=0
while IFS= read -r hit; do
  file=${hit%%:*}
  rest=${hit#*:}
  line=${rest%%:*}
  text=${rest#*:}
  ref=$(sed -E "s/^[[:space:]]*(- )?uses:[[:space:]]*//; s/[[:space:]]+#.*$//; s/^[\"']//; s/[\"']$//" <<< "$text")
  case "$ref" in
    ./*) continue ;;
  esac
  count=$((count + 1))
  if ! [[ "$ref" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_./-]+@[0-9a-f]{40}$ ]]; then
    echo "::error file=$file,line=$line::$ref isn't pinned to a full commit id"
    bad=1
  elif [[ "$ref" != plentysoftware/* ]] && ! [[ "$text" =~ \#[[:space:]]*v?[0-9] ]]; then
    echo "::error file=$file,line=$line::$ref: say which version the commit is, in a comment (# v4)"
    bad=1
  fi
done < <(grep -rnE '^[[:space:]]*(- )?uses:' --include='*.yml' --include='*.yaml' "$@" 2>/dev/null || true)
if [ "$count" -eq 0 ]; then
  echo "::error::No workflow uses anything in $*: wrong folder?"
  exit 1
fi
[ "$bad" = 0 ] && echo "All $count actions and shared workflows are pinned to a full commit id."
exit "$bad"
