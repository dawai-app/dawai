#!/bin/bash
# macturn.sh <pr>: ./check full on HEAD of /work/dawai, alone, then merges exactly that commit if it passed and all of main is
# in it. The yeses are on the parts, so look at those before starting it. Log: /work/logs/mac-<pr>.end and .out
cd /work/dawai; PR=$1; H=$(git rev-parse HEAD); L=/work/logs/mac-$PR; export CARGO_BUILD_JOBS=3; : > $L.end
ok() {
 git fetch -q origin || { echo "no fetch"; return 1; }
 moved=$(git diff --name-only HEAD...origin/main | grep -v '^CHANGELOG.md$'); [ -z "$moved" ] || { echo "main moved: $moved"; return 1; }
 [ "$(git rev-parse HEAD)" = "$H" ] && [ -z "$(git status --short)" ] || { echo "copy not clean"; return 1; }
 [ "$(gh pr view $PR --json headRefOid -q .headRefOid)" = "$H" ] || { echo "branch moved"; return 1; }
}
{ echo "$H before $(date -u +%T) load $(cat /proc/loadavg)"
if ! ok; then echo "NOT started"; else
 ./check full > $L.out 2>&1; e=$?
 echo "exit $e after $(date -u +%T) load $(cat /proc/loadavg)"; tail -1 $L.out
 if [ $e = 0 ] && grep -q '^PASSED: full' $L.out && ok; then gh pr merge $PR --squash --match-head-commit $H; echo "merge exit $?"; else echo "NOT merged"; fi
fi; echo done; } >> $L.end 2>&1
