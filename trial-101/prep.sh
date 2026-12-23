#!/bin/bash
# prep.sh <name>: builds what ./check full needs, then runs the short steps, one at a time
cd /work/dawai; export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
L=/work/logs/prep-$1; mkdir -p $L; : > $L/all
for s in checks/build/quick/rust-test checks/quick/rust-format checks/quick/rust-lint checks/build/full/nodes-are-found checks/build/full/the-nodes-rule checks/quick/rust-test checks/quick/rust-parts checks/quick/limits checks/quick/links checks/quick/app checks/full/rust-reads checks/full/the-parts-rule checks/full/nodes-are-found checks/full/nodes-keep-old-songs checks/full/players-are-stopped checks/full/stage-random-sessions checks/full/the-nodes-rule checks/full/tests-in-full; do
 t=$(date +%s.%N); ./$s > $L/$(echo $s | tr / .) 2>&1; e=$?
 printf '%s exit %s %.1f s, built %s: %s\n' $(date +%T) $e $(echo "$(date +%s.%N) - $t" | bc 2>/dev/null || python3 -c "import time;print(time.time()-$t)") "$(grep -c Compiling $L/$(echo $s | tr / .))" $s >> $L/all
done; echo "end $(git rev-parse HEAD) $(cat /proc/loadavg)" >> $L/all
