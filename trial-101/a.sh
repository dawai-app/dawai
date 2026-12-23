cd /work/dawai; export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
t() { s=$(date +%s); "$@" > /work/logs/a.out 2>&1; r=$?; echo "$r $(( $(date +%s)-s ))s $*"; [ $r = 0 ] || tail -30 /work/logs/a.out; }
t checks/build/quick/rust-test
t checks/quick/rust-lint
t checks/build/full/nodes-are-found
t cargo build --quiet --locked -p nodes --example what_songs_need
t cargo test --quiet --locked -p players --test stops --no-run
t cargo test --quiet --locked -p stage --test sessions --no-run
t cargo test --quiet --locked --workspace --tests --no-run
echo A-done
