#!/bin/sh
# The hive's merge gate for v1z: the tests, and that what is being merged is GitHub's main or
# behind it. This repo has one main in two places; a commit reaches it on GitHub (a pull request,
# its review and checks there) and comes here with `sh hive/sync.sh`. A commit GitHub's main does
# not hold is refused here, so the two never part.
cd "$(dirname "$0")/.." || exit 1
sh test.sh || exit 1
UP=${V1Z_UPSTREAM:-https://github.com/DEADBA5E/V1Z.git}
git fetch -q "$UP" main || { echo "gate: could not read $UP" >&2; exit 1; }
if ! git merge-base --is-ancestor HEAD FETCH_HEAD; then
  echo "gate: $(git rev-parse --short HEAD) is not on GitHub's main." >&2
  echo "gate: send the change to GitHub as a pull request (HIVE.md), then sh hive/sync.sh" >&2
  exit 1
fi
echo "gate ok: on GitHub's main"
