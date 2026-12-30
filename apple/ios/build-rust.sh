#!/bin/sh
# What the Xcode project runs before it compiles: the pages the show serves,
# the folder it plays from, and the show itself as a static library.
set -eu
case "${PLATFORM_NAME:-iphonesimulator}" in
iphoneos) target=aarch64-apple-ios ;;
*) target=aarch64-apple-ios-sim ;;
esac
repo="$(cd "$(dirname "$0")/../.." && pwd)"
brew="$(/opt/homebrew/bin/brew --prefix 2>/dev/null || echo /opt/homebrew)"
path="$PATH:$HOME/.cargo/bin:$brew/opt/rustup/bin:$brew/bin"

# ! Xcode's own settings (SDKROOT and more) break the tools cargo builds for this Mac.
clean() {
	env -i HOME="$HOME" PATH="$path" \
		IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-17.0}" \
		SPIRV_INCLUDE="${SPIRV_INCLUDE:-$brew/include}" \
		${VKD3D_SRC:+VKD3D_SRC="$VKD3D_SRC"} \
		"$@"
}
page() { # tool, script, what it makes
	if PATH="$path" command -v "$1" >/dev/null; then
		clean sh "$repo/android/$2.sh" >/dev/null
	elif [ ! -d "$repo/$3" ]; then
		echo "error: $1 is not on PATH and $3 is not built: see android/$2.sh" >&2
		exit 1
	fi
}
page esbuild hud web/hud/dist
page wasm-bindgen web target/trackweb/dist
sh "$repo/android/bundle.sh" "$repo/target/ios/bundle"
clean cargo build --manifest-path "$repo/Cargo.toml" -p apple --release --target "$target" --target-dir "$repo/target/ios"
