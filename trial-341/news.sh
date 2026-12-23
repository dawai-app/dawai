#!/bin/bash
# Changes only when there's something to tell.
L=/tmp/trial/every_byte.log
cat /tmp/trial/run.out
[ "$(awk '/^ok/ && $2<=13' $L | wc -l)" = 26 ] && echo "songs 1 to 13 done"
[ "$(grep -c '^ok' $L)" = 80 ] && echo "all 40 done"
[ -e /tmp/trial/stop ] && echo stopped
[ "$(grep -c "^ok" $L)" = 80 ] || pgrep -f "^bash /tmp/trial/queue_from.sh" > /dev/null || echo "not running"
true
