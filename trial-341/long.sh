#!/bin/bash
# 100,000 sessions: three at a time, each on a processor of its own, in rounds of about 80 s. Stop: touch /tmp/trial/stop
B=$(ls -t /tmp/w1/target/release/build/song/*/out/sessions-* /tmp/w1/target/release/deps/sessions-* 2>/dev/null | grep -v '\.' | head -1)
cd /tmp/w1/crates/song; echo "$B"
for r in 0 1 2; do
  [ -e /tmp/trial/stop ] && { echo stopped; exit 1; }
  for c in 0 1 2; do
    n=$((1 + (r*3+c)*11200))
    ( SONG_SEED=$n SONG_SESSIONS=11200 taskset -c $c "$B" undo_returns_exactly > /tmp/trial/s$r$c 2>&1; echo "from $n: exit $? $(grep 'test result' /tmp/trial/s$r$c)" ) &
  done; wait
done
