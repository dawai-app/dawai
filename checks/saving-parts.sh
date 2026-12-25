#!/bin/bash
# bash saving-parts.sh <song> <parts> <part>: that part of all crashes of a song, with its time. Only for this branch.
s=$(date +%s.%N); o=$(timeout 900 env SAVING_SEED=$1 SAVING_SESSIONS=1 SAVING_EVERY=1 SAVING_PARTS=$2 SAVING_PART=$3 cargo test --quiet --locked --release -p song --test saving -- --ignored --nocapture in_full 2>&1); e=$?
echo "Note: song $1, part $3 of $2: ended $e, $(awk -v a=$s -v b=$(date +%s.%N) 'BEGIN{printf "%.1f", b-a}') s; $(echo "$o" | grep -oE '[0-9]+ crashes' | tr '\n' ' ')"
[ $e = 0 ] || [ $e = 124 ] || echo "$o" | tail -20 | sed 's/^/Note:     /'
