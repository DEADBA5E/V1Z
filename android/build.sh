#!/bin/sh
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/27.2.12479018}"
tools="$sdk/build-tools/34.0.0"
platform="$sdk/platforms/android-34/android.jar"
presets="${PRESETS:?set PRESETS to a folder of .milk presets}"
textures="${TEXTURES:-$(dirname "$presets")/Textures}"
out="$repo/target/android"
bin="$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin)"
clang="$bin/armv7a-linux-androideabi28-clang"

export CC_armv7_linux_androideabi="$clang" CXX_armv7_linux_androideabi="$clang++" AR_armv7_linux_androideabi="$bin/llvm-ar"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$clang"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_RUSTFLAGS="-C target-cpu=cortex-a53 -C target-feature=+neon"
export CARGO_PROFILE_RELEASE_LTO=thin
cargo build --manifest-path "$repo/Cargo.toml" -p android --release --target armv7-linux-androideabi

rm -rf "$out"
mkdir -p "$out/apk/lib/armeabi-v7a" "$out/apk/assets" "$out/bundle"
"$bin/llvm-strip" -o "$out/apk/lib/armeabi-v7a/libv1z.so" "$repo/target/armv7-linux-androideabi/release/libv1z.so"
"$bin/llvm-readelf" -d "$out/apk/lib/armeabi-v7a/libv1z.so" | grep -q 'libc++_shared' &&
	cp "$bin/../sysroot/usr/lib/arm-linux-androideabi/libc++_shared.so" "$out/apk/lib/armeabi-v7a/"

l1nk="$out/apk/lib/armeabi-v7a/libl1nk.so"
export GOARM=7
if [ -n "${L1NK_DIR:-}" ]; then
	(cd "$L1NK_DIR" && CC="$clang" CGO_ENABLED=1 GOARCH=arm GOOS=android go build -trimpath -ldflags "-s -w" -o "$l1nk" ./cmd/l1nk)
else
	CC="$clang" make -C "$repo" l1nk L1NK_ARCH=arm L1NK_CGO=1 L1NK_OS=android L1NK_OUT="$out"
	mv "$out/l1nk" "$l1nk"
fi

javac -nowarn --release 8 -cp "$platform" -d "$out/classes" "$repo"/android/java/com/deadv1z/tv/*.java
"$tools/d8" --release --min-api 28 --lib "$platform" --output "$out/apk" "$out"/classes/com/deadv1z/tv/*.class

cp -R "$repo/crates/milkdrop/root/data" "$out/bundle/data"
cp -RL "$presets" "$out/bundle/presets"
cp -RL "$textures" "$out/bundle/textures"
cp "$repo/assets/presets.json" "$out/bundle/presets.json"
COPYFILE_DISABLE=1 tar -C "$out/bundle" --format pax -cf "$out/apk/assets/bundle.tar" data presets presets.json textures
(cd "$out/bundle" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256) | shasum -a 256 | cut -c1-16 >"$out/apk/assets/bundle.id"

"$tools/aapt2" compile --dir "$repo/android/res" -o "$out/res.zip"
"$tools/aapt2" link -o "$out/base.apk" -I "$platform" --manifest "$repo/android/AndroidManifest.xml" --min-sdk-version 28 --target-sdk-version 34 --version-code "$(date +%s)" ${DEBUG:+--debug-mode} "$out/res.zip"
(cd "$out/apk" && zip -qr "$out/base.apk" assets classes.dex && zip -qr0 "$out/base.apk" lib)
"$tools/zipalign" -f -p 4 "$out/base.apk" "$out/aligned.apk"

keystore="${KEYSTORE:-$HOME/.android/debug.keystore}"
if [ ! -f "$keystore" ]; then
	mkdir -p "$(dirname "$keystore")"
	keytool -genkeypair -keystore "$keystore" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
fi
"$tools/apksigner" sign --ks "$keystore" --ks-pass "pass:${KEYSTORE_PASS:-android}" --out "$out/V1Z.apk" "$out/aligned.apk"
echo "$out/V1Z.apk"
