import os,re,subprocess
os.chdir('/work/note')
F=[('automation stays in','crates/dawai/src/render.rs','.filter(|(_, curve)| curve.get("in").is_none())','.filter(|_| false)'),
('other tracks are heard too','crates/dawai/src/render.rs','std::slice::from_ref(track)','&std::slice::from_ref(track)[..0]'),
('the loudest is the last place','crates/tools/src/hear/in_time.rs','*loud >= most * NEARLY','*loud >= most')]
for f in F: assert open(f[1]).read().count(f[2])==1,f
env=dict(os.environ,CARGO_BUILD_JOBS='3',CARGO_INCREMENTAL='0')
for w,p,a,b in F[1:]:
    s=open(p).read()
    try:
        open(p,'w').write(s.replace(a,b))
        c=['-p','tools','--lib','--','hear::'] if 'tools' in p else ['-p','dawai','--test','one_note','--test','hear']
        r=subprocess.run(['cargo','test','--locked','--no-fail-fast']+c,capture_output=True,text=True,env=env); o=r.stdout+r.stderr
        n=re.findall(r'^test (\S+) .*FAILED',o,re.M)
        print('DOES NOT COMPILE' if re.search(r'^error(\[|: could not compile)',o,re.M) else ('noticed' if n else 'NOT'),w,n[:3],flush=True)
    finally: open(p,'w').write(s)
