#!/bin/bash
# Reviewer's trials of #393, before the merge. Run from anywhere: bash trial-393/run.sh. Writes trial-393/out.txt.
cd "$(dirname "$0")/.." || exit 1
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0
{
  date; git rev-parse HEAD; uptime
  cargo test --release -p engine --test zz_trial --no-run 2>&1 | tail -3
  RULE=new FROM=5000 SESSIONS=1500 ONLY="rtl rmcptdl rmpl rcpl pdl" cargo test --release -p engine --test zz_trial zz_random -- --nocapture 2>&1 | grep -E "^(==|\[|  )|panicked|test result" | cut -c1-900
  SESSIONS=1000 cargo test --release -p engine --test zz_trial -- --nocapture --test-threads=1 zz_settings zz_tempo zz_short zz_deleted 2>&1 | grep -vE "Compiling|Finished|Running" | cut -c1-400
  python3 trial-393/plant.py must
  git status --short -- crates/engine/src; date
} 2>&1 | tee trial-393/out.txt
