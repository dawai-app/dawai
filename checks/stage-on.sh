#!/bin/bash
# bash checks/stage-on.sh <first seed> <how many>: the stage's random sessions; after one that fails it goes on with the next seed, so that nothing is left out. Only for this branch: it's never merged.
s=$1; end=$(($1 + $2)); from=$SECONDS; bad=0
while [ $s -lt $end ]; do
  o=$(STAGE_SEED=$s STAGE_SESSIONS=$((end - s)) cargo test --quiet --locked --release -p stage --test sessions -- --exact once_everything_has_landed_the_sound_is_the_song 2>&1) && { [[ "$o" == *"1 passed"* ]] || { echo "Note: THE TEST WASN'T FOUND"; exit 1; }; break; }
  f=$(echo "$o" | grep -oE 'STAGE_SEED=[0-9]+' | cut -d= -f2 | sort -n | head -1)
  [ -n "$f" ] || { echo "Note: FAILED without a seed, from $s"; echo "$o" | tail -20 | sed 's/^/Note:     /'; bad=$((bad + 1)); break; }
  bad=$((bad + 1)); echo "Note: seed $f: $(STAGE_SEED=$f STAGE_SESSIONS=1 cargo test --quiet --locked --release -p stage --test sessions -- --exact once_everything_has_landed_the_sound_is_the_song 2>&1 | grep -A3 'panicked at' | grep -v 'run it again' | tr '\n' ' ' | cut -c1-400)"
  s=$((f + 1)); [ $bad -ge 60 ] && { echo "Note: stopped after 60 that failed, at seed $f"; break; }
done
echo "Note: $(date -u +%T) sessions $1 to $((end - 1)): $bad failed, $((SECONDS - from)) s"
