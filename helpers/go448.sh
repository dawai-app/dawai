#!/bin/bash
# #448, all that needs the place. go448.sh build | full | deep | faults | timing. `touch /work/pause` stops it between steps.
cd /work/dawai; export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3; O=/work/out448; mkdir -p $O; S=$O/steps.txt
step() { [ -e /work/pause ] && { echo "PAUSED before $1" >>$S; exit 9; }; local n=$1; shift; local t=$(date +%s%N); "$@" >$O/$n.txt 2>&1; local e=$?; echo "$n: exit $e, $(( ($(date +%s%N)-t)/100000000 )) tenths of a s, load $(cut -d' ' -f1 /proc/loadavg)" >>$S; return $e; }
clean() { [ -z "$(git status --porcelain)" ] || { echo "not clean" >>$S; exit 8; }; }
clean; B=builder-30/look-deep
case $1 in
build) step build cargo test --locked -p tools --no-run && step quick ./check quick;;
full) # the same quiet Mac, before and after, each twice once it's built
  git switch -q --detach origin/main; step before-build checks/full/tests-in-full; step before-1 checks/full/tests-in-full; step before-2 checks/full/tests-in-full
  git switch -q $B; step after-build checks/full/tests-in-full; step after-1 checks/full/tests-in-full; step after-2 checks/full/tests-in-full;;
deep) step deep-look checks/deep/look-random-songs; step deep-agents checks/deep/agents-random-songs;;
faults) step mine python3 /work/faults/undo.py; step theirs95 python3 /work/trial/trial-edit-undo/plant.py /work/dawai; step look37 python3 /work/faults448/look37.py; step plant93 python3 /work/faults448/plant93.py /work/dawai;;
timing) cat /work/timing.rs >>crates/tools/src/edit/tests.rs; step timing cargo test --locked --release -p tools --lib -- --ignored --exact edit::tests::zz_how_long_the_longest_edits_take --nocapture; git checkout -q crates/tools/src/edit/tests.rs;;
esac
clean; echo "ended $1 at $(date +%T)" >>$S; tail -9 $S
