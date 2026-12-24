#!/bin/bash
# GRID on standard input
cd /work/lowtry; export CARGO_BUILD_JOBS=2
GRID="$(cat)" cargo test --locked -p measure --test hits grid -- --nocapture 2>&1 | grep -E "sum|error|warning: unused|panicked|finished|^ +-->" 
