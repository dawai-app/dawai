#!/bin/bash
# The half named in `parked` stays frozen on CONT.
# pause.sh STOP|CONT: freezes both halves of the crash trial where they are, or lets them go on.
for f in /home/agent/crash-trial/session*; do [ "$1" = CONT ] && [ "$f" = "$(cat /home/agent/crash-trial/parked 2>/dev/null)" ] && continue; S=$(cat $f); pkill -$1 -s $S; done; sleep 1
echo "# $([ "$1" = STOP ] && echo frozen || echo on) $(date -u +%H:%M:%S)" >> /home/agent/crash-trial/every_byte.log
for f in /home/agent/crash-trial/session*; do ps -o pid,stat,ni,time,rss,args -s $(cat $f) | grep -v 'COMMAND' | cut -c1-110; done
