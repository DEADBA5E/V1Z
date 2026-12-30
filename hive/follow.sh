#!/bin/sh
# follow.sh: build main when it has moved. The hive's build box keeps a plain clone of this repo
# and runs this as a recurring hive task: it fast-forwards the clone to its origin's main and,
# when that brought a new commit (or the last build of this commit did not finish), runs
# hive/build.sh, which on the Mac that signs sends the iPhone app to TestFlight.
set -eu
cd "$(dirname "$0")/.."
export PATH=$HOME/.cargo/bin:/opt/homebrew/bin:$PATH
git fetch -q origin main
[ "$(git symbolic-ref --short -q HEAD)" = main ] || git checkout -q main
git merge -q --ff-only origin/main
SHA=$(git rev-parse HEAD)
DONE=$(git rev-parse --git-dir)/hive-built
if [ "$(cat "$DONE" 2> /dev/null)" = "$SHA" ]; then
  echo "follow: main is at $(git rev-parse --short HEAD), already built"
  exit 0
fi
sh hive/build.sh
echo "$SHA" > "$DONE"
