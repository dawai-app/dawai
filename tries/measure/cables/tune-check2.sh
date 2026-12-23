#!/bin/bash
# One dawai, one processor: a held note of a saw, alone, bent by an envelope up and down, and bent by another saw.
T=$(mktemp -d /work/keep/tune-XXXX); echo $T; tar -xzf /work/keep/r10/packed/dawai.tar.gz -C $T; cd $T
taskset -c 0 python3 -I - $T <<'P'
import json,sys
from importlib.machinery import SourceFileLoader
from pathlib import Path
sys.dont_write_bytecode=True
T=Path(sys.argv[1]); d=SourceFileLoader("d",str(T/"dawai-tools")).load_module()
print(d.start("new")[0]); d.call("look","{}")
def edit(*steps):
    said,code=d.call("edit",json.dumps({"me":"Juniper","say":"to measure","steps":list(steps)})); print(code,said); return code
def sound(n): print(n,json.loads(d.ask({"do":"render","to":str(T/f"{n}.wav")})).get("ok"))
edit({"add":"track","name":"Idea"},{"add":"node","is":"notes","name":"Box","to":"idea","inside":[{"is":"saw","name":"Saw","set":{"level":"-12 dB"}},{"is":"envelope","name":"Envelope"}]},{"add":"clip","to":"idea","name":"One","at":"1|1","loop":"2 bars","for":"2 bars","notes":"1|1 A3 6 v100"})
sound("plain")
print(d.call("look",json.dumps({"me":"Juniper","at":["idea"]}))[0])
for n,by in (("up","+12 st"),("down","-12 st")):
    if not edit({"connect":"idea/envelope","to":"idea/saw.tune","by":by}): sound(n); d.call("undo",json.dumps({"me":"Juniper"}))
edit({"add":"node","is":"saw","name":"Other","to":"idea/box","set":{"level":"0 dB"}})
edit({"connect":"idea/other","to":"idea/saw.tune","by":"+2 st"})
edit({"disconnect":"idea/other","from":"idea/box"})
sound("fm-2")
for n,step in (("fm-12",{"connect":"idea/other","to":"idea/saw.tune","by":"+12 st"}),("fm-2-seventh",{"set":{"idea/other.tune":"7.3 st"}})):
    if not edit(step): sound(n); d.call("undo",json.dumps({"me":"Juniper"}))
P
pkill -f "$T/.state/data"; ls $T/*.wav
