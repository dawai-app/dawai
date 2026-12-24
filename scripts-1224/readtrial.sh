cd /work/try607; gh run view $1 --json conclusion,startedAt,updatedAt
gh run view $1 --log 2>/dev/null | grep -a "Run bash trial" | sed -E 's/^[^\t]*\t[^\t]*\t[^ ]*Z ?//' > /work/trial.txt
python3 - <<'P'
import base64
o=[]
for l in open('/work/trial.txt',errors='replace'):
    if l.startswith('PICTURE '):
        _,n,d=l.split(' ',2); open(f'/work/pic-{n}.jpg','wb').write(base64.b64decode(d)); o.append(f'PICTURE {n}\n')
    else: o.append(l)
open('/work/trial2.txt','w').writelines(o)
P
wc -l /work/trial2.txt
