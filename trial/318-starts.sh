#!/bin/sh
# Many short MUTED starts of the program `speakers`, before and after #318's change, then one table.
#
#     sh starts.sh <speakers from main> <speakers from the branch> [rounds, 10] [seconds between starts, 5]
#
# Each round starts four: each program as a fresh copy that's signed anew, so the Mac has never seen it, and as the
# file it already knows. It never passes a word that makes sound. It writes only in a folder of its own, changes no
# setting, and reads the Mac's log only for lines of these programs.
set -eu
[ "$(uname -s)" = Darwin ] || { echo "This is for a Mac."; exit 1; }
[ $# -ge 2 ] || { sed -n 4p "$0"; exit 1; }
before=$1 after=$2 rounds=${3:-10} pause=${4:-5}
case "$rounds$pause" in *[!0-9]*) echo "Rounds and seconds are whole numbers."; exit 1;; esac
here=$(mktemp -d /tmp/dawai-318.XXXXXX)
cp "$before" "$here/speakers-before-known"
cp "$after" "$here/speakers-after-known"
began=$(date '+%Y-%m-%d %H:%M:%S')
first() { awk -F: -v what="$1" '$1 == what { split($2, n, " "); print n[1]; exit }' "$2"; }
echo "which         file   round  dropouts overloads | while the song plays: dropouts overloads"
for round in $(seq 1 "$rounds"); do
  for which in before after; do
    for file in fresh known; do
      name=speakers-$which-$file
      if [ "$file" = fresh ]; then
        name=$name-$round
        cp "$here/speakers-$which-known" "$here/$name"
        codesign --force --sign - --identifier "dawai.trial.$$.$name" "$here/$name" 2>/dev/null
      fi
      said=$here/$name.$round.txt
      # Only a number of seconds: that's muted.
      "$here/$name" 3 >"$said" 2>&1 || { echo "$name failed:"; cat "$said"; }
      drop=$(first dropouts "$said") over=$(first overloads "$said")
      early=$(sed -n 's/^before the song: *\([0-9]*\) of those dropouts and \([0-9]*\).*/\1 \2/p' "$said")
      set -- ${early:-0 0}
      printf '%-13s %-6s %5s  %8s %9s | %31s %9s\n' "$which" "$file" "$round" "${drop:-?}" "${over:-?}" \
        "$((${drop:-0} - $1))" "$((${over:-0} - $2))" | tee -a "$here/table.txt"
      sleep "$pause"
    done
  done
done
echo
echo "Starts with a fault, and those where one came while the song played:"
awk '{ k = $1 " " $2; n[k]++; if ($4 + $5 > 0) all[k]++; if ($7 + $8 > 0) song[k]++ }
  END { for (k in n) printf "  %-13s %d of %d, %d of %d\n", k, all[k], n[k], song[k], n[k] }' "$here/table.txt" | sort
echo
echo "The Mac's reasons, for these programs only:"
/usr/bin/log show --info --debug --style compact --start "$began" \
  --predicate '(process BEGINSWITH "speakers-" OR eventMessage CONTAINS "speakers-") AND eventMessage CONTAINS "cause"' >"$here/log.txt" 2>/dev/null || true
grep -oE 'speakers-(before|after)-(fresh|known)|cause"? *[=:] *"?[A-Za-z]+' "$here/log.txt" | sort | uniq -c || echo "  none"
echo
echo "Everything is in $here. Load now: $(uptime | sed 's/.*load/load/')"
