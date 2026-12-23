# Builds what ./check quick needs, with 3 jobs, then runs it once.
cd /work/dawai; export CARGO_BUILD_JOBS=3; s() { echo "$(date +%T) $*"; "$@" 2>&1 | tail -5; }
s cargo clippy --quiet --locked --workspace --all-targets -- -D unused
s cargo test --quiet --locked --workspace --no-run
echo "$(date +%T) quick"; ./check quick 2>&1 | tail -60; date +%T; df -h /work | tail -1; git status -s
