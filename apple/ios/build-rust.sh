#!/bin/sh
set -eu
case "${PLATFORM_NAME:-iphonesimulator}" in
iphoneos) target=aarch64-apple-ios ;;
*) target=aarch64-apple-ios-sim ;;
esac
repo="$(cd "$(dirname "$0")/../.." && pwd)"
brew="$(/opt/homebrew/bin/brew --prefix 2>/dev/null || echo /opt/homebrew)"
exec env -i HOME="$HOME" PATH="$HOME/.cargo/bin:$brew/bin:/usr/bin:/bin" \
	IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-17.0}" \
	SPIRV_INCLUDE="${SPIRV_INCLUDE:-$brew/include}" \
	${VKD3D_SRC:+VKD3D_SRC="$VKD3D_SRC"} \
	cargo build --manifest-path "$repo/Cargo.toml" -p apple --release --target "$target"
