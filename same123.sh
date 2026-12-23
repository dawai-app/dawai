#!/bin/bash
# The saw and the filter from main and from #123's branch: the same samples, and what they cost. Run `same123.sh main`, then `same123.sh branch`.
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0; unset CARGO_TARGET_DIR
case $1 in main) cd /work/sound || exit 1; [ -z "$(git status --short | grep -v node_modules)" ] || { echo not clean; exit 1; }; git fetch -q; git checkout -q --detach origin/main;; branch) cd /work/sound-rows || exit 1;; esac
git log -1 --format='%h %s'; mkdir -p /work/try/same
cargo build -q --release -p nodes --example hear || exit 1
for n in saw filter; do for k in 1 2 3; do cargo run -q --release -p nodes --example hear -- $n | grep ns; done; cp target/hear/$n.wav /work/try/same/$n-$1.wav; done
cd /work/try/same; for n in saw filter; do [ -f $n-main.wav ] && [ -f $n-branch.wav ] && cmp $n-main.wav $n-branch.wav && echo "$n: the same, byte for byte"; done; df -h /work | tail -1
