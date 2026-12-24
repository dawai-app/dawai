import subprocess,re,time
F=[("a try stays in the song",'crates/song/src/song.rs',"        let then = self.records.clone();\n        self.records.put_back(facts);\n        Ok(Some(then))","        let then = self.records.clone();\n        drop(facts);\n        Ok(Some(then))","-p dawai --test hear"),
("a line gets another thing's name",'crates/tools/src/about.rs',"        if lines.iter().filter(is_same).count() != same.len() {\n            return None;\n        }\n        let one = same[lines[..n].iter().filter(is_same).count()];","        let one = same.get(lines[..n].iter().filter(is_same).count())?;","-p tools --lib -p dawai --test edits"),
("a box is blamed for a note another one plays",'crates/tools/src/hear/boxes.rs',"        if pitches.iter().any(plays) {","        if pitches.iter().all(plays) {","-p tools --lib")]
b=time.time()
for n,p,a,c,t in F:
    if time.time()-b>150: print('NOT TRIED',n); continue
    s=open(p).read()
    if s.count(a)!=1: print('NOT PLANTED',s.count(a),n); continue
    try:
        open(p,'w').write(s.replace(a,c))
        r=subprocess.run('CARGO_BUILD_JOBS=3 cargo test --locked --no-fail-fast '+t,shell=True,capture_output=True,text=True)
    finally: open(p,'w').write(s)
    f=re.findall(r'^test (\S+) \.\.\. FAILED',r.stdout,re.M)
    print('noticed' if f else 'PASSED' if not r.returncode else 'ERROR',n,':',', '.join(f),'' if f else '\n'.join(re.findall(r'^error.*\n.*\n.*\n.*',r.stderr,re.M)[:3]),flush=True)
