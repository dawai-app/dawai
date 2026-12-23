"""Old way against new: passed and ignored for each program. Old from a log of plain cargo, new by running through checks/programs.py's own results."""
import re,sys
old={};name=None
for l in open(sys.argv[1]):
    if m:=re.match(r'\s+Running (?:unittests )?(\S+) \((\S+)\)',l): name=re.search(r'[/\\]([^/]+)-[0-9a-f]{16}\)?$',m[2])[0],m[1]
    elif m:=re.match(r'\s+Doc-tests (\S+)',l): name=('doc',m[1])
    elif m:=re.match(r'test result: ok\. (\d+) passed; 0 failed; (\d+) ignored',l): old[name]=(int(m[1]),int(m[2]))
print(len(old),'programs and docs before;',sum(a for a,_ in old.values()),'passed',sum(b for _,b in old.values()),'ignored')
for k,v in old.items(): print(k,v)
