"""#395: a few ways side by side, on the working tree. Puts it back. Own limit, no `timeout`."""
import os,re,subprocess,time
os.chdir('/work/dawai'); P,T,X='crates/measure/src/hits.rs','crates/measure/tests/hits.rs','crates/measure/examples/zz_table.rs'
env={**os.environ,'CARGO_BUILD_JOBS':'3','CARGO_INCREMENTAL':'0'}; src,tst=open(P).read(),open(T).read()
zz=subprocess.run(['git','show','origin/aaw/reviewer-95-c66c:trial-395/zz_hits.rs'],capture_output=True,text=True,check=True).stdout
NOSOON=("        begins.extend(begins_near(rate, sound, soon, loudest));\n","        let _ = soon;\n")
back=lambda n:("end.saturating_sub(60)",f"end.saturating_sub({n})")
BACKLOOK=("        begins.push(begin);\n","        begins.push(begin);\n        let ago = frame_of(piece.saturating_sub(LATEST), rate)..frame_of(piece.saturating_sub(SOONEST), rate);\n        begins.extend(begins_near(rate, sound, ago, loudest));\n")
V=[("growth in its own look, and a louder one soon after",[]),("growth in its own look only",[NOSOON]),("growth only, and a look 28 to 4 ms back",[NOSOON,BACKLOOK]),("the first, looking 34 ms back",[back(68)]),("the first, looking 38 ms back",[back(76)]),("growth only, looking 38 ms back",[NOSOON,back(76)])]
t0=time.time()
try:
  open(T,'w').write(tst+zz); open(X,'w').write(open('/work/try/table395.rs').read())
  for name,edits in V:
    if time.time()-t0>600: print('out of time'); break
    s=src
    for a,b in edits: assert s.count(a)==1,(name,a); s=s.replace(a,b)
    open(P,'w').write(s); print('=====',name,flush=True)
    r=subprocess.run(['cargo','test','-p','measure','--test','hits','--','--nocapture'],env=env,capture_output=True,text=True); o=r.stdout+r.stderr
    if 'could not compile' in o: print(o[-3000:]); break
    z=re.findall(r'^.*?(chord [\d.]+, hat .*)$',o,re.M); print(len(z),'of 252 wrong:',z[:12])
    print('failed:',re.findall(r'^    (\w+)$',o,re.M)); print('\n'.join(l for l in o.splitlines() if ('apart from' in l or 'ms ahead, chord' in l or l.startswith(('170:','180:'))))[:900],flush=True)
    r=subprocess.run(['cargo','run','-q','--release','-p','measure','--example','zz_table','--','/work/try/first-song.wav'],env=env,capture_output=True,text=True); print(r.stdout+r.stderr[-1500:],flush=True)
finally: open(P,'w').write(src); open(T,'w').write(tst); os.path.exists(X) and os.remove(X)
print('took',round(time.time()-t0),'s')
