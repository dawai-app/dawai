"""Separate ticks, and how evenly they come: ticks.py <sound.wav>. The two stretches of time it looks at are those of the eighth request."""
import sys; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); sys.dont_write_bytecode=True
from traits import *
l,r=sides(sys.argv[1]); e=loudness(l,r,1); mx=max(e)
for dip,near in ((10,8),(10,15),(15,8)):
    # a top is the loudest within `near` ms on both sides; ticks are apart when it dips by `dip` between them
    tops=[i for i in range(near,len(e)-near) if e[i]==max(e[i-near:i+near+1]) and e[i]>mx-30]
    ok=[(a,b-a) for a,b in zip(tops,tops[1:]) if b-a<=200 and min(e[a:b])<min(e[a],e[b])-dip]
    for s,n in ((0,3700),(3900,7000)):
        g=[x for a,x in ok if s<=a<n]
        q=sorted(g); print(f"dip {dip} near {near}: {s/1000}-{n/1000}s {len(g)} gaps, {sum(g)/1000:.2f} s, shortest {q[0]} longest {q[-1]} tenth {q[len(q)//10]} nine tenths {q[len(q)*9//10]}")
quiet=[i for i in range(0,len(e)-10,10) if max(e[i:i+10])<mx-25]
runs=[];s=p=None
for i in quiet:
    if p is None or i-p>10:
        if s is not None: runs.append((s/1000,(p+10)/1000))
        s=i
    p=i
runs.append((s/1000,(p+10)/1000)); print("quiet for 0.1 s or more:",[x for x in runs if x[1]-x[0]>=.1])
