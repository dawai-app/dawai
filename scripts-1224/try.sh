cd /work/dawai; export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
timeout 110 cargo build --release -p dawai 2>&1 | tail -2
timeout 60 cargo build --release -p mac --example speakers 2>&1 | tail -2
