# old|new|fault|whole: the test held to one processor, with other gallery tests on the same one.
cd /work/dawai/app
[ -z "$(git status -s .)" ] || { echo "not clean"; exit 1; }
one='draws nothing for a second'
run() { timeout "$2" taskset -c 0 node --test --test-reporter=spec ${3:+--test-name-pattern="$3"} gallery/$1 2>&1 | grep -E "^ *[✖✔]|AssertionError|^ℹ (pass|fail|duration)" | grep -v '▶' | sort -u; }
beside() { taskset -c 0 node --test gallery/states.test.ts >/tmp/beside.log 2>&1 & B=$!; }
stop() { kill $B 2>/dev/null; wait $B 2>/dev/null; }
# A copy of the test whose pages get no frame for a second, then half a second of them, over and over.
stalled() { python3 - "$1" "$2" <<'P'
import sys
s=open(sys.argv[1]).read(); a='await gallery.own(ask), seek'; assert s.count(a)==1 or 'await gallery.own(ask)' in s
s=s.replace('await gallery.own(ask)','await gallery.own(ask, stall)',1)
i=s.index('test("a paused window')
s=s[:i]+"""const stall = (page: Page) => page.addInitScript(() => {
  const real = requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (f) => real((t) => { const at = performance.now() % 1500; if (at < 1000) setTimeout(() => f(performance.now()), 1000 - at); else f(t); });
});
"""+s[i:]
open(sys.argv[2],'w').write(s)
P
}
quick() { timeout 60 node --test --test-reporter=spec --test-name-pattern="$one" gallery/$1 2>&1 | grep -E "^ *[✖✔]|AssertionError|^ℹ (pass|fail|dur)" | sort -u; }
case $1 in
stall) git show a8caa7b:app/gallery/still.test.ts > /tmp/old.ts; stalled /tmp/old.ts gallery/still-old.test.ts; stalled gallery/still.test.ts gallery/still-new.test.ts
  for i in 1 2; do echo "== old, frames held back $i"; quick still-old.test.ts; done
  for i in 1 2 3; do echo "== new, frames held back $i"; quick still-new.test.ts; done
  rm gallery/still-old.test.ts gallery/still-new.test.ts;;
old) git show a8caa7b:app/gallery/still.test.ts > gallery/still-old.test.ts; beside; for i in 1 2 3; do echo "== old $i"; run still-old.test.ts 60 "$one"; done; stop; rm gallery/still-old.test.ts;;
new) beside; for i in 1 2 3; do echo "== new $i"; run still.test.ts 90 "$one"; done; stop;;
fault) sed -i 's/else if (now > p.until) p.at = Math.max(v, p.at - 0.012);/\/\/PLANTED/' look/controls/dials.tsx; grep -c PLANTED look/controls/dials.tsx; echo "== peak never lands"; node --test --test-reporter=spec --test-name-pattern="$one" gallery/still.test.ts 2>&1 | grep -E "AssertionError|^ℹ (pass|fail|dur)"|sort|uniq -c; git checkout -q look/controls/dials.tsx
  python3 - <<'P'
p='views/lane.tsx'; s=open(p).read(); a='moves={() => [now.beat(), '; assert a in s; open(p,'w').write(s.replace(a,'moves={() => [{}, now.beat(), '))
P
  echo "== a list that's always new"; node --test --test-reporter=spec --test-name-pattern="$one" gallery/still.test.ts 2>&1 | grep -E "AssertionError|^ℹ (pass|fail)"|sort|uniq -c; git checkout -q views/lane.tsx;;
whole) run still.test.ts 60;;
esac
git status -s .
