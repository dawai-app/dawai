# a: the other screens' tests. s: nothing-is-stuck. p: faults without a browser. b: faults with one (about 5 s each).
cd /work/dawai/app
t() { node --test --test-reporter=spec "$@" 2>&1 | grep -E "^ *✖|^ℹ (pass|fail|duration)|Error \[|actual|expected"; }
fault() { python3 - "$3" "$4" "$5" <<'P' || return
import sys
p,a,b=sys.argv[1:]; s=open(p).read()
if a not in s: sys.exit("NOT FOUND "+a)
open(p,'w').write(s.replace(a,b,1))
P
 sed -i "s/30_000/4_000/" gallery/open.ts
 echo "== $2"; timeout 30 node --test --test-reporter=spec ${ONLY:+"--test-name-pattern=$ONLY"} gallery/$1.test.ts 2>&1 | grep -E "^✖ [^f]|^ℹ (pass|fail) " | sort -u; git checkout -q -- "$3" gallery/open.ts; }
clean() { [ -z "$(git status -s .)" ] || { echo "not clean"; exit 1; }; }
case $1 in
a) t gallery/views.test.ts gallery/states.test.ts; t gallery/slots.test.ts;;
s) t gallery/still.test.ts;;
p) clean
 fault rows "long notes aren't cut" look/heard.ts 'long: every - n.at' 'long: n.long'
 fault rows "cut kept for another loop" look/heard.ts 'was?.every === every' 'was'
 fault rows "into forgotten" views/rows.ts 'first = from - into' 'first = from'
 fault rows "strays not moved" views/rows.ts 'pitch: -1' 'pitch: n.pitch'
 fault rows "bar's end doesn't cut" views/rows.ts 'Math.min(until, bar.at + bar.length, start + step)' 'Math.min(until, start + step)'
 fault rows "opens at the top" views/rows.ts 'high - middle + 0.5' 'high - middle'
 fault rows "waiting counts" views/model.ts '!p.waiting && p.from < right' 'p.from < right'
 fault rows "nine rows cut" views/rows.ts 'most: 270' 'most: 264';;
b) clean
 fault notes "strip 3 px off" views/views.css '.notes .area { position: absolute; inset: 0 0 0 var(--strip); }' '.notes .area { position: absolute; inset: 0 0 0 calc(var(--strip) + 3px); }'
 fault notes "place not kept" views/roll.tsx 'kept.put(place, top.current);' ''
 fault notes "moves on a change" views/roll.tsx '[place, !tall]' '[place, !tall, rows]) ; useLayoutEffect(() => { if (tall) box.current!.scrollTop = firstTop(rows, tall); }, [rows]'
 fault notes "boxes follow the zoom" views/grid.tsx 'grid.by === "zoom" ? { ...grid, by: 0.25 } : grid' 'grid'
 fault notes "scroll never leaves" views/views.css '.notes .rows { height: 100%;' '.notes .rows { overscroll-behavior: contain; height: 100%;'
 fault notes "notes from the grid" views/song.tsx 'launched ?? here?.clip;' 'launched ?? here?.clip ?? t.clips[0];'
 fault notes "doesn't follow a scroll" views/song.tsx 'nearest(t, now.beat(), line.view)' 'nearest(t, now.beat(), [0, 1e6])'
 fault notes "grid says the zoom" views/tabs/notes.tsx ' boxes={!!p.track.rows}' ''
 fault notes "lines under the last drum" views/roll.tsx 'const h = Math.min(box, all); //' 'const h = box; //'
 fault notes "one place for all clips" views/roll.tsx '`top ${id}`' '"top"';;
c) clean
 fault notes "names stay" views/roll.tsx 'translateY(${-top.current}px)' 'translateY(0px)'
 fault notes "canvas doesn't cut" look/many.ts 'const notes = heard(r.notes, r.every), first' 'const notes = r.notes, first'
 fault notes "no repeat line" views/roll.tsx 'if (every * beat >= REPEATS)' 'if (false)'
 fault notes "not dimmed" views/roll.tsx 'c.globalAlpha = 0.7;' 'c.globalAlpha = 0;'
 fault notes "browser anchors" views/views.css 'overflow-anchor: none; ' ''
 fault rows "narrow bars" views/rows.ts 'if (step * beat < BOX) continue;' ''
;;
d) clean
 fault still "colour left out" views/roll.tsx 'when={() => [runs, paint.editor.note,' 'when={() => [runs,'
 ONLY="largest|without a GPU"
 fault speed "only the canvas doesn't cut" look/many.ts 'const notes = heard(r.notes, r.every), first' 'const notes = r.notes, first'
 fault speed "only the chip doesn't cut" look/many.ts 'notes = heard(r.notes, every);' 'notes = r.notes;'
esac
git status -s .
