# Names that one side took away, and that the join still uses: gone.py <base> <side> [<side> ...]
import re,subprocess,sys
def git(*a): return subprocess.run(['git',*a],capture_output=True,text=True).stdout
defs=re.compile(r'\b(?:fn|struct|enum|const|static|trait|type|mod|function|class|interface)\s+([A-Za-z_]\w*)|^\s*(?:pub(?:\([a-z]+\))?\s+)?([a-z_]\w*):\s*[A-Z&(\[]|^\s*([A-Z]\w+)(?:\(|\s*\{|,)')
base,*sides=sys.argv[1:]
for side in sides:
    minus,plus={},set()
    for l in git('diff','-U0',base,side,'--','crates','app').split('\n'):
        if l[:3] in('---','+++') or l[:1] not in '+-' : continue
        for m in defs.finditer(l[1:]):
            n=next(x for x in m.groups() if x)
            (minus.setdefault(n,l) if l[0]=='-' else plus.add(n))
    print('==',side[:8])
    for n in sorted(set(minus)-plus):
        if len(n)<4: continue
        used=[u for u in subprocess.run(['grep','-rnw',n,'crates','app','--include=*.rs','--include=*.ts','--include=*.tsx','--exclude-dir=node_modules','--exclude-dir=target'],capture_output=True,text=True).stdout.split('\n') if u]
        if used: print(n,len(used),'|',minus[n].strip()[:90],'|',used[0][:130])
