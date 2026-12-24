#!/bin/bash
# tries.sh <program> <times> <at once> [test]
p=$1 n=$2 k=$3 t=${4:-}; d=$(mktemp -d)
seq $n | xargs -P $k -I{} sh -c "/work/b/$p $t > $d/{} 2>&1 || echo {} >> $d/bad"
bad=$(cat $d/bad 2>/dev/null | wc -l); echo "$p ${t:0:20}: $n tries, $bad failed; slowest $(grep -ho 'finished in [0-9.]*' $d/* | sort -k3 -n | tail -1)"; grep -h -A1 "panicked at" $d/* | grep -v "^--" | sort | uniq -c | head -8; rm -rf $d
