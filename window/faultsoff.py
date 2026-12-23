"""Planted faults for the owner's window, each in its own copy. `u`: without a browser. `b`: with one, one at a time."""
import subprocess,shutil,os,re,sys
from concurrent.futures import ThreadPoolExecutor
A='/work/dawai/app'
U=[('no fault','link/socket.ts','let socket','let socket'),
('a drag has no words of its own','link/dawai.ts','listed(this.#known.happened, change, together)','listed(this.#known.happened, change)'),
('the words go with an undo','link/dawai.ts','here(h) ? { ...line(h),','here(h) ? { change: h.change,'),
('the words go with a redo','link/dawai.ts','again(h) ? { ...line(h),','again(h) ? { change: h.change,'),
('undone by You','link/now.ts','p.shape === 0 ? "you" : p.name','p.name'),
('the words are not shown','link/now.ts','text: together ?? c.called','text: c.called'),
]
B=[
('off has an outline','look/styles/basic.css','.button[data-cannot] { background: none; color: var(--dim);','.button[data-cannot] { background: none; color: var(--dim); box-shadow: inset 0 0 0 1px var(--line);'),
('off takes less room','look/styles/basic.css','.button[data-cannot] { background: none;','.button[data-cannot] { padding: 0 5px; background: none;'),
('launching has an outline','look/styles/music.css','.launch[data-cannot] { background: none; color: var(--dim);','.launch[data-cannot] { background: none; color: var(--dim); box-shadow: inset 0 0 0 1px var(--line);'),
('the Ramp box is there','views/frame.tsx','{!off && song.macros.length > 0 && <div','{song.macros.length > 0 && <div'),
('Record moves is there','views/frame.tsx','{!off && <Button kind="alarm"','{<Button kind="alarm"'),
('Ramp in the menu looks alive','views/frame.tsx','cannot: off, onPress','onPress'),
('no word about no macros','views/frame.tsx','{!song.macros.length && <p','{false && <p'),
('the strip never says it','views/window.tsx','unused={!waited}','unused={false}'),
('the strip says it for ever','views/window.tsx','wait(true);',';'),
('it says it again after a wait','views/window.tsx','unused={!waited}','unused={!song.coming.length}'),
('one that is not on the strip counts','views/window.tsx','live.song.coming.some((c) => !c.when)','live.song.coming.length > 0'),
('heard later stays','link/live.tsx','if (state !== "on") unsay("heard later");','','pretend'),
('an undo is a line of its own','link/dawai.ts','if (all.some((h) => here(h) || again(h))) return','if (false) return','pretend'),
('S says nothing','link/act.ts','solo: () => say({ id: "no solo", text: "dawai can’t solo tracks yet." })','solo: nothing','pretend'),
('it speaks of Pause while paused','link/act.ts','dawai.known().playback.playing ? " To stop','true ? " To stop','pretend'),
('a word that works is dim','look/styles/basic.css','.button.quiet { background: none; color: var(--ink); }','.button.quiet { background: none; color: var(--dim); }','gallery'),
]
B=[(*b[:4],b[4] if len(b)>4 else 'pretend') for b in B]
P=["is off, says so"]*5+["Ramp in a knob"]*2+["next 8 bars say"]*4+["heard later isn","a drag is one group","is off, says so","is off, says so","can be pressed is bright"]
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
    for r in e.map(lambda t: run(k,t[0],*t[1][:4],['link/act.test.ts','link/dawai.test.ts'] if k=='u' else [f'gallery/{t[1][4]}.test.ts']),todo): print(r,flush=True)
shutil.rmtree('/tmp/fwin')
