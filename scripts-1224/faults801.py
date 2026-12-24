# Three faults for #801, run in /work/cut. No limit on time from outside: it would leave the last one in the file.
import subprocess,re
A='crates/stage/src/asking.rs';G='crates/stage/src/landing.rs';C='crates/song/src/actions/clips.rs'
T='cargo test --locked -p stage && STAGE_SESSIONS=300 cargo test --locked --release -p stage --test sessions -- --ignored many_sessions'
F=[('the stage forgets what a cut cuts',A,'        self.landing.cuts(self.song.records(), &ask.cuts);\n',''),
('the second part of a second part needs nothing',G,'            on_it.extend(self.parts.get(clip).into_iter().flatten());\n',''),
('a bar cleared from the middle is not noted as a cut',C,'                    self.second_part(clip, bars.until, span.until)?;','                    self.piece(clip, bars.until, span.until, bars.until)?;')]
for n,p,a,b in F:
  o=open(p).read(); assert o.count(a)==1,(n,o.count(a))
  try:
    open(p,'w').write(o.replace(a,b))
    r=subprocess.run(T,shell=True,capture_output=True,text=True); t=r.stdout+r.stderr
    print(n,'->',sorted(set(re.findall(r'^test (\S+) .*FAILED',t,re.M))) or t[-400:],flush=True)
  finally: open(p,'w').write(o)
