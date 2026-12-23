#!/bin/bash
# every_byte.sh FROM TO: a crash at every byte, one song at a time on one processor. Songs already done are passed over.
# To stop after the test it's in (about a minute): touch /tmp/trial/stop. At once: pkill -f out/saving-
B=/tmp/trial/saving-main; L=/tmp/trial/every_byte.log
cd /work/dawai/crates/song || exit 2
for n in $(seq "$1" "$2"); do
  for t in a_crash_anywhere_leaves_the_song_whole a_disk_that_fails_loses_nothing; do
    grep -q "^ok $n $t " $L 2>/dev/null && continue
    [ -e /tmp/trial/stop ] && { echo "stopped before song $n, $t"; exit 3; }
    o=$(SAVING_SEED=$n SAVING_SESSIONS=1 SAVING_EVERY=1 nice -n 10 taskset -c 9 "$B" --exact $t --nocapture 2>&1); x=$?
    c=$(echo "$o" | grep -oE '[0-9]+ crashes')
    if [ $x = 0 ] && [ -n "$c" ]; then echo "ok $n $t $c$(echo "$o" | grep -o 'finished in.*' | sed 's/^/, /')" >> $L
    else echo "FAILED song $n $t, exit $x"; echo "$o" | tail -30; exit 1; fi
  done
done
echo "songs $1 to $2 done"; grep -c '^ok' $L; awk '/^ok/{s+=$4} END{print s, "crashes"}' $L
