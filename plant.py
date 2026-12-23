"""Plants one mistake at a time and says which tests notice. python3 plant.py <list.py> [from to]
The list has ROOT, FILE, TEST (a cargo test command's arguments) and F = [(name, [(old, new), ...]), ...].
It always puts the file back, and stops by itself after 100 s. Never under `timeout`."""
import os,re,runpy,subprocess,sys,time
L=runpy.run_path(sys.argv[1]); os.chdir(L['ROOT']); part=L['F'][int(sys.argv[2]):int(sys.argv[3])] if len(sys.argv)>3 else L['F']
if subprocess.run(['git','diff','--quiet']).returncode: sys.exit('not clean')
env={**os.environ,'CARGO_BUILD_JOBS':'3','CARGO_INCREMENTAL':'0'}; env.pop('CARGO_TARGET_DIR',None); t0=time.time(); missed=0
for k,(name,edits,*file) in enumerate(part):
    if time.time()-t0>100: print('time is up before number',k,name); break
    p=(file or [L['FILE']])[0]; src=open(p).read(); s=src; bad=[a for a,_ in edits if src.count(a)!=1]
    if bad: print('NOT PLANTED',name,bad); missed+=1; continue
    for a,b in edits: s=s.replace(a,b)
    try:
        open(p,'w').write(s); r=subprocess.run(['cargo','test','-q',*L['TEST']],env=env,capture_output=True,text=True)
    finally: open(p,'w').write(src)
    o=r.stdout+r.stderr; f=sorted(set(re.findall(r'^    ([\w:]+)$',o,re.M)))
    say=('DID NOT COMPILE '+o[-500:]) if 'could not compile' in o else f or 'NOTHING NOTICED'
    missed+=(not f)!=(not edits); print(name,'->',say,flush=True)
print('to look at:',missed,'|',round(time.time()-t0),'s |','clean' if not subprocess.run(['git','diff','--quiet']).returncode else 'NOT CLEAN')
