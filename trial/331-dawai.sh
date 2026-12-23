#!/bin/sh
# A short MUTED run of the program itself on the Mac, and what it costs while it stands still.
#
#     sh 331-dawai.sh <dawai built with --release> [seconds of playing, 20]
#
# It starts dawai with --muted, in a new folder of its own in /tmp and with free ports. It plays, pauses, plays again,
# and asks how it goes. Then it leaves the device open on silence for 30 seconds and says how much of the processor
# dawai used. It stops dawai and deletes the folder when it ends, also when it's stopped partway. Nothing is ever heard.
set -eu
[ $# -ge 1 ] || { sed -n 2,4p "$0"; exit 1; }
dawai=$1 long=${2:-20}
here=$(mktemp -d /tmp/dawai-331.XXXXXX)
id=
trap '[ -z "$id" ] || kill "$id" 2>/dev/null || true; rm -rf "$here"' EXIT
trap 'echo "Stopped."; exit 1' INT TERM HUP
mkfifo "$here/asks"
"$dawai" --muted --data "$here/data" --agents-port 0 --window-port 0 --test-song 1 <"$here/asks" >"$here/said" 2>&1 &
id=$!
exec 3>"$here/asks"
ask() { echo "> $1"; echo "{\"do\":\"$1\"}" >&3; sleep 0.3; tail -n 1 "$here/said"; }
used() { ps -o time= -p "$id" | tr -d ' '; }
sleep 3
cat "$here/said"
ask "play"
ask "what's sounding"
sleep "$long"
ask "what's sounding"
ask "how are you"
echo "  processor time so far: $(used)"
ask "pause"
ask "play"
sleep 3
ask "how are you"
ask "pause"
before=$(used)
sleep 30
echo "30 seconds paused, with the device open: processor time from $before to $(used)"
sleep 40
ask "how are you"
echo "(The line above should say the device is closed, or nearly: it's a little over a minute since the pause.)"
ask "play"
sleep 2
ask "how are you"
