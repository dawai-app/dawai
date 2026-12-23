#!/bin/bash
# One piece at a time: measure.sh <piece> <run>. Everything is in /work/m1 and /work/m2, copies of its own.
set -euo pipefail
export CARGO_BUILD_JOBS=${JOBS:-3} CARGO_INCREMENTAL=0
export LLD_FOLDER=$(dirname "$(find ~/.rustup -path '*gcc-ld/ld.lld')")
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=/work/ldwrap
export LD_WAY=${LD_WAY:-ld} OUT=/work/measured; mkdir -p $OUT
NEW=1d07979 OLD=278b867 OLDER=894f6e2
piece=$1 run=${2:-1}; export LD_LOG=$OUT/links-$piece-$run-$LD_WAY.jsonl; : > "$LD_LOG"
free=$(df --output=avail -BG /work | tail -1 | tr -dc 0-9); [ "$free" -ge 9 ] || { echo "Only $free GB free: stopped."; exit 1; }
mem() { # what the sandbox sees of memory; the whole of Docker's, not only mine
  awk -v w="$1" '/^(MemTotal|MemAvailable|SwapTotal|SwapFree|Cached):/{v[$1]=int($2/1024)} END{printf "   memory %s: available %d of %d MB, file cache %d, swap used %d of %d MB;", w, v["MemAvailable:"], v["MemTotal:"], v["Cached:"], v["SwapTotal:"]-v["SwapFree:"], v["SwapTotal:"]}' /proc/meminfo
  awk '/^pswp(in|out) /{printf " %s %d", $1, $2}' /proc/vmstat
  awk '{printf "; %s waited %s ms", $1, substr($5,7)/1000}' /proc/pressure/memory 2>/dev/null || printf "; no pressure numbers here"
  echo; }
lowest() { local low=999999 a; trap 'echo "   memory lowest available during it: $low MB"; exit' TERM
  while :; do a=$(awk '/^MemAvailable/{print int($2/1024)}' /proc/meminfo); [ "$a" -lt "$low" ] && low=$a; sleep 0.5; done; }
t() { # name, command...
  local name=$1; shift; local load; load=$(cut -d' ' -f1 /proc/loadavg)
  mem before >> $OUT/times.txt; lowest >> $OUT/times.txt & local watcher=$!
  local TIMEFORMAT="%R %U %S"; local r; r=$( { time "$@" >$OUT/last.log 2>&1; } 2>&1 ) || { kill $watcher; echo "FAILED $name"; tail -20 $OUT/last.log; exit 1; }
  echo "$(date +%T) run$run load=$load jobs=$CARGO_BUILD_JOBS $name: clock/user/sys $r" | tee -a $OUT/times.txt
  kill $watcher; wait $watcher 2>/dev/null || true; mem after >> $OUT/times.txt; }
tests() { cargo test --quiet --locked --workspace --no-run "$@"; }
at() { git -C /work/$1 checkout -q --detach "$2"; }
case $piece in
 copies) for m in m1 m2; do [ -d /work/$m ] || git -C /work/dawai worktree add -q --detach /work/$m $NEW; done ;;
 fetch) rm -rf /work/ch; cd /work/m1; t fetch env CARGO_HOME=/work/ch cargo fetch --locked; du -sm /work/ch; rm -rf /work/ch ;;
 new) at m1 $NEW; cd /work/m1; rm -rf target; t new-copy tests --timings
   cp "$(ls -t target/cargo-timings/*.html | head -1)" $OUT/timings-$run.html; du -sm target | tee -a $OUT/times.txt ;;
 ready) # the outside libraries of m1 come ready-made to m2; only ours are compiled
   at m2 $NEW; cd /work/m2; rm -rf target; t copy-folder cp -a /work/m1/target target
   cargo clean -q $(for c in crates/*; do echo -n "-p $(sed -n 's/^name = "\(.*\)"/\1/p' $c/Cargo.toml | head -1) "; done)
   du -sm target | sed 's/$/ (outside only)/' | tee -a $OUT/times.txt; t ready-made cargo test --locked --workspace --no-run; grep -c Compiling $OUT/last.log; grep Compiling $OUT/last.log | grep -v /work/m2 || echo "no outside library was compiled" ;;
 switch) # a reviewer's next change in the same copy
   cd /work/m1; at m1 $OLD; t to-404 tests; at m1 $NEW; t next-change-404-to-405 tests
   at m1 $OLDER; t to-377 tests; at m1 $OLD; t next-change-377-to-404 tests; at m1 $NEW; t to-405 tests ;;
 links) # each program linked with both linkers in turn; then the same edit with one or the other
   at m1 $NEW; cd /work/m1; touch crates/time/src/lib.rs crates/kit/src/lib.rs; LD_WAY=both t both-linkers tests ;;
 edit) cd /work/m1; for way in ld lld lld ld; do for f in kit/src/lib.rs dawai/src/lib.rs; do touch crates/$f; LD_WAY=$way t "edit-$f-$way" tests; done; done ;;
 lint) cd /work/m1; rm -rf target/debug/.lint; t lint-first checks/quick/rust-lint ;;
 full-builds) cd /work/m1; rm -rf target/the-nodes-rule target/nodes-in-main; for c in the-nodes-rule nodes-are-found; do t "build-$c" checks/build/full/$c; done ;;
 programs) cd /work/m1; t run-tests cargo test --locked --workspace; cp $OUT/last.log $OUT/programs-$run.log ;;
 clear) for m in m1 m2; do git -C /work/dawai worktree remove --force /work/$m; done ;;
esac
