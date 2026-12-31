#!/bin/sh
# engine-deps.sh: where the engine crates' C sources are, made once when absent. Prints the
# two exports the engine's build reads (VKD3D_SRC, SPIRV_INCLUDE), for `eval`. The sources are
# vkd3d 2.2 with third_party/vkd3d.patch and its two generated parsers, and the SPIR-V headers:
# `make engine-deps` fetches and makes them, under V1Z_DEPS (default ~/build/v1z-deps, where
# the build box keeps them; a Mac's ~/src/V1Z-deps is taken when it is already made).
set -eu
cd "$(dirname "$0")/.."
made() { [ -s "$1/libs/vkd3d-shader/hlsl.tab.c" ] && [ -s "$1/libs/vkd3d-shader/preproc.tab.c" ]; }
headers() { [ -s "$1/spirv/unified1/spirv.h" ]; }
D=${V1Z_DEPS:-$HOME/build/v1z-deps}
src=${VKD3D_SRC:-}
if [ -z "$src" ]; then
  for d in "$D" "$HOME/src/V1Z-deps"; do
    if made "$d/vkd3d-dl/vkd3d-2.2"; then src=$d/vkd3d-dl/vkd3d-2.2; break; fi
  done
fi
inc=${SPIRV_INCLUDE:-}
if [ -z "$inc" ]; then
  for d in "$D/spirv-include" "$D/SPIRV-Headers/include" "$HOME/src/V1Z-deps/SPIRV-Headers/include" \
    /opt/homebrew/include /usr/local/include /usr/include; do
    if headers "$d"; then inc=$d; break; fi
  done
fi
if [ -z "$src" ] || ! made "$src" || [ -z "$inc" ] || ! headers "$inc"; then
  src=$D/vkd3d-dl/vkd3d-2.2
  inc=$D/SPIRV-Headers/include
  # ! make's own output goes to stderr: stdout is the two exports and nothing else.
  make engine-deps DEPS="$D" VKD3D_SRC="$src" SPIRV_INCLUDE="$inc" FLEX=flex BISON=bison UNAME=Linux >&2
fi
made "$src" || { echo "engine-deps: no vkd3d source at $src" >&2; exit 1; }
headers "$inc" || { echo "engine-deps: no SPIR-V headers at $inc" >&2; exit 1; }
echo "export VKD3D_SRC='$src' SPIRV_INCLUDE='$inc'"
