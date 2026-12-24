"""Plants one fault at a time in the tool `hear` and says which tests notice. Never under `timeout`: it has a limit of its own."""
import os, re, subprocess, sys, time
os.chdir('/work/hear')
H='crates/tools/src/hear.rs'; T='crates/tools/src/hear/in_time.rs'; A='crates/tools/src/hear/asked.rs'; S='crates/tools/src/hear/say.rs'; W='crates/tools/src/hear/silence.rs'; D='crates/dawai/src/agents.rs'
F=[
('reasons swapped',H,'if pitches.is_empty() { without } else { with }','if pitches.is_empty() { with } else { without }'),
('a loaded one is named',H,'!dawai.is_loaded(*sample)','dawai.is_loaded(*sample)'),
('end not faded',T,'if self.is_start { end } else { end.min(at) }','if self.is_start { self.long } else { at }'),
('mute though automated',W,'is && !moved && !automated','is && !moved'),
('only these is lost',D,'            tracks,\n            only_these,\n        });','            tracks,\n            only_these: only_these && false,\n        });'),
]
end=time.time()+float(sys.argv[1]); only=sys.argv[2:]
for f in F: assert open(f[1]).read().count(f[2])==1,f
env=dict(os.environ,CARGO_BUILD_JOBS='3',CARGO_INCREMENTAL='0',CARGO_TARGET_DIR='/work/hear/target')
def run(file):
    names=[]
    for a in ([['-p','tools','--lib','--','hear::']] if file!=D else [])+[['-p','dawai','--test','hear']]:
        p=subprocess.run(['cargo','test','--locked','--no-fail-fast']+a,capture_output=True,text=True,env=env)
        t=p.stdout+p.stderr
        names+=re.findall(r'^test (\S+) .*FAILED',t,re.M)
        if re.search(r'^error(\[|: could not compile)',t,re.M): return ['DOES NOT COMPILE']
        if names: break
    return names
if not only: print('as it is:',run(H) or 'all pass',flush=True)
for what,file,old,new in F:
    if only and not any(o in what for o in only): continue
    if time.time()>end: print('STOPPED, not tried from here:',what); break
    s=open(file).read()
    try:
        open(file,'w').write(s.replace(old,new)); r=run(file)
    finally: open(file,'w').write(s)
    print(('noticed  ' if r and r[0][0]!='D' else 'NOT      ')+what+': '+', '.join(r[:3]),flush=True)
