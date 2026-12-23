import sys; part=sys.argv.pop(2) if len(sys.argv)>2 else ""
import runpy, json, threading, time
src=open('/work/t408/trial.py').read().split('for part in sys.argv')[0]; exec(src)
d=D(home()); d.look(); stop=[]; bad=[0]; n=[0]
def reads():
    while not stop:
        n[0]+=1
        try: json.load(open(f"{d.data}/agents.json"))
        except (OSError,ValueError): bad[0]+=1
t=threading.Thread(target=reads); t.start()
a=[threading.Thread(target=lambda:[d.look() for _ in range(40)]) for _ in range(6)]; [x.start() for x in a]; [x.join() for x in a]; stop.append(1); t.join(); d.kill()
print(sys.argv[1],"read",n[0],"times, missing or half:",bad[0])
