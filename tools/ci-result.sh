#!/usr/bin/env bash
# Saves a short check report to the app's ci-results branch: what was checked, whether it passed, and the errors
# (Plenty Core 0.34.3, plan D.10; was plenty-apps' tools/publish_ci_result.sh, so an app needs only Core for it).
#
#   ci-result.sh <kind> <status> <log> [extra files or folders...]
#       <kind>/latest.md (and the extras) committed to ci-results; then the tidy below, in the same commit.
#       Pictures are never committed (the run's downloads hold them, plan 4.4): a folder's .png, .jpg and .webp
#       files are left out, so a clone stays small.
#   ci-result.sh --tidy [--dry-run] [<folder>]
#       Removes every top folder of ci-results (or of <folder>, a copy of it) that the current workflows don't
#       write: a name that isn't build, screens, household, restore, check or release (alone or with "-<more>"), or a
#       folder whose latest.md names a branch that's gone. --dry-run prints the folders and changes nothing.
#       The branches are the repo's own (git ls-remote), or CI_RESULTS_BRANCHES ("main core-0343 ...") when set.
#
# CI_RESULTS_REMOVE="old-folder other" also removes those folders (plain names only), as before.
set -u

kinds_re='^(build|screens|household|restore|check|release)(-.*)?$'

branches() {
  if [ -n "${CI_RESULTS_BRANCHES+x}" ]; then
    printf '%s\n' $CI_RESULTS_BRANCHES
  else
    git ls-remote --heads origin 2>/dev/null | sed 's|.*refs/heads/||'
  fi
}

# the folders under $1 the tidy removes, one a line (never the one being published, $2)
stale() {
  local root="$1" keep="${2:-}" have ref name
  have="$(branches)"
  [ -n "$have" ] || return 0   # the branches couldn't be read: remove nothing
  for d in "$root"/*/; do
    [ -d "$d" ] || continue
    name="$(basename "$d")"
    [ "$name" = "$keep" ] && continue
    if ! [[ "$name" =~ $kinds_re ]]; then
      echo "$name"
      continue
    fi
    ref="$(sed -n 's/^- ref: //p' "$d/latest.md" 2>/dev/null | head -1)"
    # a tag's or a pull request's run (v0.34.3, 12/merge) is kept: only a branch's folder goes with its branch
    case "$ref" in ""|v[0-9]*|*/merge) continue ;; esac
    grep -qxF -- "$ref" <<< "$have" || echo "$name"
  done
}

if [ "${1:-}" = "--tidy" ]; then
  shift
  dry=0
  [ "${1:-}" = "--dry-run" ] && { dry=1; shift; }
  root="${1:-.}"
  for name in $(stale "$root"); do
    if [ "$dry" = 1 ]; then echo "$name"; else rm -rf "${root:?}/$name"; fi
  done
  exit 0
fi

kind="$1"; status="$2"; log="$3"; shift 3
work=$(mktemp -d)
cd "$work" || exit 0
git init -q
git remote add origin "https://x-access-token:${GITHUB_TOKEN:-${GH_TOKEN:-}}@github.com/${GITHUB_REPOSITORY}.git"
if git fetch -q --depth 1 origin ci-results 2>/dev/null; then git checkout -q -b ci-results FETCH_HEAD; else git checkout -q --orphan ci-results; fi
mkdir -p "$kind"
report="$kind/latest.md"
{
  echo "# $kind: $status"
  echo
  echo "- commit: ${GITHUB_SHA}"
  echo "- ref: ${GITHUB_REF_NAME}"
  echo "- run: ${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}"
  echo "- pictures: in the run's downloads (14 days)"
  echo "- time: $(date -u +%FT%TZ)"
  echo
  echo "## Errors"
  echo '```'
  grep -E "^e: |error:|FAILURE|What went wrong|Execution failed|Unresolved reference|Compilation error|PROBLEM" -A4 "$GITHUB_WORKSPACE/$log" 2>/dev/null | head -400
  echo '```'
  echo "## End of the log"
  echo '```'
  tail -120 "$GITHUB_WORKSPACE/$log" 2>/dev/null
  echo '```'
} > "$report"
copy_in() {  # extra (from the workspace) into $kind, pictures left out
  local from="$GITHUB_WORKSPACE/$1" to
  to="$kind/$(basename "$1")"
  if [ -d "$from" ]; then
    rm -rf "$to"
    mkdir -p "$to"
    (cd "$from" && find . -type f ! -iname '*.png' ! -iname '*.jpg' ! -iname '*.jpeg' ! -iname '*.webp' -print0) |
      while IFS= read -r -d '' f; do mkdir -p "$to/$(dirname "$f")"; cp "$from/$f" "$to/$f"; done
  elif [ -f "$from" ]; then
    case "$from" in *.png|*.jpg|*.jpeg|*.webp|*.PNG|*.JPG) return ;; esac
    cp "$from" "$to"
  fi
}
for extra in "$@"; do copy_in "$extra"; done
drop_old() {
  for old in ${CI_RESULTS_REMOVE:-}; do
    case "$old" in */*|*..*|.*|"") continue ;; esac
    [ "$old" = "$kind" ] && continue
    rm -rf "$old"
  done
  for old in $(stale . "$kind"); do rm -rf "./$old"; done
}
drop_old
git add -A
crashed=0
grep -q "^- CRASH" "$kind/report.md" 2>/dev/null && crashed=1
git -c user.name="Plenty CI" -c user.email="ci@users.noreply.github.com" commit -q -m "$kind $status ${GITHUB_SHA:0:9}" || exit $crashed
# two checks finishing together (debug and release): the second puts its folder on top of the first's push
saved=$(mktemp -d)
cp -r "$kind" "$saved/"
for _ in 1 2 3 4; do
  git push -q origin HEAD:ci-results && break
  sleep $((RANDOM % 10 + 3))
  git fetch -q --depth 1 origin ci-results || break
  git checkout -q -B ci-results FETCH_HEAD
  rm -rf "$kind"
  cp -r "$saved/$kind" "$kind"
  drop_old
  git add -A
  git -c user.name="Plenty CI" -c user.email="ci@users.noreply.github.com" commit -q -m "$kind $status ${GITHUB_SHA:0:9}" || break
done
# a crash on any screen fails the check, so it can't be missed
if [ "$crashed" = 1 ]; then
  echo "::error::The app crashed during the screen check: see $kind/report.md on the ci-results branch"
  exit 1
fi
