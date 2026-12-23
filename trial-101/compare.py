import re,sys
def read(p):
    out={}
    for l in open(p):
        m=re.search(r'took +([\d.]+) s, used +([\d.]+) s, counts +([\d.]+) s +(\S+?),?( |$)',l)
        if m and '/' in m[4]: out[m[4].replace('checks/','',1)]=m.groups()[:3]
    return out
names=[a.split('=')[0] for a in sys.argv[1:]]; runs=[read(a.split('=')[1]) for a in sys.argv[1:]]
steps=[]
for r in runs: steps+= [s for s in r if s not in steps]
print('| Step |'+'|'.join(f' {n} clock / processor ' for n in names)+'|'); print('|---|'+'---|'*len(names))
for s in steps:
    if max(float(r[s][1]) for r in runs if s in r)>=1: print(f'| {s} |'+'|'.join(f' {r[s][0]} / {r[s][1]} ' if s in r else ' not reached ' for r in runs)+'|')
print('| **Counted in all** |'+'|'.join(f' **{sum(float(v[2]) for v in r.values()):.0f}** ' for r in runs)+'|')
