"""Plants one fault at a time in /work/join, runs the tests it should break, and puts the file back. Not under `timeout`."""
import subprocess, re
R='./'
F=[
 ('swap before it is saved','crates/tools/src/project.rs','Saved::NotYet => return Went::NotYet(other),','Saved::NotYet => {}'),
]
T=[['cargo','test','-q','-p','tools','--lib'],['cargo','test','-q','-p','dawai','--test','together']]
def run():
    bad=[]
    for t in T:
        try: p=subprocess.run(t,cwd=R,capture_output=True,text=True,timeout=400)
        except subprocess.TimeoutExpired: bad.append('HUNG '+t[4]); continue
        o=p.stdout+p.stderr
        f=re.findall(r'^    (\S+::\S+|\w+)$',o,re.M)
        if 'could not compile' in o: bad.append('DID NOT COMPILE: '+(re.search(r'^error.*',o,re.M) or [''])[0])
        elif p.returncode: bad+=sorted(set(f)) or ['failed']
    return bad
if __name__=='__main__':
    import sys
    for n,f,a,b in F:
        assert open(R+f).read().count(a)==1,(n,open(R+f).read().count(a))
    if 'fits' in sys.argv: print('all fit'); raise SystemExit
    was=run(); print('without a fault:',was or 'all pass',flush=True); missed=['without a fault'] if was else []
    for n,f,a,b in F:
        s=open(R+f).read()
        try:
            open(R+f,'w').write(s.replace(a,b)); bad=run(); print(n,'->',bad or 'NOT NOTICED',flush=True)
            if not bad or any(b.startswith('DID NOT') for b in bad): missed.append(n)
        finally: open(R+f,'w').write(s)
    print('FAILED:' if missed else 'PASSED: every fault was noticed',*missed); raise SystemExit(bool(missed))
