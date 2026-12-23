import json,re,glob,os,subprocess
folders={}
def sh(*a): return subprocess.run(a,capture_output=True,text=True).stdout
uses={}
for t in glob.glob('crates/*/Cargo.toml'):
    n=os.path.basename(os.path.dirname(t)); s=open(t).read()
    uses[n]=set(os.path.basename(p) for p in re.findall(r'path *= *"\.\./([^"/]+)"',s))
def reached(c):
    f=set(c)
    while True:
        m={n for n,u in uses.items() if u&f}-f
        if not m: return f
        f|=m
allc=set(uses)
bodies={}
rows=[]
for p in sorted(json.load(open('/work/merged.json')),key=lambda p:p['mergedAt']):
    f=[x['path'] for x in p['files']]
    if f==['CHANGELOG.md']: continue
    rust=[x for x in f if x.startswith('crates/')]
    everything=any(x in('Cargo.toml','Cargo.lock') or x.endswith('Cargo.toml') or x=='check' or x.startswith('checks/') for x in f)
    r=reached({x.split('/')[1] for x in rust}) | ({'nodes'} if 'plan/node-files.md' in f else set())
    app=any(x.startswith('app/') or x in('crates/time/examples.json','crates/kit/units.json') or x.startswith('crates/link/messages/') for x in f)
    c=json.loads(sh('gh','api',f"repos/dawai-app/dawai/issues/{p['number']}/comments?per_page=100"))
    look=rt=None
    for x in c:
        for m in re.finditer(r'(passed|failed)\s+took\s+([\d.]+) s.*checks/(full/look|quick/rust-test)\b(?!,)',x['body']):
            if m[3]=='full/look': look=float(m[2])
            else: rt=float(m[2])
    rows.append((p['number'],p['mergedAt'][11:16],len(allc-r),sorted(allc-r) if len(r)>0 else 'ALL',everything,app,look,rt,p['title'][:45]))
    print(f"#{p['number']} {p['mergedAt'][11:16]} skips {len(allc-r):2} of {len(allc)} crates; look {'needed' if app else 'could skip'}; {'changes Cargo/checks: ' if everything else ''}; look={look} rust-test={rt} {p['title'][:45]}")
n=len(rows);print(n,'changes; look skippable',sum(not r[5] for r in rows),'; no crate reached',sum(r[2]==15 for r in rows),'; some crates skipped',sum(0<r[2]<15 for r in rows),'; touches Cargo files or checks',sum(r[4] for r in rows))
