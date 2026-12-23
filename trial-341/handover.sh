#!/bin/bash
# When song 17's crash half is through at every byte, the part on processor 8 begins anew with the newest queue_from.sh.
T=/home/agent/crash-trial
until grep -q '^ok 17 a_crash' $T/every_byte.log || [ -e $T/stop ]; do sleep 1; done
[ -e $T/stop ] && exit 1
sleep 1; while pgrep -f crash-trial/keep.sh > /dev/null; do sleep 1; done; pkill -KILL -s $(cat $T/session8)
for c in $T/claims/*; do n=$(basename $c); t=${n#*-}; s=${n%%-*}; grep -q "^ok $s $t " $T/every_byte.log && continue
  tr '\0' '\n' < /proc/$(pgrep -f "^$T/saving-main" | head -1)/environ | grep -qx "SAVING_SEED=$s" || rmdir $c; done
FROM=1 setsid bash -c "echo \$\$ > $T/session8; exec bash $T/queue_from.sh 8" > /dev/null 2>&1 < /dev/null &
sleep 1; bash $T/keep.sh; grep '^ok 17' $T/every_byte.log
