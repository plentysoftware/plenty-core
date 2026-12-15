#!/bin/sh
# Fetches plenty-ocr's two model files (ocrs's English text detection and recognition, 2.5 MB and 9.7 MB) into the
# folder given (an app's assets, or a test folder), and checks each against its pinned SHA-256 (crates/plenty-ocr/src/lib.rs).
# A file that doesn't match is removed and the script fails. Usage: tools/ocr-models.sh <folder>
set -eu
dir="${1:?the folder to put the models in}"
mkdir -p "$dir"
fetch() {
  name="$1"; sum="$2"
  if [ -f "$dir/$name" ] && echo "$sum  $dir/$name" | sha256sum -c --status -; then return 0; fi
  curl -sSfL --retry 3 -o "$dir/$name" "https://ocrs-models.s3-accelerate.amazonaws.com/$name"
  if ! echo "$sum  $dir/$name" | sha256sum -c --status -; then
    rm -f "$dir/$name"; echo "$name isn't the pinned file" >&2; exit 1
  fi
}
fetch text-detection.onnx a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe
fetch text-recognition.onnx 86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5
echo "plenty-ocr models ready in $dir"
