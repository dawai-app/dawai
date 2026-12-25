#!/bin/bash
# bash saving-ends.sh <song>: one crash in 97 bytes, and all near the ends of lines, with its time. Only for this branch.
s=$(date +%s.%N); o=$(timeout 1800 env SAVING_SEED=$1 SAVING_SESSIONS=1 SAVING_EVERY=97 SAVING_ENDS=1 cargo test --quiet --locked --release -p song --test saving -- --ignored --nocapture in_full 2>&1); e=$?
echo "Note: song $1, ends: ended $e, $(awk -v a=$s -v b=$(date +%s.%N) 'BEGIN{printf "%.1f", b-a}') s; $(echo "$o" | grep -oE '[0-9]+ crashes' | tr '\n' ' ')"
[ $e = 0 ] || [ $e = 124 ] || echo "$o" | tail -20 | sed 's/^/Note:     /'
