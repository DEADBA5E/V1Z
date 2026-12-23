#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --release
cef=$(find "${CEF_PATH:?set CEF_PATH}" -maxdepth 3 -name "Chromium Embedded Framework.framework" -type d | head -1)
app=target/release/cef-layer.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks"
cp target/release/cef-layer "$app/Contents/MacOS/cef-layer"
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
<key>LSUIElement</key><string>1</string>
<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict></plist>
PLIST
}
plist "$app" cef-layer com.deadv1z.cef-layer
for kind in "" " (GPU)" " (Renderer)" " (Plugin)" " (Alerts)"; do
  name="cef-layer Helper$kind"
  helper="$app/Contents/Frameworks/$name.app"
  mkdir -p "$helper/Contents/MacOS"
  cp target/release/cef-layer "$helper/Contents/MacOS/$name"
  id=$(echo "helper$kind" | tr -d ' ()' | tr 'A-Z' 'a-z')
  plist "$helper" "$name" "com.deadv1z.cef-layer.$id"
done
echo "$app"
