cd /work/dawai; export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
r(){ s=$(date +%s); "$@" > /work/o 2>&1; c=$?; echo "$* exit $c, $(( $(date +%s)-s )) s"; [ $c = 0 ] || tail -20 /work/o; }
date -u; r ./.aaw/setup.sh; for x in checks/build/quick/rust-test checks/build/full/nodes-are-found checks/build/full/the-nodes-rule checks/quick/rust-lint; do r $x; done
r cargo test --locked -p kit --test waves; grep "test result" /work/o
for s in full/tests-in-full full/nodes-keep-old-songs quick/limits quick/links quick/rust-format quick/rust-parts quick/app quick/rust-reads quick/the-parts-rule quick/long-tests; do r checks/$s; done
echo DONE; date -u; df -h /work | tail -1; cat /proc/loadavg
