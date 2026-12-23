#!/bin/bash
# turn.sh <pr> [<the reviewer whose word it needs>]: full check on HEAD, then merge that commit only if all holds
cd /work/dawai; PR=$1; WORD=$2; H=$(git rev-parse HEAD); L=/work/logs/turn-$PR; : > $L.end
ok() {
 git fetch -q origin || return 1
 moved=$(git diff --name-only HEAD...origin/main | grep -v '^CHANGELOG.md$'); [ -z "$moved" ] || { echo "main moved: $moved"; return 1; }
 [ "$(git rev-parse HEAD)" = $H ] && [ -z "$(git status --short)" ] || { echo "copy not clean"; return 1; }
 [ "$(gh pr view $PR --json headRefOid -q .headRefOid)" = $H ] || { echo "branch moved"; return 1; }
 gh pr view $PR --json comments -q '.comments[].body' | tr -d '\r' | grep -q "^Yes: chief-architect $H" || { echo "no yes on $H"; return 1; }
 [ -z "$WORD" ] || gh pr view $PR --json comments -q ".comments[].body" | tr -d '\r' | grep -qE "^Reviewer \($WORD\): (\*\*)?yes to ${H:0:7}" || { echo "no word from $WORD on $H"; return 1; }
}
{ echo "$H before $(date -u +%T) load $(cat /proc/loadavg)"
if ! ok; then echo "NOT started"; else
 CARGO_INCREMENTAL=0 ./check full > $L.out 2>&1; e=$?
 echo "exit $e after $(date -u +%T) load $(cat /proc/loadavg)"
 if [ $e = 0 ] && ok; then gh pr merge $PR --squash --match-head-commit $H; echo "merge exit $?"; else echo "NOT merged"; fi
fi; echo done; } >> $L.end 2>&1
