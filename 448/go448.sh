#!/bin/bash
# #448, all that needs the place. go448.sh build | full | deep | panic | faults | timing. `touch /work/pause` stops it between steps.
H=$(cd "$(dirname "$0")" && pwd); cd /work/dawai || exit 1; export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3; O=/work/out448; mkdir -p $O; S=$O/steps.txt
step() { [ -e /work/pause ] && { echo "PAUSED before $1" >>$S; exit 9; }; local n=$1; shift; local t=$(date +%s%N); "$@" >$O/$n.txt 2>&1; local e=$?; echo "$n: exit $e, $(( ($(date +%s%N)-t)/100000000 )) tenths of a s, load $(cut -d' ' -f1 /proc/loadavg)" >>$S; return $e; }
clean() { [ -z "$(git status --porcelain)" ] || { echo "not clean" >>$S; exit 8; }; }
clean; B=$(git branch --show-current)
case $1 in
build) step build cargo test --locked -p tools --no-run && step quick ./check quick;;
full) # the same quiet Mac, before and after in turn. Each is built first, so that only the tests are timed.
  M=$(git merge-base origin/main $B); warm() { cargo test --locked --workspace --tests --no-run; }
  for n in 1 2 3; do
    git switch -q --detach $M; step before-warm-$n warm; step before-$n checks/full/tests-in-full
    git switch -q $B; step after-warm-$n warm; step after-$n checks/full/tests-in-full
  done;;
deep) export LOOK_SEED=$(date +%s) AGENTS_SEED=$(date +%s); echo "seed $LOOK_SEED for both" >>$S
  step deep-look checks/deep/look-random-songs; step deep-agents checks/deep/agents-random-songs
  LOOK_SEED=$((LOOK_SEED+7)) LOOK_SONGS=1 step deep-look-one checks/deep/look-random-songs; AGENTS_SEED=$((AGENTS_SEED+7)) AGENTS_SONGS=1 step deep-agents-one checks/deep/agents-random-songs;;
panic) # a planted panic in look: is the seed in what each deep check says?
  python3 - <<'P'
f='crates/tools/src/look/outline.rs'; s=open(f).read(); a='fn head(reading: &Reading, me: &Who) -> Vec<String> {'
assert s.count(a)==1; open(f,'w').write(s.replace(a,a+'\n    if reading.song.iter().count() > 60 { panic!("planted"); }'))
P
  step panic-look checks/deep/look-random-songs; step panic-agents checks/deep/agents-random-songs; git checkout -q crates/tools/src/look/outline.rs
  grep -h "this song" $O/panic-look.txt | tail -1; grep -h "this song" $O/panic-agents.txt | tail -1;;
faults) step mine python3 "$H"/undo.py; step theirs95 python3 "$H"/plant95.py /work/dawai; step look37 python3 "$H"/look37.py; step plant93 python3 "$H"/plant93.py /work/dawai;;
timing) cat "$H"/timing.rs >>crates/tools/src/edit/tests.rs; step timing cargo test --locked --release -p tools --lib -- --ignored --exact edit::tests::zz_how_long_the_longest_edits_take --nocapture; git checkout -q crates/tools/src/edit/tests.rs;;
esac
clean; echo "ended $1 at $(date +%T)" >>$S; tail -20 $S
