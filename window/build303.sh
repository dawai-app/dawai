# Everything the full check builds, built beforehand, with 3 jobs. It runs no tests, but for the short one that compares nodes with main's.
cd /work/dawai; export CARGO_BUILD_JOBS=3; s() { echo "$(date +%T) $*"; "$@" 2>&1 | tail -5; }
s cargo clippy --quiet --locked --workspace --all-targets -- -D unused
s cargo test --quiet --locked --workspace --no-run
s cargo test --quiet --locked --release -p nodes --test found --no-run
s checks/full/nodes-keep-old-songs
date +%T; df -h /work | tail -1; git status -s
