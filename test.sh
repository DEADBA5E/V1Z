#!/bin/sh
# v1z gate: the repo kit's files exist, the descriptor (repo.json) names its
# scripts, and the workspace is clippy-clean, tested, with the web checks green.
#
# The real check is `make check`: clippy + tests on the pure crates and the
# engine crates (the engine builds against vkd3d), then tsc + vitest on web/hud
# and web/site. It needs the toolchain (cargo, rustc, clippy, go, node) and,
# for the engine, the vkd3d source the Makefile's engine-deps rule builds.
set -e
cd "$(dirname "$0")" || exit 1

for f in README.md AGENTS.md repo.json validate.json public/index.html \
  Cargo.toml go.work Makefile; do
  [ -e "$f" ] || { echo "missing $f" >&2; exit 1; }
done
for k in name about platforms queue host public scripts test merge check build validate; do
  grep -q "\"$k\"" repo.json || { echo "repo.json has no $k" >&2; exit 1; }
done

make check

echo ok
