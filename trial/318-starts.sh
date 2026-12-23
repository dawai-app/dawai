#!/bin/sh
# Many short MUTED starts of the program `speakers`, before and after #318's change, then one table.
#
#     sh starts.sh <speakers from main> <speakers from the branch> [rounds, 25]
#
# What it does
# - Each round starts both programs for 3 seconds, each as a fresh copy that's signed anew, so the Mac has never seen
#   it. That's the kind of start that had the fault. Every fifth round also starts both as files the Mac knows by then.
#   25 rounds are 60 starts, and take about 6 minutes.
# - Every start is muted: the program gets a number of seconds and no other word. The script stops at once if a start
#   fails, or if anything but silence was given to the device.
# - After a start with a fault, it asks the Mac's log about that copy alone, by its name, for the seconds it ran. Only
#   the one word that names the cause is kept. The rest is dropped unseen, and never written down.
# - It works in a new folder of its own in /tmp, and deletes it when it ends, also when it's stopped partway.
# - It changes no setting, needs no password, and uses up no memory on purpose. Ctrl-C stops it.
set -eu
[ $# -ge 2 ] || { sed -n 2,4p "$0"; exit 1; }
[ "$(uname -s)" = Darwin ] || { echo "This is for a Mac."; exit 1; }
before=$1 after=$2 rounds=${3:-25}
case $rounds in '' | *[!0-9]*) echo "Rounds are a whole number."; exit 1 ;; esac

here=$(mktemp -d /tmp/dawai-318.XXXXXX)
trap 'rm -rf "$here"' EXIT
trap 'echo "Stopped."; exit 1' INT TERM HUP
cp "$before" "$here/speakers-before"
cp "$after" "$here/speakers-after"
: >"$here/table" && : >"$here/causes"
now() { date '+%Y-%m-%d %H:%M:%S%z'; }

# start <before or after> <fresh or known> <round>
start() {
  name=speakers-$1-$2 said=$here/said
  if [ "$2" = fresh ]; then
    name=$name-$3
    cp "$here/speakers-$1" "$here/$name"
    codesign --force --sign - --identifier "dawai.trial.$$.$name" "$here/$name" </dev/null 2>/dev/null
  else
    [ -e "$here/$name" ] || cp "$here/speakers-$1" "$here/$name"
  fi
  from=$(now)
  if ! "$here/$name" 3 >"$said" 2>&1 </dev/null; then
    echo "$name failed, so everything stops:"
    cat "$said"
    exit 1
  fi
  if ! grep -q '^given to device: *-inf dB' "$said"; then
    echo "$name gave the device something other than silence, so everything stops."
    exit 1
  fi
  drop=$(sed -n 's/^dropouts: *\([0-9]*\).*/\1/p' "$said")
  over=$(sed -n 's/^overloads: *\([0-9]*\).*/\1/p' "$said")
  early=$(sed -n 's/^before the song: *\([0-9]*\) of those dropouts and \([0-9]*\).*/\1 \2/p' "$said")
  [ -n "$drop" ] && [ -n "$over" ] || { echo "$name didn't print its counts."; exit 1; }
  # The program from main has no such line: its song plays from the start.
  early=${early:-0 0}
  printf '%-7s %-6s %5s %9s %9s %15s %9s\n' "$1" "$2" "$3" "$drop" "$over" \
    $((drop - ${early% *})) $((over - ${early#* })) | tee -a "$here/table"
  sleep 1
  [ $((drop + over)) -eq 0 ] || /usr/bin/log show --info --debug --style compact --start "$from" --end "$(now)" \
    --predicate "process == \"$name\" OR (process == \"coreaudiod\" AND eventMessage CONTAINS \"$name\")" \
    2>/dev/null </dev/null | grep -oE 'cause"? *[=:] *["'"'"']?[A-Za-z]+' | sed -E "s/.*[^A-Za-z]/$1 /" \
    >>"$here/causes" || true
  [ "$2" = known ] || rm "$here/$name"
}

echo "                         all of them       while the song plays"
echo "program file   round  dropouts overloads        dropouts overloads"
round=1
while [ "$round" -le "$rounds" ]; do
  start before fresh "$round"
  start after fresh "$round"
  if [ $((round % 5)) -eq 0 ]; then
    start before known "$round"
    start after known "$round"
  fi
  round=$((round + 1))
done

echo
echo "How many starts had a fault, and how many had one while the song played:"
awk '{ k = sprintf("%-7s %-6s", $1, $2); n[k]++; all[k] += $4 + $5 > 0; song[k] += $6 + $7 > 0 }
  END { for (k in n) printf "  %s  %d of %d, and %d of %d\n", k, all[k], n[k], song[k], n[k] }' "$here/table" | sort
echo "The Mac's own causes:"
if [ -s "$here/causes" ]; then sort "$here/causes" | uniq -c; else echo "  none were found"; fi
uptime
