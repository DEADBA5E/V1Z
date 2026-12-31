#!/bin/sh
# v1z gate (ported from deadsh0w's): the repo kit's files exist, the descriptor
# (repo.json) names its scripts, and the pure crates + Go backend are tested.
#
# The engine crates (milkdrop, show, stage, v1z) build against vkd3d and are
# gated by the deploy, not the merge gate; the platform crates (android, apple,
# web, trackweb) are gated on their own hosts. rustfmt and clippy -D warnings
# are not yet enforced here: the v1z tree is not formatted to them, and a
# reformat is its own change, not a gate.
set -e
cd "$(dirname "$0")" || exit 1

for f in README.md AGENTS.md repo.json validate.json public/index.html \
  Cargo.toml go.work Makefile; do
  [ -e "$f" ] || { echo "missing $f" >&2; exit 1; }
done
for k in name about platforms queue host public scripts test merge check build validate; do
  grep -q "\"$k\"" repo.json || { echo "repo.json has no $k" >&2; exit 1; }
done

# A linux host with no GPU draws the wgpu tests with mesa's software Vulkan
# (lavapipe), fetched with nix when no Vulkan driver is set up. Slower, and
# still a fair judge: the same machine, the same run.
if [ "$(uname -s)" = Linux ] && [ -z "${VK_ICD_FILENAMES:-}${VK_DRIVER_FILES:-}" ] \
  && ! ls /usr/share/vulkan/icd.d/*.json /etc/vulkan/icd.d/*.json >/dev/null 2>&1 \
  && command -v nix >/dev/null 2>&1; then
  mesa="$(nix build --no-link --print-out-paths nixpkgs#mesa 2>/dev/null | head -1)"
  loader="$(nix build --no-link --print-out-paths nixpkgs#vulkan-loader 2>/dev/null | head -1)"
  icd="$(ls "$mesa"/share/vulkan/icd.d/lvp_icd.*.json 2>/dev/null | head -1)"
  if [ -n "$icd" ] && [ -n "$loader" ]; then
    export VK_ICD_FILENAMES="$icd"
    export LD_LIBRARY_PATH="$loader/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  fi
fi

# rustup's cargo ahead of Homebrew's: the gate runs the first cargo/rustc on
# PATH, and a Mac with Homebrew's rust has an older one there. The workspace's
# crates need a rustc newer than Homebrew's 1.88 (egui 0.38 needs 1.95), and the
# repo's own build already puts rustup first (apple/ios/ship.sh); match it.
if [ -x "$HOME/.cargo/bin/cargo" ] && [ -x "$HOME/.cargo/bin/rustc" ]; then
  PATH="$HOME/.cargo/bin:$PATH"
  export PATH
fi

gate='set -e
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0
PURE="autopilot dmx droid hud hudlayer mix prodjlink render scene scenes tracker whep"
cargo test $(for c in $PURE; do printf " -p %s" "$c"; done)
(cd backend && go vet ./... && go test ./...)'

if command -v cargo >/dev/null 2>&1 \
  && command -v rustc >/dev/null 2>&1 \
  && command -v go >/dev/null 2>&1; then
  sh -c "$gate"
elif command -v nix >/dev/null 2>&1; then
  nix shell \
    nixpkgs#cargo nixpkgs#rustc nixpkgs#go \
    -c sh -c "$gate"
else
  echo "no cargo/go toolchain and no nix to fetch them" >&2
  exit 1
fi

echo ok
