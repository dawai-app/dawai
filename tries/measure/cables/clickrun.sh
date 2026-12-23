#!/bin/bash
T=$(mktemp -d /work/keep/click-XXXX); tar -xzf /work/keep/r10/packed/dawai.tar.gz -C $T
taskset -c 0 python3 -I - $T <<'P'
import json,sys,math
from importlib.machinery import SourceFileLoader
from pathlib import Path
sys.dont_write_bytecode=True
sys.path.insert(0,'/work/dawai/tries/measure')
import traits as t
T=Path(sys.argv[1]); d=SourceFileLoader("d",str(T/"dawai-tools")).load_module()
d.start("new"); d.call("look","{}")
def edit(*steps):
    said,code=d.call("edit",json.dumps({"me":"Juniper","say":"to measure","steps":list(steps)}))
    if code: print("REFUSED",said)
    return not code
undo=lambda:d.call("undo",json.dumps({"me":"Juniper"}))
W=2*math.pi/48000
def band(x,f,high):
    c=math.cos(W*f);a=math.sin(W*f)/1.4142;n=1+a;k=(1+c)/2/n if high else (1-c)/2/n
    b0,b1,b2=(k,-2*k,k) if high else (k,2*k,k); a1,a2=-2*c/n,(1-a)/n; x1=x2=y1=y2=0.;o=[]
    for v in x:
        y=b0*v+b1*x1+b2*x2-a1*y1-a2*y2; x2=x1;x1=v;y2=y1;y1=y;o.append(y)
    return o
db=lambda v:20*math.log10(v+1e-9)
LEN=[.5,.53,.57,.61,.66,.71]; AT=[i*0.5 for i in range(6)]
notes="\n".join(f"{i//4+1}|{i%4+1} A3 {LEN[i]} v100" for i in range(6))
def sound(n,rel):
    d.ask({"do":"render","to":str(T/f"{n}.wav")}); l,_=t.sides(T/f"{n}.wav"); l=l[:48000*3+4800]
    hi=band(band(l,5000,True),5000,True); lo=band(band(l,80,False),80,False)
    pk=lambda x,a,b:max(abs(v) for v in x[max(0,int(a*48000)):int(b*48000)])
    mid=max(pk(hi,s+.08,s+L/2-.01) for s,L in zip(AT,LEN)); st=[db(pk(hi,s,s+.004)/mid) for s in AT]
    en=[db(pk(hi,s+L/2,s+L/2+rel+.012)/mid) for s,L in zip(AT,LEN)]
    last=[db(pk(hi,s+L/2+rel*.6,s+L/2+rel+.012)/mid) for s,L in zip(AT,LEN)]
    whole=pk(l,0,3); low=max(pk(lo,s+.1,s+L/2) for s,L in zip(AT,LEN))
    print(f"{n:22} above 5 kHz against the held note's own: start {min(st):+.0f} to {max(st):+.0f} dB, end {min(en):+.0f} to {max(en):+.0f}, last part of the end {min(last):+.0f} to {max(last):+.0f} | below 80 Hz {db(low):.0f} dB, peak {db(whole):.0f} dB")
edit({"add":"track","name":"Idea"},{"add":"node","is":"notes","name":"Box","to":"idea","inside":[{"is":"saw","name":"Saw","set":{"level":"-12 dB"}},{"is":"filter","name":"Filter","set":{"cutoff":"1 kHz"}}]},{"add":"clip","to":"idea","name":"One","at":"1|1","loop":"2 bars","for":"2 bars","notes":notes})
def both(n):
    sound(n+", release 20 ms",.02)
    if edit({"set":{"idea/box.release":"1 ms"}}): sound(n+", release 1 ms",.001); undo()
both("filter, no cable")
if edit({"add":"node","is":"saw","name":"Other","to":"idea/box","set":{"level":"0 dB"}},{"connect":"idea/other","to":"idea/filter.cutoff","by":"+24 st"},{"disconnect":"idea/other","from":"idea/filter"}): both("cutoff +24"); undo()
if edit({"set":{"idea/filter.on":"off"}}): both("saw, no cable")
if edit({"add":"node","is":"saw","name":"Other","to":"idea/box","set":{"level":"0 dB"}},{"connect":"idea/other","to":"idea/saw.level","by":"+12 dB"},{"disconnect":"idea/other","from":"idea/filter"}): both("level +12")
P
pkill -f "$T/.state/data"
