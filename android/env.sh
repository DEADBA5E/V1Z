# Sourced by the android build scripts: the toolchain paths for one ABI.
# ABI=arm64-v8a (the default, a phone) or ABI=armeabi-v7a (a Nebula projector).
sdk="${ANDROID_HOME:-/opt/homebrew/share/android-commandlinetools}"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/27.2.12479018}"
tools="$sdk/build-tools/34.0.0"
platform="$sdk/platforms/android-34/android.jar"
bin="$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin)"
abi="${ABI:-arm64-v8a}"
case "$abi" in
arm64-v8a) triple=aarch64-linux-android; sysroot=aarch64-linux-android; clang="$bin/aarch64-linux-android28-clang" ;;
armeabi-v7a) triple=armv7-linux-androideabi; sysroot=arm-linux-androideabi; clang="$bin/armv7a-linux-androideabi28-clang" ;;
*) echo "ABI is arm64-v8a or armeabi-v7a, not $abi" >&2; exit 1 ;;
esac
export ANDROID_HOME="$sdk"
export PATH="/opt/homebrew/opt/openjdk@17/bin:$PATH"
export VKD3D_PREFIX="${VKD3D_PREFIX:-$HOME/src/V1Z-deps/prefix}"
export SPIRV_INCLUDE="${SPIRV_INCLUDE:-$(brew --prefix 2>/dev/null)/include}"
export CC_aarch64_linux_android="$clang" CXX_aarch64_linux_android="$clang++" AR_aarch64_linux_android="$bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$clang"
export CC_armv7_linux_androideabi="$clang" CXX_armv7_linux_androideabi="$clang++" AR_armv7_linux_androideabi="$bin/llvm-ar"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$clang"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_RUSTFLAGS="-C target-cpu=cortex-a53 -C target-feature=+neon"
