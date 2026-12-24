#!/bin/bash
# Everything for #655 in one place on the Mac. Parts: build | many | quick | large
cd /work/m655; export CARGO_BUILD_JOBS=3
F=crates/dawai/tests/together/songs.rs; T=songs::an_agent_goes_to_another_song_and_back
exe() { cargo test -p dawai --test together --no-run --message-format=json 2>/dev/null | python3 -c "
import sys,json
for l in sys.stdin:
    m=json.loads(l)
    if m.get('executable') and m['target']['name']=='together': print(m['executable'])" | tail -1; }
case $1 in
build) df -h /work | tail -1
  git diff --quiet || { echo "there are changes, so not this"; exit 1; }
  cargo build -p dawai 2>&1 | tail -2
  git show origin/main:$F > $F; o=$(exe); cp "$o" /work/together-old; git checkout -q -- $F; touch $F
  n=$(exe); cp "$n" /work/together-new; ls -la /work/together-old /work/together-new; git status --short;;
many) # old and new, 54 runs each, six at once, on two processors
  cd crates/dawai
  for v in old new; do bad=0; s=$SECONDS
    for r in 1 2 3 4 5 6 7 8 9; do for k in 1 2 3 4 5 6; do (taskset -c 0,1 /work/together-$v ${2:-$T} --exact > /tmp/$v-$r-$k 2>&1 || echo "$v-$r-$k" >> /tmp/bad-$v) & done; wait; done
    echo "$v: $(cat /tmp/bad-$v 2>/dev/null | wc -l) of 54 failed, $((SECONDS-s)) s"; for x in $(cat /tmp/bad-$v 2>/dev/null | head -4); do grep -m1 -A2 panicked /tmp/$x | cut -c1-300; done; rm -f /tmp/bad-$v
  done; grep -h "test result" /tmp/new-* | sort | uniq -c | head -3;;
quick) time ./check quick;;
large) [ -e app/node_modules ] || { echo "no packages"; exit 1; }
  (cd app && npx vite build --config window/vite.config.ts --logLevel error); node /work/large.mjs > /tmp/large.txt 2>&1; sed 's/^PICTURE \([^ ]*\) .*/PICTURE \1/' /tmp/large.txt | grep -E "^BAD|FAILED|PASSED|BROKE|SEEN|AFTER|LARGE" | cut -c1-300;;
esac
