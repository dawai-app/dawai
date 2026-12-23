#!/bin/bash
# prep2.sh <name>: builds first, then the heavy steps one at a time with the light ones three at a time beside them
cd /work/dawai; export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 L=/work/logs/prep-$1; mkdir -p $L; : > $L/all
one() { t=$(date +%s%N); ./$1 > $L/$(echo $1 | tr / .) 2>&1; e=$?; echo "$(date +%T) exit $e $(( ($(date +%s%N)-t)/100000000 ))ds $1" >> $L/all; }; export -f one
H=(checks/build/quick/rust-test checks/quick/rust-format checks/quick/rust-lint checks/build/full/nodes-are-found checks/build/full/the-nodes-rule checks/quick/rust-test checks/full/the-nodes-rule checks/full/tests-in-full); for s in "${H[@]:0:5}"; do one $s; done
grep -v "exit 0" $L/all && { echo "end: a build or lint failed" >> $L/all; exit 1; }
echo checks/quick/rust-parts checks/quick/limits checks/quick/links checks/quick/app checks/full/rust-reads checks/full/the-parts-rule checks/full/nodes-are-found checks/full/nodes-keep-old-songs checks/full/players-are-stopped checks/full/stage-random-sessions checks/full/rust-on-first-use checks/full/the-checks-themselves | tr ' ' '\n' | xargs -P3 -I{} bash -c 'one {}' &
for s in "${H[@]:5}"; do one $s; done; wait
echo "end $(git rev-parse HEAD) $(cat /proc/loadavg)" >> $L/all
