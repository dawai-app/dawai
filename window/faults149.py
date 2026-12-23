"""Plants a fault at a time for #149 in /work/s and says which test noticed. In a clean copy. Its own limit; always puts the files back. first last: only those."""
import os,re,subprocess,sys,time
os.chdir('/work/s')
F,N,T='crates/song/src/few.rs','crates/song/src/nodes.rs','crates/translator/src/nodes.rs'
A=[(None,'',''),
(F,'self.values[k].line || !near(k)','!near(k)'),
(F,'(a - b).abs() <= self.within','(a - b).abs() <= self.within * 2.0'),
(F,'if values[i].line {','if true {'),
(F,'self.ys[k].filter(|_| self.values[k - 1].line)','self.ys[k]'),
(F,'} else if least > most {\n                break;','} else if least > most {\n                continue;'),
(F,'(goal - self.room).max(self.lowest)','(goal - self.room)'),
(F,'(goal + self.room).min(self.highest)','(goal + self.room)'),
(F,'best.filter(|(k, to)| self.fits(i, from, *k, to))','best'),
(F,'} else if k < last {','} else {'),
(F,'*x = rounded(*x);','let _ = &x;'),
(F,'before.at >= value.at','before.at > value.at'),
(F,'while value(long - 1) != now {','if value(long - 1) != now {'),
(F,'at: Ticks(from.at.0 + tick),','at: Ticks(from.at.0 + tick - 1),'),
(F,'|| self.scale == Scale::Never','|| false'),
(F,'if self == Scale::ByTimes { x.log2() } else { x }','x'),
(F,'Value::Number(rounded(along(*a, *b)))','Value::Number(along(*a, *b))'),
(F,'.round() as i64','.floor() as i64'),
(F,'if part >= 1.0 {','if part > 1.0 {'),
(N,'*low > 0.0,','*low >= 0.0,'),
(T,'Moves::BySemitones | Moves::ByTimes => Scale::ByTimes','Moves::BySemitones | Moves::ByTimes => Scale::Evenly'),
(T,'Moves::Never => Scale::Never','Moves::Never => Scale::Evenly'),
]
if '--fits' in sys.argv:
    for f,a,b in A[1:]:
        n=open(f).read().count(a)
        if n!=1: print(n,a)
    sys.exit(print(len(A)-1,'faults'))
if subprocess.run(['git','diff','--quiet']).returncode: sys.exit('changes here')
env=dict(os.environ,CARGO_BUILD_JOBS='3'); began=time.time()
first,last=(int(sys.argv[1]),int(sys.argv[2])) if len(sys.argv)>2 else (1,len(A)-1)
tests='cargo test --no-fail-fast -p song --lib -- few nodes; cargo test --no-fail-fast -p translator --test values'
for f,a,b in A[:1]+A[first:last+1]:
    if time.time()-began>1700: sys.exit('out of time, the rest not tried')
    s=open(f).read() if f else ''
    if f and s.count(a)!=1: print('NOT PLANTED',s.count(a),a[:60]); continue
    try:
        if f: open(f,'w').write(s.replace(a,b))
        o=subprocess.run(tests,shell=True,capture_output=True,text=True,env=env); o=o.stdout+o.stderr
        bad=re.findall(r'^test (\S+) \.\.\. FAILED',o,re.M); err='could not compile' in o
        print('DOES NOT COMPILE' if err else 'noticed' if bad else 'NOTHING','|',a[:60].strip() or 'no fault','|',bad[:3],flush=True)
    finally:
        if f: open(f,'w').write(s)
print('clean' if not subprocess.run(['git','diff','--quiet']).returncode else 'NOT CLEAN')
