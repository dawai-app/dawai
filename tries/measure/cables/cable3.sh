#!/bin/bash
T=$(mktemp -d /work/keep/cable-XXXX); tar -xzf /work/keep/r10/packed/dawai.tar.gz -C $T
taskset -c 0 python3 -I - $T <<'P'
import json,sys,math
from importlib.machinery import SourceFileLoader
from pathlib import Path
sys.dont_write_bytecode=True
sys.path.insert(0,'/work/dawai/tries/measure')
import traits as t
T=Path(sys.argv[1]); d=SourceFileLoader("d",str(T/"dawai-tools")).load_module()
print(d.start("new")[0]); d.call("look","{}")
def edit(*steps):
    said,code=d.call("edit",json.dumps({"me":"Juniper","say":"to measure","steps":list(steps)})); print("REFUSED "+said if code else said.split("\n",1)[1]); return not code
undo=lambda:d.call("undo",json.dumps({"me":"Juniper"}))
def sound(n):
    d.ask({"do":"render","to":str(T/f"{n}.wav")}); l,r=t.sides(T/f"{n}.wav"); size=32768; hz=48000/size
    p=t.spectrum(l[48000:48000+size],r[48000:48000+size],size); top=max(p)
    pk=[i for i in range(3,len(p)-3) if p[i]==max(p[i-3:i+4]) and p[i]>top*1e-4]
    lv=t.db(sum(v*v for v in l[48000:96000])/48000); first=sorted(pk,key=lambda i:-p[i])[:6]
    off=sum(p)-sum(sum(p[max(0,round(220*k/hz)-4):round(220*k/hz)+5]) for k in range(1,109))
    print(f"== {n}: loudness {lv:.1f} dB, {len(pk)} tones within 40 dB, strongest {pk and max(pk,key=lambda i:p[i])*hz:.0f} Hz, off A3's multiples {off/sum(p):.1%}; centre {sum(i*v for i,v in enumerate(p))/sum(p)*hz:.0f} Hz")
    print("   harmonics 1-12, dB of the whole sound's own level:"," ".join(f"{lv+t.db(sum(p[round(220*k/hz)-4:round(220*k/hz)+5])/sum(p)):.0f}" for k in range(1,13)))
base=[{"add":"track","name":"Idea"},{"add":"node","is":"notes","name":"Box","to":"idea","inside":[{"is":"saw","name":"Saw","set":{"level":"-12 dB"}}]},{"add":"clip","to":"idea","name":"One","at":"1|1","loop":"2 bars","for":"2 bars","notes":"1|1 A3 6 v100"}]
edit(*base); sound("plain")
if edit({"add":"node","is":"filter","name":"Filter","to":"idea/box","set":{"cutoff":"1 kHz"}}):
    sound("filter")
    if edit({"add":"node","is":"saw","name":"Other","to":"idea/box","set":{"level":"0 dB"}},{"connect":"idea/other","to":"idea/filter.cutoff","by":"+24 st"}):
        edit({"disconnect":"idea/other","from":"idea/filter"}); sound("cutoff-by-24")
        if edit({"set":{"idea/other.tune":"12 st"}}): sound("cutoff-by-24-octave-up"); undo()
        if edit({"disconnect":"idea/other","from":"idea/filter.cutoff"},{"connect":"idea/other","to":"idea/filter.cutoff","by":"-24 st"}): sound("cutoff-by-minus-24")
print(d.call("look",json.dumps({"me":"Juniper","at":["idea"]}))[0])
P
pkill -f "$T/.state/data"
