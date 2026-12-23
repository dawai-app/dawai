#!/bin/bash
# My turn for #149, in /work/s. go149.sh tests | example | faults
cd /work/s || exit 1
export CARGO_BUILD_JOBS=3
case $1 in
tests) cargo test --locked --no-fail-fast -p song -p translator -p stage -p tools -p link > /tmp/go149-tests.txt 2>&1; echo "tests: $?"; grep -E '^(error|test result|test .*FAILED)|panicked' /tmp/go149-tests.txt
  cargo clippy --quiet --locked -p song -p translator -p stage -p tools -p link -p dawai --all-targets -- -D unused > /tmp/go149-clippy.txt 2>&1; echo "clippy: $?"; grep -A6 '^error' /tmp/go149-clippy.txt | head -40 ;;
example) cargo run --quiet --locked --release -p song --example few ;;
faults) python3 /work/shots/faults149.py $2 $3 ;;
esac
