#!/bin/bash
# My whole list, in order. Results in /work/results, one file a step. A step that went well isn't run again: remove its .ok
# to do so. `touch /work/stop` ends it after the step that runs. `all.sh NAME...` runs only those.
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
R=/work/results; mkdir -p $R; rm -f /work/stop; W=/work/dawai
say() { echo "$(date +%T) $*" | tee -a $R/all.txt; }
step() { # name, limit in seconds, command
  [ -e /work/stop ] && { say "stopped before $1"; exit 3; }
  [ -n "$ONLY" ] && [[ " $ONLY " != *" $1 "* ]] && return 0
  [ -e $R/$1.ok ] && { say "$1: done before"; return 0; }
  local t=$SECONDS; say "$1 starts, $(cd $W; git rev-parse --short HEAD), load $(cut -d' ' -f1-3 /proc/loadavg), $(free -m | awk 'NR==2{print $7}') MB free"
  timeout $2 bash -o pipefail -c "$3" > $R/$1.txt 2>&1; local c=$?
  [ $c = 0 ] && touch $R/$1.ok; say "$1: $([ $c = 0 ] && echo well || echo "ENDED WITH $c") in $((SECONDS - t)) s"; return $c
}
ONLY="$*"
[ -x /work/t97/whole ] || step speedbuild 400 "bash /work/go.sh speedbuild; bash /work/go.sh edits >/dev/null"
step speed 120 "bash /work/go.sh speed"
step edit_speed 180 "bash /work/go.sh edits"
step compile 300 "cd $W && cargo check --workspace --all-targets" || exit 1
step build 400 "cd $W && cargo test --workspace --tests --no-run && cargo build -p dawai" || exit 1
step tests 300 "cd $W && cargo test --workspace --no-fail-fast"
step in_full 200 "cd $W && time python3 checks/full/tests-in-full && time cargo test -p engine --test random_loops --test random_changes -- --ignored in_full"
[ -e /work/planted ] && { say "A fault is still planted: $(cat /work/planted)"; exit 1; }
step planted 400 "python3 /work/plant97.py; cd /work/heard && git status --short && git diff --quiet"
step deep 200 "cd $W && ENGINE_SESSIONS=4000 sh checks/deep/engine-random-sessions"
step quick 120 "cd $W && time ./check quick"
step words 200 "cd $W && python3 /work/instructions-383 skills/dawai/SKILL.md target/debug/dawai"
say "the end"
