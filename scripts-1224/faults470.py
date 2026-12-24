import subprocess,re
p='crates/measure/src/hits/turns.rs'; o=open(p).read()
F=[('steady counts for nothing','const STEADY: f64 = 0.25;','const STEADY: f64 = 9.0;'),
('same note never checked','const SAME: f64 = 0.7;','const SAME: f64 = 1.5;'),
('gap rule off','const OVER: f64 = 40.0;','const OVER: f64 = 4000.0;'),
('stop not needed','const STOPS: f64 = 0.7;','const STOPS: f64 = 1.1;'),
('place 12 ms late','        let frame = (begins * lows.step).saturating_sub(late);','        let frame = (begins * lows.step).saturating_sub(late) + 576;')]
try:
  for n,a,b in F:
    assert o.count(a)==1,n
    open(p,'w').write(o.replace(a,b))
    r=subprocess.run('cargo test --locked -p measure --test hits',shell=True,capture_output=True,text=True)
    t=r.stdout+r.stderr
    print(n,'->',sorted(set(re.findall(r'^test (\S+) \.\.\. FAILED',t,re.M))) or t[-300:],flush=True)
finally: open(p,'w').write(o)
