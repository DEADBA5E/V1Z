#!/usr/bin/env bash
set -euo pipefail

# mirror-github.sh — mirror V1Z's hq main up to GitHub (github.com/DEADBA5E/V1Z).
#
# hq is the source of truth; GitHub is the peer mirror. When hq's main holds
# commits GitHub lacks, this fast-forwards GitHub's main to it. When GitHub is
# equal to or ahead of hq, it changes nothing (a GitHub main holding commits hq
# lacks is reported and fails: the mirror never rewrites GitHub; those merge on
# hq through hive mq).
#
# Run as a recurring task:
#   hive q add -kind task -every 5m -title "mirror v1z hq→github" default ~/projects/v1z \
#     "git fetch -q origin && git show origin/main:scripts/mirror-github.sh | bash -s"

: "${GH_URL:=github}"     # GitHub, the mirror: the clone's remote, or a URL
: "${HQ_URL:=origin}"     # hq's git host (the truth): the clone's remote, or a URL
: "${GH_KEY:=$HOME/.ssh/deadba5e_v1z_push}" # read-write deploy key, auths as DEADBA5E/V1Z
: "${REPO:=v1z}"
: "${DIR:=$HOME/projects/$REPO}"

gh_ssh="ssh -i $GH_KEY -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new"
say() { printf '%s\n' "$*"; }

[ -d "$DIR" ] || { say "mirror: no clone at $DIR" >&2; exit 1; }

git -C "$DIR" fetch -q "$HQ_URL" +refs/heads/main:refs/remotes/origin/main
git -C "$DIR" -c core.sshCommand="$gh_ssh" fetch -q "$GH_URL" +refs/heads/main:refs/remotes/github/main

hq_main="$(git -C "$DIR" rev-parse refs/remotes/origin/main)"
gh_main="$(git -C "$DIR" rev-parse refs/remotes/github/main)"

if [ "$hq_main" = "$gh_main" ]; then
  say "mirror: github is at hq (${hq_main:0:12}); nothing to do"
  exit 0
fi

if ! git -C "$DIR" merge-base --is-ancestor "$gh_main" "$hq_main"; then
  say "mirror: github (${gh_main:0:12}) holds commits hq (${hq_main:0:12}) lacks; refusing to rewrite it:" >&2
  git -C "$DIR" log --oneline "$hq_main..$gh_main" >&2
  exit 1
fi

count="$(git -C "$DIR" rev-list --count "$gh_main..$hq_main")"
git -C "$DIR" -c core.sshCommand="$gh_ssh" push -q "$GH_URL" "$hq_main:refs/heads/main"
say "mirror: pushed $count commit(s) to github (${gh_main:0:12} → ${hq_main:0:12})"
