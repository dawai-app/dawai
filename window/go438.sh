# #438 with #435, one list in order, on the joined branch, checked out clean here as `joined`. Each step prints how it ended; the first two stop the list if they fail.
#   1 rust: compile and test what the change can reach, then the code checks
#   2 quick: the window's types and quick tests
#   3 screen: every browser test, one file at a time, so one browser at a time
#   4 slow: the changed ones once with the browser slowed down
#   5 pictures  6 reviewer-96's trials. Then by themselves: safe (faults about the key and the address), faults (the rest and #435's)
cd /work/dawai; export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=${JOBS:-3} SAFE="1 2 3 0 14 15 16 17 18" REST="4 5 6 7 8 9 10 11 12 13 19 20 21 22 23"; F='^(error|warning|test .*FAILED|test result|failures)|panicked|^ +--> |^  (left|right)|^ *✖|^ℹ (pass|fail|duration)|Error|actual|expected|^ +[+-] |test.ts:'
# touch /tmp/hold438 to stop before the next step. It then says which are left.
step() { echo "== $1 $(date +%T)"; }
clean() { grep -vi "undici\|trace-warn"; }
L=(${@:-rust quick screen slow pictures trials}); for i in ${!L[@]}; do s=${L[$i]}; [ -e /tmp/hold438 ] && { echo "HELD, left: ${L[@]:$i}"; exit 3; }; step $s; case $s in
rust) set -o pipefail; { cargo test -p link -p tools && cargo test -p dawai --test agents --test starts --test window && cargo clippy --quiet --locked -p link -p tools -p dawai --all-targets -- -D unused && cargo fmt --all --check; } 2>&1 | tee /work/shots/rust438.log | grep -E "$F" ; [ ${PIPESTATUS[0]} = 0 ] || { echo "RUST FAILED"; exit 1; }; set +o pipefail;;
quick) (cd app; npx tsc --noEmit -p . | clean; node --test --test-reporter=spec 'look/*.test.ts' 'time/*.test.ts' 'link/*.test.ts' 2>&1 | grep -E "$F" | clean);;
screen) (cd app; node --test --test-concurrency=1 --test-reporter=spec 'gallery/*.test.ts' 2>&1 | grep -E "$F" | clean);;
slow) bash /work/shots/slowrun.sh 4 "too short|screen reader|press on Copy|agent comes|a change made while|stays under the hand" gallery/connect.test.ts gallery/pretend.test.ts;;
pictures) (cd app; node /work/shots/connect.ts 2>&1 | clean; mkdir -p /work/shots/435; node /work/shots/shots435.mjs /work/shots/435 2>&1 | clean);;
trials) [ -f /work/shots/trials96.sh ] && bash /work/shots/trials96.sh;;
safe) (cd /work/shots; python3 faultsrust.py; python3 faultsconnect.py u; python3 faultsconnect.py b $SAFE);;
faults) (cd /work/shots; python3 faultsconnect.py b $REST); (cd app; python3 /work/shots/faults435.py; git status --short);;
esac; done; step done
