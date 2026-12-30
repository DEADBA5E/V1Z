#!/bin/sh
# The hive's merge gate for v1z: the tests, and that what is being merged is GitHub's main as it
# is or as it was. A change reaches main on GitHub (a pull request, its review and checks there)
# and comes here with `sh hive/sync.sh`. hive mq writes every commit it merges again (its own
# committer, a trailer), so the hive's commits carry other ids than GitHub's: what is held equal
# is the tree. A tree GitHub's main never had is refused here, so the two never part.
cd "$(dirname "$0")/.." || exit 1
sh test.sh || exit 1
UP=${V1Z_UPSTREAM:-https://github.com/DEADBA5E/V1Z.git}
git fetch -q "$UP" main || { echo "gate: could not read $UP" >&2; exit 1; }
T=$(git rev-parse 'HEAD^{tree}')
if ! git log --first-parent --format=%T -400 FETCH_HEAD | grep -qx "$T"; then
  echo "gate: this tree ($(git rev-parse --short HEAD)) is not one GitHub's main has had." >&2
  echo "gate: send the change to GitHub as a pull request (HIVE.md), then sh hive/sync.sh" >&2
  exit 1
fi
echo "gate ok: the tree is GitHub's main's"
