#!/bin/bash
# Only measures, in turns. For a Mac on which nothing else runs. About ten minutes at most.
cd /work/m625; log=run-$(date -u +%H%M).txt
for i in 1 2 3; do
    for was in ec5d1a2c a2ed9248 5f9ccd55; do
        echo "== speed $was, $i"; ./speed-$was
    done
    [ $i = 3 ] || { echo "== late, $i"; ./late --nocapture; }
done 2>&1 | tee $log
echo "== the slide" | tee -a $log
{ ./limiter --nocapture; ./slide; } 2>&1 | tee -a $log
uptime | tee -a $log
