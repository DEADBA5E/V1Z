#!/bin/sh
# sync.sh: bring GitHub's main into the hive's v1z, through hive mq, as a fast-forward: the same
# commits, so the two mains stay one. Run it in a hive clone of v1z (origin is hq). It does nothing
# when the two are level, and stops when the hive's main holds a commit GitHub's does not (the
# gate refuses those, so that is a repair for a person).
set -eu
cd "$(dirname "$0")/.."
UP=${V1Z_UPSTREAM:-https://github.com/DEADBA5E/V1Z.git}
git fetch -q origin main
git fetch -q "$UP" main
NEW=$(git rev-parse FETCH_HEAD)
OLD=$(git rev-parse origin/main)
if [ "$NEW" = "$OLD" ]; then
  echo "sync: level at $(git rev-parse --short "$OLD")"
  exit 0
fi
if ! git merge-base --is-ancestor "$OLD" "$NEW"; then
  echo "sync: the hive's main ($(git rev-parse --short "$OLD")) is not behind GitHub's ($(git rev-parse --short "$NEW")): they have parted" >&2
  exit 1
fi
B=upstream/$(git rev-parse --short "$NEW")
git push -q origin "$NEW:refs/heads/$B"
R=$(mktemp -t v1z-sync).html
esc() { sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'; }
{
  echo '<!doctype html><meta charset=utf-8><title>v1z: GitHub main comes in</title>'
  echo '<body style="background:#0b0d12;color:#c8d3e0;font:15px/1.5 system-ui;max-width:900px;margin:2em auto;padding:0 1em">'
  echo "<h1>v1z: GitHub's main comes in</h1>"
  echo "<p>The hive's main moves from <code>$(git rev-parse --short "$OLD")</code> to <code>$(git rev-parse --short "$NEW")</code>, a fast-forward: these are the commits merged on github.com/DEADBA5E/V1Z, reviewed and checked there. The hive's gate runs its tests on them on every platform.</p>"
  echo '<h2>Commits</h2><pre style="background:#06070b;padding:1em;overflow:auto;font:12px/1.5 ui-monospace,monospace">'
  git log --format='%h  %an  %s' "$OLD..$NEW" | esc
  echo '</pre><h2>Files</h2><pre style="background:#06070b;padding:1em;overflow:auto;font:12px/1.4 ui-monospace,monospace">'
  git diff --stat "$OLD" "$NEW" | tail -60 | esc
  echo '</pre><h2>Deploy</h2><p>None. A push to main builds: on the Mac build box the iPhone app goes to TestFlight (hive/build.sh).</p></body>'
} > "$R"
hive mq -report "$R" v1z "$B"
