# Five faults for #309. No limit on time from outside: it would leave the last one in the file.
import subprocess,re
S='crates/song/src/song.rs';R='crates/song/src/records.rs';A='crates/song/src/actions/mod.rs';L='crates/stage/src/asking.rs'
F=[('only the last edit is taken back',S,'let (all, history, mut undoes) = (all.to_vec(), &self.history, vec![]);','let (all, history, mut undoes) = (all[all.len() - 1..].to_vec(), &self.history, vec![]);','song'),
('what was taken back is not put back after a refusal',S,'                self.records.put_back(back);\n                return Err(refusal);','                return Err(refusal);','song'),
('a draft does not put back what it took back',A,'        self.song.records_mut().put_back(back);\n','        let _ = back;\n','song'),
('what is as it was counts as changed',R,'was == now);','was == now && was.is_none());','song'),
('the stage never starts again',L,'Some(group) if ask.again','Some(group) if ask.again && group.is_empty()','stage')]
for n,p,a,b,c in [f for f in F if f[0] in ('only the last edit is taken back','a draft does not put back what it took back')]:
  o=open(p).read(); assert o.count(a)==1,(n,o.count(a))
  try:
    open(p,'w').write(o.replace(a,b))
    r=subprocess.run(f'cargo test --locked -p {c} --test again --test sessions',shell=True,capture_output=True,text=True); t=r.stdout+r.stderr
    print(n,'->',sorted(set(re.findall(r'^test (\S+) .*FAILED',t,re.M))) or t[-400:],flush=True)
  finally: open(p,'w').write(o)
