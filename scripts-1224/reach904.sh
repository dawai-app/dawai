#!/bin/sh
# In a build place only: do the stage's sessions reach every case, and by how much? $1: the working copy.
cd "$1" || exit 1
export CARGO_BUILD_JOBS=3
cargo test --locked -p stage --test sessions --no-run 2>&1 | grep -E "^error|^warning|Finished|-->" -A6
for first in 1 1000 2000 3000 4000 6000; do
  echo "== seeds from $first"
  STAGE_SEED=$first cargo test --locked -q -p stage --test sessions -- --ignored many_sessions --nocapture 2>&1 |
    grep -E "^ +[0-9]+ |no session|run it again|test result|sessions had|panicked" | sort -n | head -8
done
