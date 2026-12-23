#!/bin/bash
# My place, in pieces: check | part1 | quick | speedbuild | speed | clean | part2. One at a time, 3 jobs.
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0
P1=$(cat /work/p1)
M='fn main() -> Result<(), String> { for t in [1, 10, 30, 100] { println!("{t} {:.4}", cost(plan(t), 5)? * 100.0); } Ok(()) }'
case $1 in
check1) cd /work/mends && cargo check -p engine --all-targets 2>&1 | tail -${2:-80};;
check2) cd /work/dawai && cargo check --workspace --all-targets 2>&1 | tail -${2:-80};;
part1) cd /work/mends && time cargo test -p engine 2>&1 | grep -vE "^test .* ok$|^$|^running" | tail -${2:-80};;
part2) cd /work/dawai && time cargo test -p time -p link -p dawai 2>&1 | grep -vE "^test .* ok$|^$|^running" | tail -${2:-80};;
speedbuild) cd /work/dawai && git worktree add -q --detach /work/main97 647d6ab && git worktree add -q --detach /work/new97 $P1
  for w in main new; do cd /work/${w}97
    [ $w = new ] && { CARGO_TARGET_DIR=/work/t97/$w cargo build --release -p engine --example speed 2>&1 | tail -1; cp /work/t97/new/release/examples/speed /work/t97/whole; }
    python3 - "$M" <<'P'
import re, sys
p = 'crates/engine/examples/speed.rs'; s = open(p).read()
i = s.index('fn main() -> Result'); open(p, 'w').write('#![allow(dead_code)]\n' + s[:i] + sys.argv[1] + '\n')
P
    CARGO_TARGET_DIR=/work/t97/$w cargo build --release -p engine --example speed 2>&1 | tail -1
  done;;
speed) uptime; /work/t97/whole | sed 's/, so one core.*//'; for i in 1 2 3 4 5; do for w in main new; do /work/t97/$w/release/examples/speed | sed "s/^/$w /"; done; done > /work/turns.txt; uptime
  python3 - <<'P'
from statistics import median
d = {}
for l in open('/work/turns.txt'):
    w, t, x = l.split(); d.setdefault((int(t), w), []).append(float(x))
for t in (1, 10, 30, 100):
    m, n = d[t, 'main'], d[t, 'new']
    print(f"{t} tracks: main {median(m):.3f} ({min(m):.3f} to {max(m):.3f}), new {median(n):.3f} ({min(n):.3f} to {max(n):.3f}), {100*(median(n)/median(m)-1):+.1f} %")
P
;;
edits) cd /work/dawai && CARGO_TARGET_DIR=/work/t97/new cargo run --release -p dawai --example edit_speed 2>&1 | tail -6;;
clean) cd /work/dawai; git worktree remove --force /work/main97; git worktree remove --force /work/new97; rm -rf /work/t97;;
esac
