cd /work/dawai; H=b7b56fbc4439dd3da83e4f89cbf0af6846bfb124
for i in $(seq 9); do gh pr view 421 --json comments -q '.comments[].body' | grep -q "^Yes: chief-architect $H" && break; sleep 10; done
gh pr view 421 --json comments -q '.comments[].body' | grep "^Yes:"
git fetch -q; moved=$(git diff --name-only HEAD...origin/main | grep -v '^CHANGELOG.md$')
if gh pr view 421 --json comments -q '.comments[].body' | grep -q "^Yes: chief-architect $H" && [ -z "$moved" ] && [ "$(git rev-parse HEAD)" = $H ] && [ -z "$(git status --short)" ] && grep -q '^exit 0' /work/logs/full.end; then gh pr merge 421 --squash --match-head-commit $H; else echo "NOT merged: moved=[$moved]"; fi
sleep 2; gh pr view 421 --json state,mergeCommit -q '.state+" "+(.mergeCommit.oid//"")'; gh issue view 417 --json state -q .state
