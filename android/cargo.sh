#!/bin/sh
# cargo for the android crate, for the ABI in hand: sh android/cargo.sh build --profile droid
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
. "$repo/android/env.sh"
cmd="$1"; shift
exec cargo "$cmd" --manifest-path "$repo/Cargo.toml" -p android --target "$triple" "$@"
