cd /work/dawai; export CARGO_INCREMENTAL=0; export CARGO_BUILD_JOBS=1
s=$(date +%s); checks/build/full/the-nodes-rule > /work/logs/b.out 2>&1; echo "$? $(( $(date +%s)-s ))s the-nodes-rule"; tail -5 /work/logs/b.out; echo B-done
