#!/bin/bash
# three.sh <old|1..9> <how many runs>: the Rust test step as it was, or with that many programs at a time.
cd /work/dawai; export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0; mkdir -p /work/three
for i in $(seq ${2:-1}); do
  s=/work/three/step-$1
  if [ $1 = old ]; then printf "#!/bin/sh\nexec cargo test --locked --workspace\n" > $s; else sed "s/^AT_ONCE = 3/AT_ONCE = $1/" checks/quick/rust-test > $s; fi
  chmod +x $s; log=/work/three/$1-$(date +%H%M%S).log; load=$(cut -d' ' -f1 /proc/loadavg)
  before=$(awk '/^MemAvailable/{print int($2/1024)}' /proc/meminfo); echo 999999 > /work/three/low
  ( low=999999; while :; do a=$(awk '/^MemAvailable/{print int($2/1024)}' /proc/meminfo); [ $a -lt $low ] && low=$a && echo $a > /work/three/low; sleep 0.2; done ) & w=$!
  TIMEFORMAT="%R %U %S"; r=$( { time $s >$log 2>&1; } 2>&1 ); kill $w; wait $w 2>/dev/null
  end=$(grep -cE "FAILED|ended|stopped by|panicked" $log)
  passed=$(grep -oE '[0-9]+ passed|[0-9]+ tests passed|[0-9]+ ignored|[0-9]+ were left' $log | awk '/passed/{n+=$1} /ignored|left/{m+=$1} END{print n" passed, "m" ignored"}')
  echo "$(date +%T) $1 at a time, load $load: clock/user/sys $r; $passed; $end lines of failure; memory $before -> lowest $(cat /work/three/low) MB  ${3:-}" | tee -a /work/three/times.txt
done
