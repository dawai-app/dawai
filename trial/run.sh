#!/bin/bash
set -uo pipefail
cargo build -q -p dawai --bin dawai 2>&1 | tail -5; python3 -u trial/use.py
cargo test -q -p engine --test elsewhere 2>&1 | tail -30
cargo test -q -p engine --test random_loops --no-run
B=$(ls -t target/debug/build/engine/*/out/random_loops-* target/debug/deps/random_loops-* 2>/dev/null | grep -v '\.' | head -1)
echo "program $B"
one() { if ! out=$(ENGINE_SEED=$1 ENGINE_SESSIONS=1 $B --ignored --nocapture 2>&1); then echo "SESSION $1"; echo "$out" | grep -A6 "of 1:" | cut -c1-900; else echo "ok $1"; fi; }
export -f one; export B
seq 0 299 | xargs -P 2 -I{} bash -c 'one {}' > /tmp/all.txt
grep -v '^ok' /tmp/all.txt | head -60; echo "passed: $(grep -c '^ok' /tmp/all.txt) of 300"
