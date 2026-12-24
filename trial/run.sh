#!/bin/bash
# #468: the ticket's table, and more sounds, for a grid of numbers from one build.
set -uo pipefail
cargo build --locked -p dawai 2>&1 | tail -2
target/debug/dawai render --first-song --to "$PWD/first.wav"
export FIRST_SONG="$PWD/first.wav"
cargo test --locked -p measure --test hits --no-run --message-format=json 2>built.err | python3 -c "
import sys,json
for l in sys.stdin:
    try: x=json.loads(l)
    except ValueError: continue
    if x.get('executable') and x['target']['name']=='hits' and 'test' in x['target']['kind']: print(x['executable'])" > prog
grep -E "^(error|warning)" -A14 built.err | head -120
prog=$(cat prog); [ -n "$prog" ] || exit 1
mkdir -p out
one() { local name="$1"; shift; env "$@" "$prog" --include-ignored --nocapture --test-threads=1 > "out/$name" 2>&1; }
export -f one; export prog
{
echo "none MANY_BANDS=-1 STILL_GROWS=999"
echo "usual A=1"
for v in 3 4 6 7; do echo "louder$v LOUDER=$v"; done
for v in 0.3 0.4 0.6 0.7; do echo "steep$v AS_STEEP=$v"; done
for v in 0.6 0.75 1.05 1.2; do echo "bands$v MANY_BANDS=$v"; done
for v in 0.8 0.85 0.93 0.96; do echo "alike$v ALIKE=$v"; done
for v in 2 2.5 4 5; do echo "grows$v STILL_GROWS=$v"; done
} | xargs -P 4 -L 1 bash -c 'one "$@"' _
for f in out/none out/usual $(ls -tr out/* | grep -v -E "none|usual"); do
  echo "=== $f"; grep -E "of 30 (wrong|lines)|of 140|^T |^test T |test result|FAILED|panicked" "$f" | sed 's/^test .*\.\.\. //' | grep -v "^ok$"
done
cargo run --release --locked -p measure --example hits 2>&1 | tail -3
echo PASSED
