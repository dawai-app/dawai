#!/bin/bash
# The parts named in `parked`, one a line, stay frozen on CONT.
# pause.sh STOP|CONT: freezes every part of the crash trial where they are, or lets them go on.
for f in /home/agent/crash-trial/session*; do [ "$1" = CONT ] && grep -qxF "$f" /home/agent/crash-trial/parked 2>/dev/null && continue; S=$(cat $f); pkill -$1 -s $S; done; sleep 1
echo "# $([ "$1" = STOP ] && echo frozen || echo on) $(date -u +%H:%M:%S)" >> /home/agent/crash-trial/every_byte.log
for f in /home/agent/crash-trial/session*; do ps -o pid,stat,ni,time,rss,args -s $(cat $f) | grep -v 'COMMAND' | cut -c1-110; done
