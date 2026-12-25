#!/bin/bash
# The deep checks that the long run of 25 December didn't get to. Only for this branch: it's never merged.
said() { local n=$1 s=$SECONDS o; shift; if o=$(timeout "${LIMIT:-3000}" "$@" 2>&1); then echo "Note: $(date -u +%T) passed $((SECONDS - s)) s  $n"; else F=1; echo "Note: $(date -u +%T) FAILED $((SECONDS - s)) s  $n"; echo "$o" | tail -60 | sed 's/^/Note:     /'; fi; }
song() { env "${@:2}" cargo test --quiet --locked --release -p song --test "$1"; }
one() { local o; o=$(env "${@:4}" cargo test --quiet --locked --release -p "$1" --test "$2" -- --ignored "$3" 2>&1); local e=$?; echo "$o"; [ $e = 0 ] && [[ "$o" != *" 0 passed"* ]]; }
export -f said song one
export CARGO_TERM_COLOR=never
run() { said "$1" bash -c "$2"; }; export -f run
