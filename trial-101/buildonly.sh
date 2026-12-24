#!/bin/bash
# buildonly.sh <pr>: builds everything the steps need and runs no test. To stop at once: kill -- -$(cat /work/logs/build-<pr>.pid)
cd /work/dawai; export CARGO_BUILD_JOBS=3; L=/work/logs/build-$1; echo $$ > $L.pid; : > $L.all
for s in checks/build/quick/rust-test checks/quick/rust-lint checks/build/full/nodes-are-found checks/build/full/the-nodes-rule; do t=$(date +%s%N); ./$s > $L.out 2>&1; e=$?; echo "$(date +%T) exit $e $(( ($(date +%s%N)-t)/100000000 ))ds $s" >> $L.all; [ $e = 0 ] || break; done
echo "end $(git rev-parse HEAD)" >> $L.all
