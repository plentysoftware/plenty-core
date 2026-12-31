#!/usr/bin/env bash
# Slint for Plenty Core and every Plenty app, from one pinned source (Plenty Core 0.32.0): fidderr/slint at a7e3398
# (slint-ui/slint pull request #14976, Slint 1.20.0 in development, with Android's screen-reader changes), checked by
# its SHA-256, with the privacy round's private keyboard (vendor/slint-private-keyboard.patch) and, from Plenty Core
# 0.34.3, a swipe handler that doesn't hold the press back (vendor/slint-swipe-no-delay.patch), and from 0.34.4 the GL and
# Skia contexts made on a thread of their own while the app starts (vendor/slint-gl-context-warm.patch). It goes into `slint/`
# beside the repository (beside the app's repository when Plenty Core is its submodule), outside any Cargo workspace:
# inside one, Cargo took that workspace for Slint's own and couldn't read Slint's shared settings. Every Cargo.toml
# names it by the same relative path, three folders up:
#   Plenty Core's sample (samples/plenty-sample):  path = "../../../slint/api/rs/slint"
#   an app (crates/app):                           path = "../../../slint/api/rs/slint"
# On GitHub and on a computer alike, that's the folder beside the checkout. Before 0.32.0 each workflow downloaded
# it itself and rewrote a local path with sed.
# Usage: tools/slint.sh [folder]   (safe to run again: a folder that already has this Slint is left as it is)
set -euo pipefail
REV=a7e339888d0b4067f283789df3dc60b3f446e124
# what's in the folder: the source and Plenty's patches (a folder from before a patch is made again)
# (swipe-no-delay-2 from Plenty Core 0.35.3: the handler stays asked about the moves under a row that holds)
MARK="$REV gl-context-warm swipe-no-delay-2"
SHA=db4cfb48af49db3b717be18ac5c778db4ca66bc21262413992828c5fe4abf79b
here="$(cd "$(dirname "$0")/.." && pwd)"
top="$(git -C "$here" rev-parse --show-superproject-working-tree 2>/dev/null || true)"
[ -n "$top" ] || top="$(git -C "$here" rev-parse --show-toplevel 2>/dev/null || echo "$here")"
dest="${1:-$(dirname "$top")/slint}"
if [ -f "$dest/.plenty-slint" ] && [ "$(cat "$dest/.plenty-slint")" = "$MARK" ]; then
  echo "Slint $REV is already in $dest."
  exit 0
fi
# unpacked and patched outside any git repository (git apply inside one would read the patch's paths from the
# repository's top), then moved into place
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL --retry 3 -o "$tmp/slint.tgz" "https://codeload.github.com/fidderr/slint/tar.gz/$REV"
echo "$SHA  $tmp/slint.tgz" | sha256sum -c -
mkdir -p "$tmp/slint"
tar -xzf "$tmp/slint.tgz" -C "$tmp/slint" --strip-components=1
"$here/tools/slint-private-keyboard.sh" "$tmp/slint"
(cd "$tmp/slint" && git apply -p1 "$here/vendor/slint-gl-context-warm.patch")
(cd "$tmp/slint" && git apply -p1 "$here/vendor/slint-swipe-no-delay.patch")
echo "$MARK" > "$tmp/slint/.plenty-slint"
rm -rf "$dest"
mkdir -p "$(dirname "$dest")"
mv "$tmp/slint" "$dest"
echo "Slint $REV with the private keyboard, the swipe fix and the warm GL context is in $dest."
