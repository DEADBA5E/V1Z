#!/usr/bin/env bash
# Wrap the SwiftPM executable in a minimal, ad-hoc signed .app bundle.
set -euo pipefail

bin="$1"
app="$2"
here="$(cd "$(dirname "$0")/.." && pwd)"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/V1Z"
cp "$here/Resources/Info.plist" "$app/Contents/Info.plist"
codesign --force --sign - "$app" >/dev/null
echo "built $app"
