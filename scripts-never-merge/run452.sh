#!/bin/bash
# run452.sh <piece>. Each is under three minutes. Results: /work/three/times.txt and /work/three/results.txt.
#   build, lint          what has to be built once
#   counts               passed and ignored for each program, before and after
#   turns                two and three at a time, in turn, three times each
#   alone                old once, then six runs of three at a time
#   beside               four runs of three at a time beside a real build
#   two-builds           old and new once, beside two builds
#   fault                a failing test and a crash in a real crate
#   reads                a crate that reads a file it doesn't name
#   quick <crate>        ./check quick after one line in it: before, then after. Run it twice.
#   real                 the step with the real cargo in a small workspace
#   clear                removes the folders of the builds beside it
cd /work/dawai; export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0; mkdir -p /work/three
R=/work/three/results.txt
free=$(df --output=avail -BG /work | tail -1 | tr -dc 0-9); [ $free -ge 8 ] || { echo "only $free GB free"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "the copy isn't clean"; git status --short; exit 1; }
[ "$(git branch --show-current)" = three-at-a-time ] || { echo "wrong branch"; exit 1; }
say() { echo "$(date +%T) $*" | tee -a $R; }
build_beside() { ( trap 'kill $(jobs -p) 2>/dev/null; exit' TERM; while :; do rm -rf /work/beside-$1; CARGO_TARGET_DIR=/work/beside-$1 cargo build -q --locked --workspace >/dev/null 2>&1 & wait $!; done ) & }
low() { ( l=999999; while :; do a=$(awk '/^MemAvailable/{print int($2/1024)}' /proc/meminfo); [ $a -lt $l ] && l=$a && echo $a > /work/three/lowest; sleep 0.2; done ) & }
case $1 in
build) TIMEFORMAT="%R s, used %U+%S"; time checks/build/quick/rust-test 2>&1 | tail -3 ;;
lint) TIMEFORMAT="%R s, used %U+%S"; time checks/quick/rust-lint 2>&1 | tail -3 ;;
counts) cargo test --locked --workspace > /work/three/plain.log 2>&1; say "plain cargo ended with $?"; python3 -B /work/newcount.py /work/three/plain.log 2>&1 | tee -a $R ;;
turns) for i in 1 2 3; do /work/three.sh 2 1 turn; /work/three.sh 3 1 turn; done ;;
alone) /work/three.sh old 1 alone; /work/three.sh 3 6 alone ;;
beside) build_beside 1; b=$!; trap 'kill $b; wait $b 2>/dev/null' EXIT; sleep 3; /work/three.sh 3 4 "beside a build" ;;
two-builds) build_beside 1; b=$!; build_beside 2; c=$!; trap 'kill $b $c; wait $b $c 2>/dev/null' EXIT; sleep 3; /work/three.sh old 1 "beside two builds"; /work/three.sh 3 1 "beside two builds" ;;
fault) trap 'rm -f crates/time/tests/zz_*.rs; git status --short' EXIT
  printf '#[test]\nfn planted() {\n    panic!("planted on purpose");\n}\n' > crates/time/tests/zz_fails.rs
  printf '#[test]\nfn planted() {\n    println!("so far");\n    std::process::abort();\n}\n' > crates/time/tests/zz_crashes.rs
  checks/quick/rust-test > /work/three/fault.log 2>&1; say "planted: ended with $?"; grep -E "planted on purpose|zz_|SIG" /work/three/fault.log | tee -a $R ;;
reads) trap 'rm -f crates/time/tests/zz_*.rs; git status --short' EXIT
  checks/quick/rust-reads; say "rust-reads as it is: $?"
  printf '#[test]\nfn planted() {\n    assert!(!include_str!("../../../plan/README.md").is_empty());\n}\n' > crates/time/tests/zz_reads.rs
  checks/quick/rust-reads 2>&1 | tail -3 | tee -a $R; say "rust-reads with one it doesn't name: ${PIPESTATUS[0]} (should be 1)" ;;
quick) crate=$2; file=crates/$crate/src/lib.rs; main=$(git rev-parse origin/main)
  [ -f $file ] || { echo "no $file"; exit 1; }
  [ -z "$(git diff --stat origin/main HEAD -- crates Cargo.toml Cargo.lock)" ] || { echo "main has other crates"; exit 1; }
  # ./check compares with origin/main, so for a moment that's the version being timed. With a limit of 90 s it isn't cut short.
  base() { local i=/work/three/index; rm -f $i; GIT_INDEX_FILE=$i git read-tree $1
    local b=$(git show $1:checks/limits.json | sed 's/"quick": { "seconds": 30/"quick": { "seconds": 90/' | git hash-object -w --stdin)
    GIT_INDEX_FILE=$i git update-index --cacheinfo 100644,$b,checks/limits.json
    git commit-tree $(GIT_INDEX_FILE=$i git write-tree) -p $1 -m "only for timing"; }
  before=$(base $main); after=$(base three-at-a-time)
  trap 'kill $w 2>/dev/null; git update-ref refs/remotes/origin/main $main; git checkout -q -- $file; git checkout -q three-at-a-time; git status -sb' EXIT
  for which in before after; do
    git checkout -q --detach ${!which} && git update-ref refs/remotes/origin/main ${!which} || exit 1
    echo "// one line, $which $(date +%s)" >> $file
    say "quick, $crate, $which: load $(cut -d' ' -f1 /proc/loadavg), changed: $(git diff --name-only origin/main | tr '\n' ' ')"
    low; w=$!; ${CHECK:-./check} quick 2>&1 | tee -a $R; kill $w; wait $w 2>/dev/null; say "lowest memory left $(cat /work/three/lowest) MB"
    git checkout -q -- $file
  done ;;
real) checks/deep/rust-test-builds-once 2>&1 | tail -5; say "real cargo: ${PIPESTATUS[0]}" ;;
clear) rm -rf /work/beside-1 /work/beside-2 ;;
*) sed -n 2,14p $0; exit 1 ;;
esac
