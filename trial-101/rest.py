#!/usr/bin/env python3
"""rest.py <pr>: after a full check that went over on time alone, runs the steps it didn't reach, as ./check does, and says
whether the exception of 23 December holds. It never merges."""
import os,re,resource,subprocess,sys,time
from pathlib import Path
os.chdir('/work/dawai'); pr=sys.argv[1]; out=Path(f'/work/logs/turn-{pr}.out').read_text(); end=Path(f'/work/logs/turn-{pr}.end').read_text()
rows=re.findall(r'^(passed|failed|too slow) +took +([\d.]+) s, used +([\d.]+) s, counts +([\d.]+) s +(checks/[\w./-]+)',out,re.M)
sys.exit("no steps found") if not rows else None
bad=[r for r in rows if r[0]!='passed']; last=out.strip().splitlines()[-1]
if bad or 'took over its limit' not in last: sys.exit(f"NO EXCEPTION: not on time alone: {bad} {last}")
head=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
if not end.startswith(head) or subprocess.check_output(['git','status','--short'],text=True): sys.exit("NO EXCEPTION: another commit, or changed files")
ran={r[4] for r in rows}; total=sum(float(r[3]) for r in rows); ok=True
allsteps=[str(p) for l in ('quick','full') for p in sorted(Path('checks',l).glob('*')) if p.is_file() and not p.name.startswith('.')]
os.environ.pop('CHANGED_FILES',None); os.environ['CARGO_INCREMENTAL']='0'
used=lambda:(lambda u:u.ru_utime+u.ru_stime)(resource.getrusage(resource.RUSAGE_CHILDREN))
print('load',Path('/proc/loadavg').read_text().strip())
for s in allsteps:
    if s in ran: continue
    c,p=time.monotonic(),used()
    r=subprocess.run(['./'+s],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,errors='replace')
    c,p=time.monotonic()-c,used()-p; n=min(c,p); total+=n; good=r.returncode==0; ok&=good
    print(f"{'passed' if good else 'failed':8} took {c:6.1f} s, used {p:6.1f} s, counts {n:6.1f} s  {s}",flush=True)
    if not good: print(r.stdout[-3000:])
print(f"{len(allsteps)} steps, counted in all {total:.1f} s of 150:", 'EXCEPTION HOLDS' if ok and total<=150 else 'NO EXCEPTION')
print('load',Path('/proc/loadavg').read_text().strip())
