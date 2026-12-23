#!/bin/bash
# My turn for #478 and #480, one build at a time. go480.sh tests | sessions | speed | faults
cd /work/dawai || exit 1
export CARGO_BUILD_JOBS=3
case $1 in
tests)
  cargo test --locked --no-fail-fast -p stage -p link -p tools 2>&1 | tee /tmp/go-tests.txt | grep -E '^(error|warning|test result|test .*FAILED|failures)|panicked' ; echo "tests: ${PIPESTATUS[0]}"
  cargo clippy --quiet --locked -p stage -p link -p tools -p dawai --all-targets -- -D unused 2>&1 | tail -40; echo "clippy: ${PIPESTATUS[0]}" ;;
sessions)
  STAGE_SESSIONS=${2:-20000} STAGE_SEED=${3:-1} cargo test --locked --release -p stage --test sessions -- --ignored --nocapture many_sessions > /tmp/go-sessions.txt 2>&1; echo "sessions: $?"; tail -45 /tmp/go-sessions.txt ;;
speed) cargo run --quiet --locked --release -p stage --example speed 2>&1 | tail -40 ;;
faults) python3 /work/shots/faults480.py > /tmp/go-faults.txt 2>&1; cat /tmp/go-faults.txt ;;
esac
