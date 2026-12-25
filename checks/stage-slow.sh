#!/bin/bash
# bash checks/stage-slow.sh <first> <how many>: finds the sessions that take very long. Only for this branch: it's never merged.
bin=$(cargo test --locked --release --no-run -p stage --test sessions 2>&1 | grep -oE 'target/[^ )]*sessions-[0-9a-f]+' | tail -1); [ -x "$bin" ] || { echo "Note: no test program: $bin"; exit 1; }
export bin=$PWD/$bin; cd crates/stage; T="--exact once_everything_has_landed_the_sound_is_the_song"; export T
one() { local t=$SECONDS e; STAGE_SEED=$1 STAGE_SESSIONS=1 timeout 25 $bin $T >/dev/null 2>&1; e=$?; [ $e = 124 ] && echo $1 >> /tmp/slow; [ $e = 0 ] || [ $e = 124 ] || echo "Note: seed $1 failed"; }; export -f one; : > /tmp/slow
for ((s = $1; s < $1 + $2; s += 250)); do STAGE_SEED=$s STAGE_SESSIONS=250 timeout 80 $bin $T >/dev/null 2>&1; e=$?; [ $e = 0 ] || { echo "Note: from $s ended with $e after"; seq $s $((s + 249)) | xargs -P 4 -I{} bash -c 'one {}'; }; done
echo "Note: over 25 s: $(tr '\n' ' ' < /tmp/slow)"
long() { local t=$SECONDS o; o=$(STAGE_SEED=$1 STAGE_SESSIONS=1 timeout 2700 $bin $T 2>&1); echo "Note: seed $1 by itself: ended with $? after $((SECONDS - t)) s; $(echo "$o" | grep -A2 panicked | head -3 | tr '\n' ' ' | cut -c1-300)"; }; export -f long
head -4 /tmp/slow | xargs -P 4 -I{} bash -c 'long {}'
