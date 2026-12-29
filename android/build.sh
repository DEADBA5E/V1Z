#!/bin/sh
# Build V1Z.apk for a droid: the native lib (cargo), the cut layer's page
# (esbuild, no npm), the tracker for a browser (wasm), the Java classes, and
# the bundle of presets and textures. PRESETS and TEXTURES pick other folders;
# ABI=armeabi-v7a builds for a Nebula projector (the default is arm64-v8a).
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
. "$repo/android/env.sh"
presets="${PRESETS:-$repo/web/site/public/presets}"
textures="${TEXTURES:-$repo/web/site/public/milkdrop/textures}"
out="$repo/target/android"

sh "$repo/android/hud.sh" >/dev/null
sh "$repo/android/web.sh"
sh "$repo/android/cargo.sh" build --profile droid

rm -rf "$out"
mkdir -p "$out/apk/lib/$abi" "$out/apk/assets" "$out/bundle" "$out/classes"
"$bin/llvm-strip" -o "$out/apk/lib/$abi/libv1z.so" "$repo/target/$triple/droid/libv1z.so"
if "$bin/llvm-readelf" -d "$out/apk/lib/$abi/libv1z.so" | grep -q 'libc++_shared'; then
	cp "$bin/../sysroot/usr/lib/$sysroot/libc++_shared.so" "$out/apk/lib/$abi/"
fi

javac -nowarn --release 8 -cp "$platform" -d "$out/classes" "$repo"/android/java/com/deadv1z/tv/*.java
"$tools/d8" --release --min-api 28 --lib "$platform" --output "$out/apk" "$out"/classes/com/deadv1z/tv/*.class

cp -R "$repo/crates/milkdrop/root/data" "$out/bundle/data"
cp -RL "$presets" "$out/bundle/presets"
cp -RL "$textures" "$out/bundle/textures"
cp "$repo/assets/presets.json" "$out/bundle/presets.json"
# The droid's own scenes: WGSL fragment shaders, one file a scene, under a top
# `native/` folder in the bundle, so NEXT/RANDOM/cues list them with the presets.
mkdir -p "$out/bundle/native"
cp "$repo"/android/scenes/*.wgsl "$out/bundle/native/"
# and the picture the harness took of each (sh android/harness.sh), for the
# tracker's tiles before the scene has ever played on this droid
mkdir -p "$out/bundle/native-pictures/native"
cp "$repo"/android/scenes/thumbs/*.jpg "$out/bundle/native-pictures/native/" 2>/dev/null || true
# the cuts by name, and the thumbnail of each
mkdir -p "$out/bundle/cuts"
cp "$repo"/ui/cuts/thumbs/*.jpg "$out/bundle/cuts/"
(cd "$repo/ui/cuts" && ls *.js *.ts | sed 's/\.[jt]s$//' | LC_ALL=C sort) >"$out/bundle/cuts.txt"
COPYFILE_DISABLE=1 tar -C "$out/bundle" --format pax -cf "$out/apk/assets/bundle.tar" cuts cuts.txt data native native-pictures presets presets.json textures
(cd "$out/bundle" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256) | shasum -a 256 | cut -c1-16 >"$out/apk/assets/bundle.id"

"$tools/aapt2" compile --dir "$repo/android/res" -o "$out/res.zip"
"$tools/aapt2" link -o "$out/base.apk" -I "$platform" --manifest "$repo/android/AndroidManifest.xml" --min-sdk-version 28 --target-sdk-version 34 --version-code "$(date +%s)" ${DEBUG:+--debug-mode} "$out/res.zip"
(cd "$out/apk" && zip -qr9 "$out/base.apk" assets classes.dex lib)
"$tools/zipalign" -f -p 4 "$out/base.apk" "$out/aligned.apk"

keystore="${KEYSTORE:-$HOME/.android/debug.keystore}"
if [ ! -f "$keystore" ]; then
	mkdir -p "$(dirname "$keystore")"
	keytool -genkeypair -keystore "$keystore" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
fi
"$tools/apksigner" sign --ks "$keystore" --ks-pass "pass:${KEYSTORE_PASS:-android}" --out "$out/V1Z.apk" "$out/aligned.apk"
ls -l "$out/V1Z.apk"
