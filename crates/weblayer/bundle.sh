#!/bin/sh
set -eu
bin=${1:?usage: bundle.sh BINARY APP}
app=${2:?usage: bundle.sh BINARY APP}
name=$(basename "$bin")
root=${CEF_PATH:-$(dirname "$bin")/build}
cef=$(find "$root" -maxdepth 5 -name "Chromium Embedded Framework.framework" -type d -prune -exec stat -f "%m %N" {} + | sort -rn | head -1 | cut -d" " -f2-)
[ -n "$cef" ] || { echo "no Chromium Embedded Framework under $root (set CEF_PATH)" >&2; exit 1; }
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks"
cp "$bin" "$app/Contents/MacOS/$name"
[ ! -f "$(dirname "$bin")/l1nk" ] || cp "$(dirname "$bin")/l1nk" "$app/Contents/MacOS/l1nk"
cp -R "$cef" "$app/Contents/Frameworks/"
plist() {
  cat > "$1/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$2</string>
<key>CFBundleIdentifier</key><string>$3</string>
<key>CFBundleName</key><string>$2</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0.0</string>
<key>CFBundleVersion</key><string>1.0.0</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
$4
</dict></plist>
PLIST
}
plist "$app" "$name" "com.deadv1z.$name" "<key>NSMicrophoneUsageDescription</key><string>V1Z draws the visuals from the audio input you pick in the HUD.</string>
<key>NSAudioCaptureUsageDescription</key><string>V1Z draws the visuals from the system audio when you pick it in the HUD.</string>"
for kind in "" " (GPU)" " (Renderer)" " (Plugin)" " (Alerts)"; do
  helper="$app/Contents/Frameworks/$name Helper$kind.app"
  mkdir -p "$helper/Contents/MacOS"
  cp "$app/Contents/MacOS/$name" "$helper/Contents/MacOS/$name Helper$kind"
  id=$(echo "helper$kind" | tr -d ' ()' | tr 'A-Z' 'a-z')
  plist "$helper" "$name Helper$kind" "com.deadv1z.$name.$id" "<key>LSUIElement</key><true/>"
done
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
echo "$app"
