import json,re,glob,collections
O='/work/measured/'
for f in sorted(glob.glob(O+'timings-*.html')):
    u=json.loads(re.search(r'UNIT_DATA = (\[.*?\]);\n',open(f).read(),re.S)[1])
    ours=set(re.findall(r'(?m)^name = "(.*)"','\n'.join(open(p).read() for p in glob.glob('/work/m1/crates/*/Cargo.toml'))))
    s=collections.Counter(); 
    for x in u: s['ours' if x['name'] in ours else 'outside']+=x['duration']
    ext=[x for x in u if x['name'] not in ours]
    print(f, {k:round(v,1) for k,v in s.items()},'unit seconds; last outside one done at',round(max(x['start']+x['duration'] for x in ext),1),'of',round(max(x['start']+x['duration'] for x in u),1))
    print('  slowest:',[(x['name'],x.get('target','').strip(),round(x['duration'],1)) for x in sorted(u,key=lambda x:-x['duration'])[:12]])
for f in sorted(glob.glob(O+'links-*.jsonl')):
    r=[json.loads(l) for l in open(f)]
    for w in ('ld','lld'):
        v=[x for x in r if x['way']==w]
        if v: print(f.split('/')[-1],w,len(v),'links, clock',round(sum(x['s'] for x in v),1),'processor',round(sum(x['cpu'] for x in v),1),'longest',round(max(x['s'] for x in v),2))
