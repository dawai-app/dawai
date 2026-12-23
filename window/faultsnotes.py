"""Planted faults for the owner's window, each in its own copy. `u`: without a browser. `b`: with one, one at a time."""
import subprocess,shutil,os,re,sys
from concurrent.futures import ThreadPoolExecutor
A='/work/dawai/app'
U=[('no fault','views/rows.ts','const BOX','const BOX'),
('the height of this clip only','views/rows.ts','[undefined, ...clips, ...placed.map((p) => p.clip)]','[undefined, ...clips]'),
('more rows do not share','views/rows.ts','Math.floor(tall / n))) : HIGH.key','Math.floor(tall / many(rows)))) : HIGH.key'),
('follows by itself','views/timeline.ts','bar, is.beat), 0, false)','bar, is.beat), 0, true)'),
('F never stops','views/timeline.ts','if (this.following) this.following = false;\n    else super.follow();','super.follow();'),
('left where nothing is','views/timeline.ts','else if (from >= is.long) this.place(is.long - (to - from), to - from);',''),
('all in sight but not whole','views/timeline.ts','if (!from && to >= is.long) this.whole();\n    else if','if'),
('a page starts anywhere','views/timeline.ts','return Math.floor(beat / this.#is.bar + 1e-9) * this.#is.bar;','return beat;'),
('told for nothing','views/timeline.ts','    if (is.long === long && is.bar === bar && is.beat === beat) return;\n',''),
('longer has its own zoom','views/kept.ts','clipId(track, clip)]);','clipId(track, clip), clip?.beats]);'),
]
B=[
('the height is not kept','views/tabs/notes.tsx','if (!opened && !track.noNotes)','if (!track.noNotes && opened?.most !== mostRows(track))','notes'),
('rows get higher again','views/roll.tsx','Math.max(given.most, mostRows(track))','mostRows(track)','notes'),
('a grid without a clip','views/roll.tsx','                if (!clip) return;\n                const h = Math.min(box, all); // nothing','                const h = Math.min(box, all); // nothing','notes'),
('the rows scroll without a clip','views/views.css','.notes .rows.empty { overflow: hidden; }','','notes'),
('it shrinks again','views/tabs/notes.tsx','style={{ height: opened?.high }}','','notes'),
('a pinch reaches the page','views/editor.tsx','if (w.ctrlKey || w.metaKey) w.preventDefault();','','notes'),
('no scrolling along the clip','views/roll.tsx','!openTrack && line instanceof Zooming ? line : undefined','undefined','notes'),
('keys anywhere below','views/editor.tsx','!on.ofClip || !shown','!shown','notes'),
('the focus is lost','views/editor.tsx','<div className="bar" {...keeps}>','<div className="bar">','notes'),
('another clip during a pinch','views/editor.tsx','hand.scrolls = true;','','notes'),
('another clip during a drag','views/editor.tsx','{ hand.down = true; }','{}','notes'),
('it never comes','views/editor.tsx','hand.scrolls = false; look((n) => n + 1);','look((n) => n + 1);','notes'),
('a name pushes the buttons out','views/views.css','.editor .bar .clip-name { flex: 0 1 auto; min-width: 0;','.editor .bar .clip-name {','notes'),
('longer moves it','views/editor.tsx','useLayoutEffect(() => { whole.clip = clipBars(song, shown); });','useLayoutEffect(() => { const c = clipBars(song, shown); if (c.long !== whole.end) { whole.clip = c; whole.whole(); } });','notes'),
]
P=["keeps its height","keeps its height","where there's no clip","where there's no clip","first sound","Automation and Fills","below Clips, a pinch","Automation and Fills","below Clips, a pinch","never comes during","never comes during","never comes during","a long clip name","makes a zoomed clip longer"]
def copy(root,f,x,y,t=None):
    app=root+'/app'; os.makedirs(app)
    subprocess.run(f'cd {A} && cp -r $(ls -A | grep -v -e node_modules -e dist) {app}/ && ln -s {A}/node_modules {app}/node_modules && mkdir -p {root}/crates/kit {root}/crates/time && cp -r ../crates/link {root}/crates/ && cp ../crates/kit/units.json {root}/crates/kit/ && cp ../crates/time/examples.json {root}/crates/time/ && cp -r ../plan {root}/',shell=True,check=True)
    g=app+'/gallery/open.ts'; o=open(g).read(); open(g,'w').write(o.replace('30_000','5_000'))
    s=open(f'{app}/{f}').read()
    if x not in s: return None
    open(f'{app}/{f}','w').write(s.replace(x,y,1)); return app
def run(k,i,name,f,x,y,files):
    app=copy(f'/tmp/fwin/{k}{i}',f,x,y)
    if not app: return f'NOT FOUND  {name}'
    try: o=subprocess.run(['node','--test','--test-reporter=tap',*(['--test-name-pattern='+P[i]] if k=='b' else []),*files],cwd=app,capture_output=True,text=True,timeout=90).stdout
    except subprocess.TimeoutExpired: return f'TOO LONG   {name}'
    bad=[b for b in re.findall(r'^ *not ok \d+ - (.*)',o,re.M) if not b.endswith('.ts')]; n=re.search(r'# pass (\d+)',o)
    return f'{"noticed   " if bad else "NOTHING   "} {name}: {n and n[1]} pass; {"; ".join(b[:80] for b in bad[:3])}'
k=sys.argv[1]; only=[int(x) for x in sys.argv[2:]]
shutil.rmtree('/tmp/fwin',ignore_errors=True)
todo=[(i,a) for i,a in enumerate(U if k=='u' else B) if not only or i in only]
with ThreadPoolExecutor(4 if k=='u' else 1) as e:
    for r in e.map(lambda t: run(k,t[0],*t[1][:4],['gallery/rows.test.ts','gallery/timeline.test.ts','gallery/parts.test.ts'] if k=='u' else [f'gallery/{t[1][4]}.test.ts']),todo): print(r,flush=True)
shutil.rmtree('/tmp/fwin')
