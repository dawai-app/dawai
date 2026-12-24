#!/bin/bash
# The deep checks that #578 adds or changes, once each, and one song again by its seed.
set -uo pipefail
bad=0
step() { s=$SECONDS; if "$@"; then echo "passed after $((SECONDS - s)) s: $*"; else echo "FAILED after $((SECONDS - s)) s: $*"; bad=1; fi; }
export AGENTS_SEED=1766538000 LOOK_SEED=1766538000
step checks/deep/agents-random-songs
step checks/deep/look-random-songs
SONG_SESSIONS=1000 step checks/deep/song-random-sessions
AGENTS_SEED=7 AGENTS_SONGS=1 step checks/deep/agents-random-songs
LOOK_SEED=7 LOOK_SONGS=1 step checks/deep/look-random-songs
OUTCOME_SEED=8 OUTCOME_SONGS=1 SONG_SESSIONS=1 step checks/deep/song-random-sessions
exit $bad
