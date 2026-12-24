p='/work/measure.sh';s=open(p).read()
s=s.replace('''t() { # name''','''mem() { # what the sandbox sees of memory; the whole of Docker's, not only mine
  awk -v w="$1" '/^(MemTotal|MemAvailable|SwapTotal|SwapFree|Cached):/{v[$1]=int($2/1024)} END{printf "   memory %s: available %d of %d MB, file cache %d, swap used %d of %d MB;", w, v["MemAvailable:"], v["MemTotal:"], v["Cached:"], v["SwapTotal:"]-v["SwapFree:"], v["SwapTotal:"]}' /proc/meminfo
  awk '/^pswp(in|out) /{printf " %s %d", $1, $2}' /proc/vmstat
  awk '{printf "; %s waited %s ms", $1, substr($5,7)/1000}' /proc/pressure/memory 2>/dev/null || printf "; no pressure numbers here"
  echo; }
lowest() { local low=999999 a; trap 'echo "   memory lowest available during it: $low MB"; exit' TERM
  while :; do a=$(awk '/^MemAvailable/{print int($2/1024)}' /proc/meminfo); [ "$a" -lt "$low" ] && low=$a; sleep 0.5; done; }
t() { # name''',1)
s=s.replace('''  local TIMEFORMAT''','''  mem before >> $OUT/times.txt; lowest >> $OUT/times.txt & local watcher=$!
  local TIMEFORMAT''',1)
s=s.replace('''|| { echo "FAILED $name";''','''|| { kill $watcher; echo "FAILED $name";''',1)
s=s.replace('''$name: clock/user/sys $r" | tee -a $OUT/times.txt; }''','''$name: clock/user/sys $r" | tee -a $OUT/times.txt
  kill $watcher; wait $watcher 2>/dev/null || true; mem after >> $OUT/times.txt; }''',1)
open(p,'w').write(s)
