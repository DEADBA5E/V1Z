#!/bin/sh
# The scene and cut harness: render every native scene and every dead-* cut
# headless, check each one, and write pictures and a page to read them on.
# Nothing here needs the phone: any machine with a GPU (scenes) and a Chromium
# (cuts) will do.
#
#   sh android/harness.sh                  every scene and every cut
#   sh android/harness.sh scenes [name..]  only scenes (android/scenes/*.wgsl and the kernel's)
#   sh android/harness.sh cuts [name..]    only cuts (ui/cuts/*.js)
#
# A cut that passes and has no thumbnail gets ui/cuts/thumbs/<name>.jpg
# written (delete one to have it made again).
#
# Out: target/harness/index.html, with scenes/ and cuts/ beside it, each with
# its own report.json. Exits non-zero if anything fails a check.
#
# What is checked, and the tolerances, are written at the top of
# crates/scenes/src/bin/harness.rs (scenes) and in the validator section of
# ui/cuts/harness/harness.js (cuts).
set -u
repo="$(cd "$(dirname "$0")/.." && pwd)"
out="${HARNESS_OUT:-$repo/target/harness}"
what="${1:-all}"
[ $# -gt 0 ] && shift
mkdir -p "$out"
status=0

if [ "$what" = all ] || [ "$what" = scenes ]; then
  # A linux host with no GPU draws the scenes with mesa's software Vulkan
  # (lavapipe), fetched with nix when no Vulkan driver is set up. Slower (a
  # scene takes a few minutes), and still a fair judge: the yardstick is drawn
  # on the same machine in the same run.
  if [ "$(uname -s)" = Linux ] && [ -z "${VK_ICD_FILENAMES:-}${VK_DRIVER_FILES:-}" ] \
    && ! ls /usr/share/vulkan/icd.d/*.json /etc/vulkan/icd.d/*.json >/dev/null 2>&1 \
    && command -v nix >/dev/null 2>&1; then
    mesa="$(nix build --no-link --print-out-paths nixpkgs#mesa 2>/dev/null | head -1)"
    loader="$(nix build --no-link --print-out-paths nixpkgs#vulkan-loader 2>/dev/null | head -1)"
    icd="$(ls "$mesa"/share/vulkan/icd.d/lvp_icd.*.json 2>/dev/null | head -1)"
    if [ -n "$icd" ] && [ -n "$loader" ]; then
      export VK_ICD_FILENAMES="$icd"
      export LD_LIBRARY_PATH="$loader/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    fi
  fi
  (cargo run -q --release \
    --manifest-path "$repo/Cargo.toml" -p scenes --features harness --bin scene-harness -- \
    "$repo/android/scenes" "$out/scenes" "$@") || status=1
fi

if [ "$what" = all ] || [ "$what" = cuts ]; then
  if [ -z "${CHROME:-}" ]; then
    for c in chromium chromium-browser google-chrome "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "/Applications/Chromium.app/Contents/MacOS/Chromium"; do
      if command -v "$c" >/dev/null 2>&1 || [ -x "$c" ]; then CHROME="$c"; break; fi
    done
  fi
  if [ -z "${CHROME:-}" ]; then
    echo "harness: no Chromium or Chrome found; set CHROME" >&2
    status=2
  else
    if [ $# -gt 0 ]; then
      names="$*"
    else
      names="$(cd "$repo/ui/cuts" && ls *.js | sed 's/\.js$//' | tr '\n' ' ')"
    fi
    # any free port, so two harnesses on one host do not meet
    said="$out/cuts-server"
    mkdir -p "$out"
    PORT="${PORT:-0}" CUTS_ROOT="$repo/ui/cuts" node "$repo/ui/cuts/harness/serve.js" >"$said" &
    srv=$!
    port=""
    for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
      port="$(sed -n 's#^harness on http://127.0.0.1:\([0-9]*\)/$#\1#p' "$said")"
      [ -n "$port" ] && break
      sleep 0.25
    done
    rm -f "$said"
    # shellcheck disable=SC2086
    CHROME="$CHROME" PORT="$port" OUT="$out/cuts" THUMBS="$repo/ui/cuts/thumbs" node "$repo/ui/cuts/harness/check.js" $names || status=1
    # the transitions: each kind between two real cuts, checked mid-way and at
    # the end, with a five-frame filmstrip of each
    CHROME="$CHROME" PORT="$port" OUT="$out/transition" node "$repo/ui/cuts/harness/transition-driver.js" || status=1
    kill "$srv" 2>/dev/null
  fi
fi

{
  echo '<!doctype html><meta charset=utf-8><title>harness</title><body style="background:#0b0d10;color:#dde;font:16px system-ui;margin:2em">'
  echo '<h1>scene and cut harness</h1><ul>'
  [ -f "$out/scenes/index.html" ] && echo '<li><a style="color:#8cf" href="scenes/index.html">scenes</a></li>'
  [ -f "$out/cuts/index.html" ] && echo '<li><a style="color:#8cf" href="cuts/index.html">cuts</a></li>'
  [ -f "$out/transition/index.html" ] && echo '<li><a style="color:#8cf" href="transition/index.html">transitions</a></li>'
  echo '</ul>'
} > "$out/index.html"
echo "$out/index.html"
exit $status
