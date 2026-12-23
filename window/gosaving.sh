# Saving on the joined branch (builder-34's), one browser at a time. Steps: quick screen slow pictures, then faults. touch /tmp/holdsave stops before the next step.
cd /work/dawai; F='^ *✖|^ℹ (pass|fail|duration)|Error|actual|expected|^ +[+-] |test.ts:'; c() { grep -vi "undici\|trace-warn"; }
L=(${@:-quick screen slow pictures}); for i in ${!L[@]}; do s=${L[$i]}; [ -e /tmp/holdsave ] && { echo "HELD, left: ${L[@]:$i}"; exit 3; }; echo "== $s $(date +%T) $(git rev-parse --short HEAD)"; case $s in
quick) (cd app; npx tsc --noEmit -p . | c; node --test --test-reporter=spec 'look/*.test.ts' 'time/*.test.ts' 'link/*.test.ts' 2>&1 | grep -E "$F" | c);;
screen) (cd app; node --test --test-concurrency=1 --test-reporter=spec 'gallery/*.test.ts' 2>&1 | grep -E "$F" | c);;
slow) bash /work/shots/slowrun.sh 4 "saving|saved|Cmd S|start|button closes" gallery/connect.test.ts gallery/pretend.test.ts;;
pictures) (cd app; node /work/shots/savingshots.ts 2>&1 | c);;
faults) (cd /work/shots; python3 faultssave.py u; python3 faultssave.py b 0 1 3 10 11 25 26);;
esac; done; echo "== done $(date +%T)"
