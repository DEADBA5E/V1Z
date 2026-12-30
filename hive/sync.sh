#!/bin/sh
# sync.sh: bring GitHub's main into the hive's v1z through hive mq, commit for commit. Run it in
# a hive clone of v1z (origin is hq). hive mq writes each commit again, so the ids differ and the
# trees are what match: it finds the commit of GitHub's main whose tree the hive's main has, and
# brings every commit after it, one for one (so the two count the same commits, and a build
# number means the same on both). It does nothing when the trees are level, and stops when the
# hive's main has a tree GitHub's never had (the gate refuses those, so that is a repair for a
# person).
set -eu
cd "$(dirname "$0")/.."
UP=${V1Z_UPSTREAM:-https://github.com/DEADBA5E/V1Z.git}
git fetch -q origin main
git fetch -q "$UP" main
NEW=$(git rev-parse FETCH_HEAD)
HT=$(git rev-parse 'origin/main^{tree}')
if [ "$(git rev-parse "$NEW^{tree}")" = "$HT" ]; then
  echo "sync: level with GitHub's $(git rev-parse --short "$NEW")"
  exit 0
fi
AT=$(git log --first-parent --format='%H %T' -400 "$NEW" | grep " $HT\$" | head -1 | cut -d' ' -f1)
if [ -z "$AT" ]; then
  echo "sync: the hive's main ($(git rev-parse --short origin/main)) has a tree GitHub's main never had: they have parted" >&2
  exit 1
fi
W=$(mktemp -d "${TMPDIR:-/tmp}/v1z-sync.XXXXXX")
trap 'git worktree remove --force "$W" > /dev/null 2>&1 || true' EXIT
git worktree add -q --detach "$W" origin/main
for c in $(git rev-list --reverse --first-parent "$AT..$NEW"); do
  if [ "$(git rev-list --parents -n 1 "$c" | wc -w)" -gt 2 ]; then
    git -C "$W" cherry-pick --allow-empty -m 1 "$c" > /dev/null
  else
    git -C "$W" cherry-pick --allow-empty "$c" > /dev/null
  fi
done
[ "$(git -C "$W" rev-parse 'HEAD^{tree}')" = "$(git rev-parse "$NEW^{tree}")" ] ||
  { echo "sync: the commits brought over do not make GitHub's tree" >&2; exit 1; }
B=upstream/$(git rev-parse --short "$NEW")
git push -q -f origin "$(git -C "$W" rev-parse HEAD):refs/heads/$B"
R=$W.html
esc() { sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'; }
{
  echo '<!doctype html><meta charset=utf-8><title>v1z: GitHub main comes in</title>'
  echo '<body style="background:#0b0d12;color:#c8d3e0;font:15px/1.5 system-ui;max-width:900px;margin:2em auto;padding:0 1em">'
  echo "<h1>v1z: GitHub's main comes in</h1>"
  echo "<p>The hive's main takes the commits merged on github.com/DEADBA5E/V1Z since <code>$(git rev-parse --short "$AT")</code>, up to <code>$(git rev-parse --short "$NEW")</code>, one for one. They were reviewed and checked there; the hive's gate runs its tests on them on every platform, and holds that the tree is GitHub's.</p>"
  echo '<h2>Commits</h2><pre style="background:#06070b;padding:1em;overflow:auto;font:12px/1.5 ui-monospace,monospace">'
  git log --first-parent --format='%h  %an  %s' "$AT..$NEW" | esc
  echo '</pre><h2>Files</h2><pre style="background:#06070b;padding:1em;overflow:auto;font:12px/1.4 ui-monospace,monospace">'
  git diff --stat "$AT" "$NEW" | tail -60 | esc
  echo '</pre><h2>Deploy</h2><p>None. A push to main builds: on the Mac build box the iPhone app goes to TestFlight (hive/build.sh).</p></body>'
} > "$R"
hive mq -report "$R" v1z "$B"
