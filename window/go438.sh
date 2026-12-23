# #438's runs. rust: what the change can reach, then the look of the code. win: every browser test it can reach, one group after another. rest: planted faults and pictures.
cd /work/dawai; export CARGO_BUILD_JOBS=${JOBS:-3}
case $1 in
rust) date; cargo test -p link -p tools 2>&1 | grep -E "^(error|warning|test .*FAILED|test result)|panicked|-->|^  (left|right)" ; cargo test -p dawai --test agents --test starts --test window 2>&1 | grep -E "^(error|warning|test .*FAILED|test result)|panicked|-->|^  (left|right)"; cargo clippy -p link -p tools -p dawai --all-targets -- -D warnings 2>&1 | grep -E "^(error|warning)|-->" | head -20; date;;
win) date; for k in q c b v s g w; do echo "== $k"; bash /work/shots/gowin.sh $k 2>&1 | grep -vi "undici\|trace-warn"; done; date;;
rest) date; cd app; node /work/shots/connect.ts 2>&1 | grep -vi "undici\|trace-warn"; cd /work/shots; python3 faultsconnect.py u; python3 faultsconnect.py b; date;;
esac
