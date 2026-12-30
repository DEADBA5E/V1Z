#!/bin/sh
# The hive's test of this repo: the kit's files, then the crates that build on any host with no
# GPU, display or phone: the link, the tracker and its model, the scene prologue. The apps and the
# renderer build on their own platforms (android/build.sh, apple/ios/ship.sh), and GitHub's check
# runs the Go side (god vet, god test). `sh test.sh kit` is the kit alone.
cd "$(dirname "$0")" || exit 1
for f in README.md AGENTS.md HIVE.md repo.json public/index.html hive/build.sh hive/gate.sh hive/sync.sh; do
  [ -e "$f" ] || { echo "missing $f" >&2; exit 1; }
done
for k in name about platforms queue host public scripts test merge check build; do
  grep -q "\"$k\"" repo.json || { echo "repo.json has no $k" >&2; exit 1; }
done
for f in hive/build.sh hive/gate.sh hive/sync.sh; do
  sh -n "$f" || exit 1
done
echo "kit ok"
[ "${1:-}" = kit ] && exit 0
cargo test -q -p prodjlink -p droid -p tracker -p scene || exit 1
echo ok
