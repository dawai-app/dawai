"""Faults that only show in a browser: each in its own copy of the app, two at once. The first has no fault, and must pass."""
import subprocess,shutil,os,re,sys
from concurrent.futures import ThreadPoolExecutor
A='/work/dawai/app'
F=[('no fault','link/live.tsx','return null;','return null;'),
('every drag the same group','link/live.tsx','hand.n++;',''),
('the notice at each change, not once a Play','link/live.tsx','owed.current = false;',''),
('settled under the hand','link/live.tsx','letGo: () => hand.down?.until','letGo: () => undefined'),
('coming not counted again as it plays','link/live.tsx','music && barAt(music, beat)]','0]'),
('nothing said after dawai restarted','link/live.tsx','if (known.restarted) say(','if (false) say('),
('a refused name closes its field','link/live.tsx','return !!at && at !== document.body && !at.matches("input.rename");','return true;'),
('what dawai cannot do yet is not off','look/controls/basic.tsx','(why ? {','(false ? {'),
('Not saved goes when dawai stopped','views/frame.tsx','{saved !== "yes" && <','{saved !== "yes" && !off && <'),
('no song says No players yet','views/window.tsx','side={trouble !== "other" && ','side={'),
('the refusal has no way to close','link/live.tsx','else next.delete(row);',''),
('Not heard yet missing','views/frame.tsx','{unheard && !off &&','{false &&'),
('paused, it draws every frame','link/live.tsx','if (now.every((x, i) => x === last.current[i])) return;',''),
]
# For these only the tests that should notice: each other test passed with it before, or has nothing to do with it.
ONLY={7:"what dawai can't do yet",8:'not saved',9:'another version',10:'refused cancel',11:'made while it plays'}
def run(a):
    i,(name,f,x,y)=a; root=f'/tmp/f303b/{i}'; app=root+'/app'; os.makedirs(app)
    subprocess.run(f'cd {A} && cp -r $(ls -A | grep -v node_modules) {app}/ && ln -s {A}/node_modules {app}/node_modules && mkdir -p {root}/crates/kit && cp -r ../crates/link {root}/crates/ && cp ../crates/kit/units.json {root}/crates/kit/ && cp -r ../plan {root}/',shell=True,check=True)
    s=open(f'{app}/{f}').read()
    if x not in s: return f'NOT FOUND  {name}'
    open(f'{app}/{f}','w').write(s.replace(x,y,1))
    g=f'{app}/gallery/open.ts'; s=open(g).read(); open(g,'w').write(s.replace('30_000','4_000'))
    try: o=subprocess.run(['node','--test','--test-reporter=tap',*(['--test-name-pattern='+ONLY[i]] if i in ONLY else []),'gallery/pretend.test.ts'],cwd=app,capture_output=True,text=True,timeout=60).stdout
    except subprocess.TimeoutExpired: return f'TOO LONG   {name}'
    bad=[b for b in re.findall(r'^ *not ok \d+ - (.*)',o,re.M) if not b.endswith('.ts')]; n=re.search(r'# pass (\d+)',o)
    return f'{"noticed   " if bad else "NOTHING   "} {name}: {n and n[1]} pass; {"; ".join(b[:75] for b in bad[:3])}'
only=[int(x) for x in sys.argv[1:]]
shutil.rmtree('/tmp/f303b',ignore_errors=True)
with ThreadPoolExecutor(1) as e:
    for r in e.map(run,[a for a in enumerate(F) if not only or a[0] in only]): print(r,flush=True)
shutil.rmtree('/tmp/f303b')
