# Functions whose parameters one side changed, where the other side added a call: shapes.py <base> <a> <b>
import re,subprocess,sys
def git(*a): return subprocess.run(['git',*a],capture_output=True,text=True).stdout
base,a,b=sys.argv[1:]
def sigs(c):
    out={}
    files=[f for f in git('diff','--name-only',base,a if c in(base,a) else b,'--','crates').split('\n') if f.endswith('.rs')]
    return files
def of(c,f):
    s=git('show',f'{c}:{f}');d={}
    for m in re.finditer(r'\bfn (\w+)\s*(?:<[^(]*>)?\(([^{;]*?)[{;]',s,re.S): d.setdefault(m[1],set()).add(re.sub(r'\s+','',m[2]).replace(',)',')'))
    return d
for one,other in((a,b),(b,a)):
    ch={}
    for f in git('diff','--name-only',base,one,'--','crates').split('\n'):
        if not f.endswith('.rs'):continue
        x,y=of(base,f),of(one,f)
        for n in x:
            if n in y and x[n]!=y[n]: ch[n]=(f,x[n]-y[n],y[n]-x[n])
    added=[l for l in git('diff','-U0',base,other,'--','crates').split('\n') if l[:1]=='+' and l[:3]!='+++']
    print('== changed in',one[:8],'called in new lines of',other[:8])
    for n,(f,o,w) in sorted(ch.items()):
        hit=[l for l in added if re.search(r'\b'+n+r'\(',l) and 'fn '+n not in l]
        if hit: print(n,f,'\n   was',[t[:110] for t in o],'\n   now',[t[:110] for t in w],'\n  ',len(hit),hit[0][:140])
