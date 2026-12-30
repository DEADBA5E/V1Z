#!/bin/sh
# Make a V1Z.app that runs on its own, wherever it is opened from. PRESETS and
# TEXTURES pick the ones to ship; CEF=1 adds Chromium for --layer; SIGN names
# the identity to sign with.
set -eu
bin=${1:?usage: bundle.sh BINARY APP}
app=${2:?usage: bundle.sh BINARY APP}
repo=$(cd "$(dirname "$0")/../.." && pwd)
name=$(basename "$bin")
presets=${PRESETS:-$repo/web/site/public/presets}
textures=${TEXTURES:-$repo/web/site/public/milkdrop/textures}
sign=${SIGN:--}

if otool -L "$bin" | tail -n +2 | grep -vE '^[[:space:]]*(/usr/lib/|/System/)' >&2; then
	echo "$bin needs the libraries above, which another Mac does not have: build it with VKD3D_STATIC=1" >&2
	exit 1
fi

rm -rf "$app"
resources="$app/Contents/Resources"
mkdir -p "$app/Contents/MacOS" "$resources/milkdrop"
cp "$bin" "$app/Contents/MacOS/$name"
[ ! -f "$(dirname "$bin")/l1nk" ] || cp "$(dirname "$bin")/l1nk" "$app/Contents/MacOS/l1nk"
cp -R "$repo/crates/milkdrop/root/data" "$resources/milkdrop/data"
cp -R "$repo/assets/artwork" "$resources/artwork"
cp "$repo/assets/presets.json" "$resources/presets.json"
mkdir -p "$resources/scenes"
cp "$repo"/android/scenes/*.wgsl "$resources/scenes/"
cp -R "$repo/android/scenes/thumbs" "$resources/scenes/"
cp -RL "$presets" "$resources/Presets"
cp -RL "$textures" "$resources/Textures"

plist() {
	cat >"$1/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$2</string>
<key>CFBundleIdentifier</key><string>$3</string>
<key>CFBundleName</key><string>$4</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0.0</string>
<key>CFBundleVersion</key><string>1.0.0</string>
<key>LSMinimumSystemVersion</key><string>${MACOSX_DEPLOYMENT_TARGET:-14.0}</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
$5
</dict></plist>
PLIST
	plutil -lint -s "$1/Contents/Info.plist"
}
plist "$app" "$name" com.deadv1z.v1z V1Z "<key>LSApplicationCategoryType</key><string>public.app-category.music</string>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
<key>NSAudioCaptureUsageDescription</key><string>V1Z draws the visuals from the system audio when you pick it in the HUD.</string>
<key>NSBonjourServices</key><array><string>_v1z._tcp</string><string>_l1nk._tcp</string></array>
<key>NSLocalNetworkUsageDescription</key><string>V1Z follows your decks and serves its remote on this network.</string>
<key>NSMicrophoneUsageDescription</key><string>V1Z draws the visuals from the audio input you pick in the HUD.</string>"

if [ "${CEF:-}" = 1 ]; then
	root=${CEF_PATH:-$(dirname "$bin")/build}
	cef=$(find "$root" -maxdepth 5 -name "Chromium Embedded Framework.framework" -type d -prune -exec stat -f "%m %N" {} + | sort -rn | head -1 | cut -d" " -f2-)
	[ -n "$cef" ] || { echo "no Chromium Embedded Framework under $root (set CEF_PATH)" >&2; exit 1; }
	mkdir -p "$app/Contents/Frameworks"
	cp -R "$cef" "$app/Contents/Frameworks/"
	for kind in "" " (GPU)" " (Renderer)" " (Plugin)" " (Alerts)"; do
		helper="$app/Contents/Frameworks/$name Helper$kind.app"
		mkdir -p "$helper/Contents/MacOS"
		cp "$bin" "$helper/Contents/MacOS/$name Helper$kind"
		id=$(echo "helper$kind" | tr -d ' ()' | tr 'A-Z' 'a-z')
		plist "$helper" "$name Helper$kind" "com.deadv1z.v1z.$id" "$name Helper$kind" "<key>LSUIElement</key><true/>"
	done
fi
codesign --force --deep --sign "$sign" "$app"
codesign --verify --deep --strict "$app"
echo "$app"
