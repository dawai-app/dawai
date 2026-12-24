import subprocess,re,time
F=[("the slow part is done on the song's thread",'crates/dawai/src/agents.rs',"        self.works()?.ask(job);\n","        self.works()?; job();\n","-p dawai --test edits slices"),
("the first run leaves its first steps in the song",'crates/tools/src/edit.rs',"            let waits = hits::look_for(","            let part = in_song(call, |song| { let mut m = Making::new(song, &found); let _ = step::step(&mut m, &steps[0]); m.draft.steps().to_vec() });\n            let _ = call.dawai.edit(part, ask.clone());\n            let waits = hits::look_for(","-p tools --lib"),
("an agent that's gone still changes the song",'crates/tools/src/slow.rs',"            goes_on()?;\n","            let _ = goes_on;\n","-p tools --lib")]
b=time.time()
for n,p,a,c,t in F:
    if "thread" not in n: print('NOT TRIED',n); continue
    s=open(p).read()
    if s.count(a)!=1: print('NOT PLANTED',s.count(a),n); continue
    try:
        open(p,'w').write(s.replace(a,c))
        r=subprocess.run('CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 cargo test --locked --no-fail-fast '+t,shell=True,capture_output=True,text=True)
    finally: open(p,'w').write(s)
    f=re.findall(r'^test (\S+) \.\.\. FAILED',r.stdout,re.M)
    print('noticed' if f else 'PASSED' if not r.returncode else 'ERROR',n,':',', '.join(f),'' if f else '\n'.join(re.findall(r'^error.*\n.*\n.*\n.*',r.stderr,re.M)[:3]),flush=True)
