#!/bin/bash
# All that needs the place, in one go. `touch /work/pause` stops it after the step that's running.
cd /work/dawai; export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3; O=/work/out; mkdir -p $O; S=$O/steps.txt
step() { [ -e /work/pause ] && { echo "PAUSED before $1" >>$S; exit 9; }; local n=$1; shift; local t=$(date +%s); "$@" >$O/$n.txt 2>&1; local e=$?; echo "$n: exit $e, $(( $(date +%s)-t )) s" >>$S; return $e; }
x() { grep -o "target/[^)]*" $O/build.txt | grep "/$1-" | head -1; }
r() { (cd crates/$2; CARGO_MANIFEST_DIR=$PWD timeout 110 ../../$(x $1) ${4:-} >$O/$3.txt 2>&1; echo "exit $?" >>$O/$3.txt); }
tests() { r tools tools t-tools & r door tools t-door & r agents dawai t-agents & r starts dawai t-starts & r window dawai t-window & wait; r tools tools t-long --ignored; ! grep -l "FAILED\|panicked\|exit [1-9]" $O/t-*.txt; }
build() { cargo build --locked -p dawai && cargo test --locked -p tools -p dawai --no-run; }
case $1 in
first) rm -f $S; git log -1 --format=%h >>$S; step build build && step tests tests;;
rest)
 :
 step 383 timeout 110 python3 /work/383/run.py /work/383/SKILL.md target/debug/dawai
 step trial timeout 280 python3 /work/trial/trial-edit-undo/trial.py target/debug/dawai wrecks mistakes say seen steps together
 cat /proc/loadavg >>$S; step big timeout 110 python3 /work/trial/trial-edit-undo/trial.py target/debug/dawai big; cat /proc/loadavg >>$S;;
quick) step quick ./check quick; step random checks/full/stage-random-sessions;;
faults) step mine python3 /work/faults/undo.py; step theirs python3 /work/trial/trial-edit-undo/plant.py /work/dawai;;
esac
echo "ended $1 at $(date +%T)" >>$S
