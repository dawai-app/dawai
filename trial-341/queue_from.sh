#!/bin/bash
# queue.sh CPU [PID]: takes the next piece nobody has, songs 14 to 40, on one processor. With PID, it waits for that to end first.
B=/home/agent/crash-trial/saving-main; L=/home/agent/crash-trial/every_byte.log
cd /work/dawai/crates/song || exit 2
[ -z "$2" ] || while kill -0 "$2" 2>/dev/null; do sleep 3; done
for n in $(seq "${FROM:-14}" 40); do
  for t in a_crash_anywhere_leaves_the_song_whole a_disk_that_fails_loses_nothing; do
    grep -q "^ok $n $t " $L && continue
    [ -e /home/agent/crash-trial/stop ] && exit 3
    mkdir "/home/agent/crash-trial/claims/$n-$t" 2>/dev/null || continue
    o=$(SAVING_SEED=$n SAVING_SESSIONS=1 SAVING_EVERY=1 nice -n 19 taskset -c "$1" "$B" --exact $t --nocapture 2>&1); x=$?
    c=$(echo "$o" | grep -oE '[0-9]+ crashes(, [0-9]+ left out)?')
    if [ $x = 0 ] && [ -n "$c" ]; then echo "ok $n $t $c$(echo "$o" | grep -o 'finished in.*' | sed 's/^/, /')" >> $L
    else touch /home/agent/crash-trial/stop; { echo "FAILED song $n $t, exit $x"; echo "$o" | tail -40; } >> /home/agent/crash-trial/run.out; exit 1; fi
    bash /home/agent/crash-trial/keep.sh > /dev/null 2>&1
  done
done
