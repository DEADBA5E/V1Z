#!/bin/sh
set -e
usage="usage: verify.sh PRESETS_DIR OUT_DIR [TEXTURES_DIR]"
presets=${1:?$usage}
out=${2:?$usage}
textures=${3:-}
browser=$(cd "$(dirname "$0")/.." && pwd)
(cd "$browser" && { [ -d node_modules ] || npm ci --no-audit --no-fund; } && npx puppeteer browsers install chrome > /dev/null)
: > "$out.pixels.tmp"
for mode in ${MODES:-gpu swiftshader}; do
  for run in $(seq 1 ${RUNS:-2}); do
    dir="$out/$mode-run$run"
    mkdir -p "$dir"
    : > "$dir/status.txt"
    for preset in "$presets"/*.milk; do
      name=$(basename "$preset" .milk)
      set -- -preset "$preset" -frames "${FRAMES:-120}" -size 640x360 -seed 1 -audio "${AUDIO:-pulse}" -print-state -out "$dir/$name.png"
      [ -n "$textures" ] && set -- "$@" -root "$textures"
      [ "$mode" = swiftshader ] && set -- "$@" -swiftshader
      code=0
      node "$browser/render.mjs" "$@" > "$dir/$name.log" 2> "$dir/$name.err" || code=$?
      echo "$name $code" >> "$dir/status.txt"
      echo "$(sed -n 's/^pixels_sha256=//p' "$dir/$name.log")  $mode-run$run/$name" >> "$out.pixels.tmp"
    done
  done
done
mv "$out.pixels.tmp" "$out/pixels.txt"
cat "$out/pixels.txt"
