import json,re,collections,datetime as d,glob
rows=[json.loads(l) for f in glob.glob('/home/agent/.claude/projects/-work/*.jsonl') for l in open(f)]
def t(r): return d.datetime.fromisoformat(r['timestamp'].replace('Z','+00:00'))
use={};done=[];seen=set();ev=[]
for r in rows:
    if 'timestamp' not in r or r.get('isSidechain') or r.get('uuid') in seen: continue
    seen.add(r.get('uuid'))
    m=r.get('message') or {}; c=m.get('content')
    ev.append((t(r),r['type'],c))
    if isinstance(c,list):
        for x in c:
            if x.get('type')=='tool_use': use[x['id']]=(t(r),x)
            if x.get('type')=='tool_result' and x['tool_use_id'] in use:
                a,u=use[x['tool_use_id']]; done.append((a,t(r),u))
def kind(u):
    s=u['input'].get('command','') if u['name']=='Bash' else ''
    if re.search(r'\./check',s): return './check'
    if re.search(r'plant\w*\.py',s): return 'planted faults (compile+test)'
    if re.search(r'cargo (test|build|run|check|clippy)',s): return 'cargo'
    return 'other tools'
spans=collections.defaultdict(list)
for a,b,u in done: spans[kind(u)].append((a,b))
def union(s):
    tot=0;end=None
    for a,b in sorted(s):
        if end is None or a>end: tot+=(b-a).total_seconds();end=b
        elif b>end: tot+=(b-end).total_seconds();end=b
    return tot
for k,s in spans.items(): print(f'{k:32} calls {len(s):4}  {union(s)/60:6.1f} min')
allt=[s for v in spans.values() for s in v]
ev.sort(key=lambda e:e[0]); print('whole life', round((ev[-1][0]-ev[0][0]).total_seconds()/60,1),'min; in tools',round(union(allt)/60,1))
# idle: time from an assistant's last record to the next prompt that isn't a tool result
idle=0;gaps=[]
for p,q in zip(ev,ev[1:]):
    g=(q[0]-p[0]).total_seconds()
    tr=isinstance(q[2],list) and any(x.get('type')=='tool_result' for x in q[2])
    if q[1]=='user' and not tr and g>5: idle+=g;gaps.append((round(g/60,1),p[0].strftime('%H:%M')))
print('waiting between turns',round(idle/60,1),'min in',len(gaps),'gaps; longest',sorted(gaps)[-8:])
long=sorted(((b-a).total_seconds(),kind(u),u['input'].get('command','')[:90].replace('\n',' ')) for a,b,u in done)[-12:]
for x in long[::-1]: print(x)
