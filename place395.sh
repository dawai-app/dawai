#!/bin/bash
# All of #395's runs in one go. No `timeout` around faults3.py: it puts the file back itself.
cd /work/dawai || exit 1
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
say() { echo "== $(date -u +%T) $* | free $(df -h --output=avail /work | tail -1) | load $(cut -d' ' -f1 /proc/loadavg)"; }
[ "$(df --output=avail -BG /work | tail -1 | tr -dc 0-9)" -ge 10 ] || { say "under 10 GB free: stopped"; exit 1; }
[ -z "$(git status --short)" ] || { say "not clean: stopped"; exit 1; }
say "the whole of measure at $(git rev-parse --short HEAD)"
cargo test -p measure 2>&1 | grep -E "^test .*(FAILED|ignored)|test result|panicked|^error|^warning|Finished|Running|Doc-tests" 
[ "${PIPESTATUS[0]}" = 0 ] || { say "FAILED: stopped"; exit 1; }
say "three planted faults"
python3 /work/try/faults3.py three
git diff --quiet && say "the file is back as it was" || { say "NOT CLEAN"; exit 1; }
say "lint and format"
cargo clippy -q -p measure --all-targets -- -D warnings 2>&1 | tail -20
cargo fmt -p measure -- --check | head -20
say "how long a minute takes"
cargo run -q --release -p measure --example hits
say "the table for the owner's song"
cp /work/try/table395.rs crates/measure/examples/zz_table.rs
cargo run -q --release -p measure --example zz_table -- /work/try/first-song.wav
rm crates/measure/examples/zz_table.rs
git status --short
say done
