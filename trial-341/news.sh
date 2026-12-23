#!/bin/bash
# Changes only when there's something to tell.
L=/home/agent/crash-trial/every_byte.log
cat /home/agent/crash-trial/run.out
[ "$(awk '/^ok/ && $2<=13' $L | wc -l)" = 26 ] && echo "songs 1 to 13 done"
[ "$(grep -c '^ok' $L)" = 80 ] && echo "all 40 done"
[ -e /home/agent/crash-trial/stop ] && echo stopped
[ "$(grep -c "^ok" $L)" = 80 ] || pgrep -f "^bash /home/agent/crash-trial/queue_from.sh" > /dev/null || echo "not running"
true
