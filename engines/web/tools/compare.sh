#!/bin/sh
# usage: compare.sh PRESET FRAMES OUTDIR
set -e
here=$(cd "$(dirname "$0")/.." && pwd)
name=$(basename "$1" .milk)
mkdir -p "$3"
DXVK_WSI_DRIVER=SDL3 DYLD_FALLBACK_LIBRARY_PATH=/opt/homebrew/lib DXVK_LOG_LEVEL=none DXVK_LOG_PATH=none \
  "$here/../milkdrop/build/mac/md2-render" -preset "$1" -frames "$2" -size 640x360 -seed 1 -audio pulse -print-state -out "$3/$name-f$2-native.png" > "$3/$name-f$2-native.txt" 2>&1
node "$here/run.mjs" -preset "$1" -frames "$2" -out "$3/$name-f$2-web.png" > "$3/$name-f$2-web.txt" 2> "$3/$name-f$2-web.err"
grep -h '"status"' "$3/$name-f$2-web.err" || true
if diff -q "$3/$name-f$2-native.txt" "$3/$name-f$2-web.txt" > /dev/null; then echo "state: exact"; else echo "state: differs"; fi
python3 /Users/noah/src/V1Z-deps/tools/imgdiff.py "$3/$name-f$2-web.png" "$3/$name-f$2-native.png"
