#!/bin/bash
# Makes the tickets issues.py wrote, under epic #1730 and on the board. Skips those made already.
# issues.sh DIR [M1 G0 …]: only those, or all
D=$1; shift
for k in ${@:-$(cat $D/order)}; do
  if [ -s $D/$k.number ]; then echo "$k $(cat $D/$k.number), there already"; continue; fi
  U=$(gh issue create -R dawai-app/dawai --title "$(cat $D/$k.title)" --body-file $D/$k.md) || exit 1
  N=${U##*/}
  echo $N > $D/$k.number
  ID=$(gh api repos/dawai-app/dawai/issues/$N --jq .id)
  gh api repos/dawai-app/dawai/issues/1730/sub_issues -F sub_issue_id=$ID >/dev/null || echo "sub-issue: failed $N"
  gh project item-add 1 --owner dawai-app --url "$U" >/dev/null || echo "board: failed $N"
  echo "$k $N"
done
