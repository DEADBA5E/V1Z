#!/bin/sh
# Build, install and start V1Z on the connected droid.
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
sh "$repo/android/build.sh" | tail -1
adb install -r "$repo/target/android/V1Z.apk" | tail -1
adb shell am force-stop com.deadv1z.tv
adb logcat -c
adb shell am start -n com.deadv1z.tv/.MainActivity | tail -1
