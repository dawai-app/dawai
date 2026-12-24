#!/bin/bash
# merge.sh <pr> <commit>: merges only if GitHub's full check passed on exactly that commit and all of main is in it
pr=$1; c=$2; cd /work/trials/joined || exit 1
git fetch -q origin
read -r run st con < <(/work/trials/ghrun.sh $c)
job=$(gh api repos/dawai-app/dawai/actions/runs/$run/jobs -q '.jobs[0].id')
gh api --allow-escape-sequences repos/dawai-app/dawai/actions/jobs/$job/logs > /work/logs/gh-$run
head=$(gh pr view $pr --json headRefOid -q .headRefOid)
extra=$(git diff --name-only $c...origin/main | grep -v '^CHANGELOG.md$')
yes=$(gh pr view $pr --json comments -q '.comments[].body' | grep -c "^Yes: chief-architect $c")
echo "run $run $st $con; head $head; extra [$extra]; chief yes $yes"
grep -E 'PASSED: full|FAILED' /work/logs/gh-$run | head -5
if [ "$st" = completed ] && [ "$con" = success ] && grep -q 'PASSED: full' /work/logs/gh-$run && [ "$head" = "$c" ] && [ -z "$extra" ] && { [ "$yes" -gt 0 ] || [ "$3" = yes-holds ]; }; then
  gh pr merge $pr --squash --match-head-commit $c && sleep 2 && gh pr view $pr --json state,mergeCommit -q '.state,.mergeCommit.oid'
else echo NOT MERGED; exit 1; fi
