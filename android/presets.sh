#!/bin/sh
# Put the whole MilkDrop library on the droid: Cream of the Crop, the 9,795
# presets V1Z's assets/presets.json rates, pinned to one commit and pushed to
# the app's own storage (the apk stays small and carries only a handful). The
# app prefers what is pushed here over what it bundles.
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
pack="$repo/target/presets-cotc"
commit=0180df21f5e0bd39b9060cc5de420ed2f1f9e509
there=/sdcard/Android/data/com.deadv1z.tv/files/presets
[ -d "$pack/.git" ] || git clone -q https://github.com/projectM-visualizer/presets-cream-of-the-crop "$pack"
[ "$(git -C "$pack" rev-parse HEAD)" = "$commit" ] || { git -C "$pack" fetch -q origin "$commit" && git -C "$pack" checkout -q "$commit"; }
adb shell "rm -rf $there.new && mkdir -p $there.new"
COPYFILE_DISABLE=1 tar -C "$pack" --exclude .git --exclude '*.md' -cf - . | adb exec-in tar -xf - -C "$there.new"
adb shell "rm -rf $there && mv $there.new $there && find $there -name '*.milk' | wc -l"
adb shell am force-stop com.deadv1z.tv
adb shell am start -n com.deadv1z.tv/.MainActivity >/dev/null
