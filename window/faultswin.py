"""Planted faults for the owner's window, each in its own copy. `u`: without a browser. `b`: with one, one at a time."""
import subprocess,shutil,os,re,sys
from concurrent.futures import ThreadPoolExecutor
A='/work/dawai/app'
U=[('no fault','link/socket.ts','let socket','let socket'),
('heard after the end','link/socket.ts','if (!over) to.heard','to.heard'),
('ends twice','link/socket.ts','if (over) return; over = true;','over = true;'),
('connects though closed','link/socket.ts','      if (over) return;\n',''),
('waits for dawai to say goodbye','link/socket.ts','queueMicrotask(end);',''),
('a failed look-up is never the end','link/socket.ts','.catch(end)','.catch(() => {})'),
('any answer is an address','link/socket.ts','if (!Number','if (false && !Number'),
('an empty secret is one','link/socket.ts',' || !secret',''),
('the first address for good','link/socket.ts','where().then','(((connectTo as any).w ??= where()) as ReturnType<typeof where>).then'),
('fault: pending never told','link/dawai.ts','all.forEach((p) => this.#finish(p, { is: "gone" }));',''),
('fault: the song stays','link/dawai.ts','this.#tell({ state, fault, music: undefined,','this.#tell({ state, fault,'),
('fault: it tries again','link/dawai.ts','  #nothing(state: State, fault?: Known["fault"]) {\n    this.#calm();','  #nothing(state: State, fault?: Known["fault"]) {'),
('fault: said twice after a restart','link/dawai.ts',' && this.#known.state !== "fault")',')'),
('fault: its words stay','link/dawai.ts','state: "on", fault: undefined,','state: "on",'),
('fault: still ready for requests','link/dawai.ts','    this.#calm();\n    this.#ready = false;','    this.#calm();'),
('fault: the jump that waits','link/dawai.ts','...(this.#jump ? [this.#jump.made] : [])];\n    this.#jump = undefined;\n    this.#under','];\n    this.#jump = undefined;\n    this.#under'),
('hello counts for good','link/dawai.ts','if (this.#known.there !== this.#greeted) this.#tell({ there: this.#greeted });',''),
('slow is there only once','link/dawai.ts','    this.#greeted = true;\n',''),
('stopped before a first song','link/dawai.ts','if (this.#known.state !== "opening") {','{'),
]
B=[('no fault','link/live.tsx','return at','return at','window'),
('it asks /where once','window/main.tsx','connectTo(async () => read(await fetch("/where", { cache: "no-store" })))','connectTo(((w?: ReturnType<typeof read>) => () => (w ??= fetch("/where").then(read)))())','window'),
('nothing before the first song','link/live.tsx','return at ? <Reaching','return false ? <Reaching','window'),
('slow is said as gone','link/live.tsx','there ? "slow" : "away"','"away"','window'),
('the title never changes','link/live.tsx','document.title = name || "dawai";','','window'),
('white before it loads','window/index.html','#142421','#ffffff','window'),
('Cmd S is the browser\'s','link/live.tsx','      e.preventDefault(); // or','      // or','pretend'),
('Cmd S while stopped','link/live.tsx','["on", "lost", "away"].includes(dawai.known().state)','true','pretend'),
('a failed save goes by itself','link/live.tsx','stays: saving.saving === "failing"','stays: false','pretend'),
('a level looks silent','look/controls/dials.tsx','meter ? "" : " unmetered"','""','pretend'),
('fault: it says there are no tracks','link/live.tsx','none={!music}','none={false}','pretend'),
('how to quit is missing from the panel','views/frame.tsx',': saved.failing} {quit}',': saved.failing}','pretend'),
('how to quit is missing from the message','views/frame.tsx','{fault?.text} {quit}','{fault?.text}','pretend'),
("Cmd S from a field is the browser's",'link/live.tsx','addEventListener("keydown", save, true); //','addEventListener("keydown", save); //','pretend'),
('a level is taller without a meter','look/controls/dials.tsx','" unmetered"','" line unmetered"','gallery'),
('Add a clip can be pressed','link/act.ts',', "addClip"','','pretend'),
]
P=['',"starts again somewhere else","isn't there","sends no song","title is","dark before","Cmd S","Cmd S","Cmd S","never looks silent","another version, or a fault","how to quit","how to quit","Cmd S","same size",'can.t do yet']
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
    for r in e.map(lambda t: run(k,t[0],*t[1][:4],['link/socket.test.ts','link/dawai.test.ts'] if k=='u' else [f'gallery/{t[1][4]}.test.ts']),todo): print(r,flush=True)
shutil.rmtree('/tmp/fwin')
