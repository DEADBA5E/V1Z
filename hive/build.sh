#!/bin/sh
# The hive's build of v1z (repo.json's build script; hive build runs it on every build box after
# a push to main, and publishes bin/v1z, one line saying what became of the build).
#   the Mac build box   the iPhone app, signed and sent to TestFlight (apple/ios/ship.sh), when
#                       this commit is on main; any other tree is only checked against App Store
#                       Connect, so a branch never uploads
#   linux               nothing is built here
set -eu
cd "$(dirname "$0")/.."
SHA=$(git rev-parse --short HEAD)
receipt() {
  words=$(printf '%s' "$1" | tr -d '"\\%$`')
  mkdir -p bin
  rm -f bin/v1z
  if [ "$(uname)" = Darwin ]; then
    printf '#include <stdio.h>\nint main(void){puts("%s");return 0;}\n' "$words" |
      xcrun clang -arch arm64 -x c - -o bin/v1z
  else
    printf '#!/bin/sh\necho "%s"\n' "$words" > bin/v1z
    chmod +x bin/v1z
  fi
  bin/v1z
}
if [ "$(uname)" != Darwin ]; then
  receipt "v1z $SHA: the iPhone app is the Mac build box's to build; nothing is built on $(uname)"
  exit 0
fi
V=${HIVE_VAR:-$HOME/.hive/var}
if [ ! -s "$V/asc.env" ]; then
  receipt "v1z $SHA: this Mac holds no App Store Connect key; the iPhone app ships from the build box"
  exit 0
fi
D=${V1Z_DEPS:-$HOME/build/v1z-deps}
[ -n "${VKD3D_SRC:-}" ] || [ ! -d "$D/vkd3d-dl/vkd3d-2.2" ] || export VKD3D_SRC="$D/vkd3d-dl/vkd3d-2.2"
[ -n "${SPIRV_INCLUDE:-}" ] || [ ! -d "$D/spirv-include" ] || export SPIRV_INCLUDE="$D/spirv-include"
mode=--check
git fetch -q origin main 2> /dev/null || true
if git merge-base --is-ancestor HEAD origin/main 2> /dev/null && [ -z "$(git status --porcelain --untracked-files=no)" ]; then
  mode=
fi
L=$(mktemp "${TMPDIR:-/tmp}/v1z-build.XXXXXX")
if sh apple/ios/ship.sh $mode > "$L" 2>&1; then
  cat "$L"
  receipt "v1z $SHA: $(tail -1 "$L" | cut -c1-300)"
else
  cat "$L" >&2
  receipt "v1z $SHA: the iPhone app did not ship: $(tail -1 "$L" | cut -c1-300)"
  exit 1
fi
