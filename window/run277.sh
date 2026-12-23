# a: all browser tests that touch this. b: planted faults.
cd /work/dawai/app
t() { node --test --test-reporter=spec "$@" 2>&1 | grep -E "^ *✖|^ℹ (pass|fail|duration)|Error \[|actual|expected"; }
case $1 in
a) t gallery/views.test.ts gallery/states.test.ts; t gallery/slots.test.ts; t gallery/still.test.ts; t gallery/speed.test.ts;;
b) [ -z "$(git status -s .)" ] || { echo "not clean"; exit 1; }
 fault() { python3 - "$2" "$3" "$4" <<'P' || return
import sys
p,a,b=sys.argv[1:]; s=open(p).read()
if a not in s: sys.exit("NOT FOUND "+a)
open(p,'w').write(s.replace(a,b,1))
P
 echo "== $1"; timeout 45 node --test --test-reporter=spec --test-name-pattern="way back|out of view" gallery/views.test.ts gallery/timeline.test.ts 2>&1 | grep -E "AssertionError|TimeoutError|^ℹ (pass|fail)"|sort|uniq -c; git checkout -q -- "$2"; }
 fault "second click jumps" views/ruler.tsx 'if (e.detail > 1) return;' ''
 fault "whole song first" views/ruler.tsx '<GridMenu {...snap} line={line} />' '{zoomed && <Button small>x</Button>}<GridMenu {...snap} line={line} />'
 fault "never says it left" views/timeline.ts 'if (this.away !== this.#away)' 'if (false)'
 fault "keyboard lost" views/ruler.tsx 'ruler().focus({ preventScroll: true });' ''
 fault "doesn't follow" views/ruler.tsx 'line.follow();' 'line.whole();'
 fault "no words on pointing" views/song.tsx '? `${on.name}: ${words}` : ""' '? "" : ""';;
esac
git status -s .
