#!/bin/bash
# bring.sh <checked commit now squashed in main> <commit to bring main into> <branch>: brings main in without changing a file but CHANGELOG.md, pushes, starts the full check
old=$1; c=$2; b=$3; cd /work/trials/joined || exit 1
git fetch -q origin || exit 1
stop(){ echo "STOPPED: $1"; exit 1; }
[ "$(git ls-remote origin refs/heads/main | cut -f1)" = "$(git rev-parse origin/main)" ] || stop "main is old here"
git log --oneline -3 origin/main | cat
[ -z "$(git diff --name-only $old origin/main | grep -v '^CHANGELOG.md$')" ] || stop "main has more than $old"
git merge-base --is-ancestor $old $c || stop "$old isn't in $c"
[ -z "$(git status --porcelain)" ] || stop "not clean"
git checkout -q --detach $c || stop checkout
git merge -s ours --no-commit --no-ff origin/main >/dev/null 2>&1
git checkout origin/main -- CHANGELOG.md || stop changelog
git commit -qm "Bring in main: its files are those of ${old:0:8}, which is in here already

Built with aaw (https://github.com/colinhallett/aaw)" || stop commit
[ -z "$(git diff --name-only $c HEAD | grep -v '^CHANGELOG.md$')" ] || stop "files changed"
[ -z "$(git diff --name-only HEAD...origin/main)" ] || stop "main isn't all in"
n=$(git rev-parse HEAD); echo "commit $n"
git push -q origin HEAD:refs/heads/$b || stop push
gh api -X POST repos/dawai-app/dawai/actions/workflows/checks.yml/dispatches -f ref=$b -f 'inputs[level]=full' || stop start
sleep 7; /work/trials/ghrun.sh $n; date -u +%T
