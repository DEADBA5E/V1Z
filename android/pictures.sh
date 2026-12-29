#!/bin/sh
# Put a picture of every scene (MilkDrop preset) on the droid, in one pass, so
# the tracker's SCENES page is not empty until each scene has played. ISOSCELES's
# original Cream of the Crop archive ships a 150x150 preview beside each of the
# 9,795 presets; the presets repo alone carries none. This fetches that archive
# (pinned by checksum), makes each preview 160x90 for the tracker's tiles, and
# pushes them to a folder of their own. The app reads its own pictures first and
# these next, and keeps writing its own: the pushed folder is not the one it
# writes into (a folder adb made, the app could not write into).
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
# The original blog is gone (its domain now serves ads), so the pinned archive
# is the Wayback Machine's copy; the checksum makes it reproducible regardless.
url="https://web.archive.org/web/20240715230235if_/https://thefulldomeblog.com/wp-content/uploads/2022/01/creamofthecrop_20200216.zip"
sha256=14fbb36022a44793ad9fa9d95ca857b017b0c50f14c374618f61ef3596b2f0d5
zip="$repo/target/creamofthecrop.zip"
unpacked="$repo/target/creamofthecrop"
out="$repo/target/scene-pictures"
there=/sdcard/Android/data/com.deadv1z.tv/files/scene-pictures

[ -f "$zip" ] || curl -fL --retry 3 -o "$zip" "$url"
printf '%s  %s\n' "$sha256" "$zip" | shasum -a 256 -c - >/dev/null ||
	{ echo "pictures: $zip did not match its pinned checksum" >&2; exit 1; }

if [ ! -d "$unpacked/Presets" ]; then
	rm -rf "$unpacked"
	mkdir -p "$unpacked"
	unzip -q "$zip" -d "$unpacked" 'Presets/*'
fi

# 160x90 JPEG quality 80, the same as the droid keeps when it takes its own.
cargo build --release -p scene-pictures --quiet
"$repo/target/release/scene-pictures" "$unpacked/Presets" "$out"

adb shell "rm -rf $there.new && mkdir -p $there.new"
COPYFILE_DISABLE=1 tar -C "$out" -cf - . | adb exec-in tar -xf - -C "$there.new"
adb shell "rm -rf $there && mv $there.new $there && find $there -name '*.jpg' | wc -l"
adb shell am force-stop com.deadv1z.tv
adb shell am start -n com.deadv1z.tv/.MainActivity >/dev/null
