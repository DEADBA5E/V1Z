#!/bin/sh
# Lay out what the show plays, for the Android and iOS apps, in the folder
# named. PRESETS and TEXTURES pick other ones.
set -eu
to=${1:?usage: bundle.sh DIR}
repo="$(cd "$(dirname "$0")/.." && pwd)"
presets="${PRESETS:-$repo/web/site/public/presets}"
textures="${TEXTURES:-$repo/web/site/public/milkdrop/textures}"
rm -rf "$to"
mkdir -p "$to"
cp -R "$repo/crates/milkdrop/root/data" "$to/data"
cp -RL "$presets" "$to/presets"
cp -RL "$textures" "$to/textures"
cp "$repo/assets/presets.json" "$to/presets.json"
# The droid's own scenes: WGSL fragment shaders, one file a scene, under a top
# `native/` folder in the bundle, so NEXT/RANDOM/cues list them with the presets.
mkdir -p "$to/native"
cp "$repo"/android/scenes/*.wgsl "$to/native/"
# and the picture the harness took of each (sh android/harness.sh), for the
# tracker's tiles before the scene has ever played on this droid
mkdir -p "$to/native-pictures/native"
cp "$repo"/android/scenes/thumbs/*.jpg "$to/native-pictures/native/" 2>/dev/null || true
# the cuts by name, and the thumbnail of each
mkdir -p "$to/cuts"
cp "$repo"/ui/cuts/thumbs/*.jpg "$to/cuts/"
# and each cut's source, for making packs: apart from cuts/, whose sources the sync uploads
mkdir -p "$to/cut-sources"
cp "$repo"/ui/cuts/*.js "$to/cut-sources/"
esbuild "$repo"/ui/cuts/*.ts --bundle --format=esm --minify --target=es2022 --alias:@v1z/ui="$repo/web/ui/src" --outdir="$to/cut-sources" --log-level=warning
(cd "$repo/ui/cuts" && ls *.js *.ts | sed 's/\.[jt]s$//' | LC_ALL=C sort) >"$to/cuts.txt"
