#!/bin/sh
# v1z gate: the repo kit's files exist, the descriptor (repo.json) names its
# scripts, and the workspace is clippy-clean, tested, with the web checks green.
#
# The real check is `make check`: clippy + tests on the pure crates and the
# engine crates (the engine builds against vkd3d), then tsc + vitest on web/hud
# and web/site. It needs cargo + clippy + go + node; on a host where the Rust
# toolchain lacks the clippy component (wing1's cargo comes from nix), the gate
# runs in a nix shell that provides the full toolchain.
set -e
cd "$(dirname "$0")" || exit 1

for f in README.md AGENTS.md repo.json validate.json public/index.html \
  Cargo.toml go.work Makefile; do
  [ -e "$f" ] || { echo "missing $f" >&2; exit 1; }
done
for k in name about platforms queue host public scripts test merge check build validate; do
  grep -q "\"$k\"" repo.json || { echo "repo.json has no $k" >&2; exit 1; }
done

gate='make check'
if command -v cargo >/dev/null 2>&1 \
  && command -v rustc >/dev/null 2>&1 \
  && command -v clippy-driver >/dev/null 2>&1 \
  && command -v go >/dev/null 2>&1 \
  && command -v node >/dev/null 2>&1; then
  sh -c "$gate"
elif command -v nix >/dev/null 2>&1; then
  nix shell \
    nixpkgs#cargo nixpkgs#rustc nixpkgs#rustfmt nixpkgs#clippy \
    nixpkgs#go nixpkgs#nodejs \
    -c sh -c "$gate"
else
  echo "no cargo/clippy/go/node toolchain and no nix to fetch them" >&2
  exit 1
fi

echo ok
