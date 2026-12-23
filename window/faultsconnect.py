"""Planted faults for the owner's window, each in its own copy. `u`: without a browser. `b`: with one, one at a time."""
import subprocess,shutil,os,re,sys
from concurrent.futures import ThreadPoolExecutor
A='/work/dawai/app'
U=[('no fault','link/socket.ts','let socket','let socket'),
('the address is lost','link/act.ts','(o.is === "done" ? o.address','(false ? o.address'),
('the button without an address','link/act.ts','...(takes.has("address") && {','...({'),
('an address without its key','link/dawai.ts','(address && key ? { address, key,','(address ? { address, key: key ?? "",'),
]
B=[
('why it cannot be is not said','views/connect.tsx','"wrong" in got && !trouble','false','connect'),
('the key shows','views/connect.tsx','address.replaceAll(key, "••••••••")','address','connect'),
('dots are copied','views/connect.tsx','copies={command(at.address, at.isNew)}','copies={command(hidden, at.isNew)}','connect'),
('asked for before it is wanted','views/connect.tsx','  const short = agents || !room;','  useEffect(() => { void act.connect!(); }, []);\n  const short = agents || !room;','connect'),
('the button only opens','views/connect.tsx','onOpen(!close)','onOpen(true)','connect'),
('the words stay','views/connect.tsx','const short = agents || !room;','const short = !room;','connect'),
('it never gives way','views/connect.tsx','const short = agents || !room;','const short = agents;','connect'),
('nobody is said to come','link/live.tsx','  useArrivals(known, say);\n','','connect'),
('all are said to come','link/live.tsx','if (known.current) for (const p of people) if (!p.person && !known.current.has(p.id))','for (const p of people) if (!p.person)','connect'),
('agents seem to work','link/now.ts','shape: ++shape, is: "here"','shape: ++shape, is: "working"','connect'),
('the steps never come back','views/connect.tsx','  }, [trouble]);','  }, []);','connect'),
('the steps run off a low window','views/views.css','max-height: calc(100vh - 90px); ','','connect'),
('the panel still says nobody came','views/frame.tsx','act.connect && !agents && <ConnectAgent','act.connect && <ConnectAgent','connect'),
('text has a frame','views/views.css','.steps:focus-visible { outline: none; }','','connect'),
('a short break loses the steps','views/connect.tsx','if (!what) again','if (false) again','connect'),
('a new key is not said','views/connect.tsx','{at.isNew && <p>','{false && <p>','connect'),
('a new key is always said','views/connect.tsx','{at.isNew && <p>','{<p>','connect'),
('the old address stays in the way','views/connect.tsx','copies={command(at.address, at.isNew)}','copies={command(at.address)}','connect'),
('once is said to be enough','views/connect.tsx','{!at.isNew && " Once is enough."}',' Once is enough.','connect'),
('a press in the panel counts','views/connect.tsx','was.current = open && button!.contains(e.target as Node);','was.current = open;','connect'),
('a pointer that closed it opens it again','views/connect.tsx','const close = open || was.current;','const close = open;','connect'),
('a press let go elsewhere counts','views/connect.tsx',' onKeyDownCapture={() => { was.current = false; }}','','connect'),
('every change is said to be heard later','link/live.tsx','    owed.current = false;\n    const by','    const by','pretend'),
('a refusal is said under the hand','link/dawai.ts','else if (p.letGo) {','else if (false) {','pretend'),
]
P=["at all: dawai","both buttons","both buttons","both buttons","closes what it opened","comes while","a low window","comes while","here already","comes while","can't be reached","a low window","comes while","closes what","too short","old key","old key","old key","old key","press on Copy","closes what","press on Copy","a change made while","stays under the hand"]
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
    for r in e.map(lambda t: run(k,t[0],*t[1][:4],['link/socket.test.ts','link/dawai.test.ts','link/act.test.ts'] if k=='u' else [f'gallery/{t[1][4]}.test.ts']),todo): print(r,flush=True)
shutil.rmtree('/tmp/fwin')
