# Plants one fault at a time and says which test notices.
cd /work/dawai/app
[ -z "$(git status -s .)" ] || { echo "not clean"; exit 1; }
fault() { python3 - "$2" "$3" "$4" <<'P' || return
import sys
p,a,b=sys.argv[1:]; s=open(p).read()
if a not in s: sys.exit("NOT FOUND "+a)
open(p,'w').write(s.replace(a,b,1))
P
echo "== $1"; node --test --test-reporter=spec --test-name-pattern="$5" gallery/still.test.ts 2>&1 | grep -E "AssertionError|^ℹ (pass|fail)|TimeoutError"|sort|uniq -c; git checkout -q -- "$2"; }
out="no picture is out"
case $1 in
1) fault "beat left out of the lane" views/lane.tsx 'moves={() => [now.beat(), ' 'moves={() => [' "$out"
   fault "the example's list gone" gallery/examples/over/example.ts '  moves: () => [nudged()],' '' "$out"
   fault "hidden forgets nothing" look/draw.tsx 'return again(); // hidden' 'return; // hidden' "$out"
   fault "fonts left out" look/draw.tsx '[w, h, d, fonts, ' '[w, h, d, ' "$out";;
2) fault "view left out of the ruler" views/ruler.tsx ', ...line.moves()]' ']' "$out"
   fault "new render doesn't count over" look/draw.tsx '[over, ...moves()]' '[...moves()]' "$out"
   fault "whole beats while paused" views/window.tsx 'now.playing ? Math.floor(beat) : beat' 'Math.floor(beat)' "within one beat"
   fault "a list that's always new" views/lane.tsx 'moves={() => [now.beat(), ' 'moves={() => [{}, now.beat(), ' "draws nothing for a second";;
esac
git status -s .
