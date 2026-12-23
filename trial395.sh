#!/bin/bash
# reviewer-95's trial of #395, on the code as it is. First in the place, before any change.
cd /work/dawai || exit 1
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
[ -z "$(git status --short)" ] || { echo "not clean: stopped"; exit 1; }
[ "$(df --output=avail -BG /work | tail -1 | tr -dc 0-9)" -ge 10 ] || { echo "under 10 GB free: stopped"; exit 1; }
git fetch -q origin; git show origin/aaw/reviewer-95-c66c:trial-395/zz_hits.rs >> crates/measure/tests/hits.rs
date -u +%T; cargo test -p measure --test hits -- zz_ --nocapture --test-threads=1 2>&1 | tee /work/try/trial395.log | tail -150
git checkout crates/measure/tests/hits.rs; git status --short; date -u +%T
