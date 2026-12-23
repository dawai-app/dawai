"""What each of A's seven seeds shows, on main in /work/m: the extra recording, and what happened to it since it was last told."""
import os,re,subprocess
os.chdir('/work/m'); env=dict(os.environ,CARGO_BUILD_JOBS='3',CARGO_TARGET_DIR='/work/m-target',STAGE_SESSIONS='1')
for seed in [3411,3589,4891,9026,10135,11952,13425]:
    o=subprocess.run('cargo test --locked --release -q -p stage --test sessions once_everything -- --nocapture',shell=True,env=dict(env,STAGE_SEED=str(seed)),capture_output=True,text=True)
    L=(o.stdout+o.stderr).splitlines()
    stop=[i for i,l in enumerate(L) if l.startswith('STOP ')]
    if not stop: print(seed,'NO STOP',L[-5:]); continue
    i=stop[0]; m=re.match(r'STOP (\d+) list (\[.*?\]) told (\[.*\])',L[i]); n=m[1]
    extra=set(re.findall(r'"([^"]+)"',m[3]))-set(re.findall(r'"([^"]+)"',m[2]))
    for x in extra:
        told=[k for k in range(i) if re.match(rf'TOLD \d {n} ',L[k])]
        last=max(k for k in told if x in L[k]) ; later=[L[k] for k in told if k>last]
        what=[L[k].split()[0] for k in range(last+1,i) if L[k].startswith(('LOADED','UNLOADED')) and x in L[k]]
        print(f'{seed}: #{n}, extra {x}; since last told: {what}; told again without it: {later[:3]}')
