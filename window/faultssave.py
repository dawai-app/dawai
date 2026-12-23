"""Planted faults for the owner's window, each in its own copy. `u`: without a browser. `b`: with one, one at a time."""
import subprocess,shutil,os,re,sys
from concurrent.futures import ThreadPoolExecutor
A='/work/dawai/app'
U=[('no fault','link/socket.ts','let socket','let socket'),
('before is the new one','link/dawai.ts','before: this.#known.saving ?? this.#known.before, ',''),
('anything said is a reason','link/socket.ts','typeof wrong === "string" && wrong ?','wrong ?'),
('an empty reason','link/socket.ts','typeof wrong === "string" && wrong ?','typeof wrong === "string" ?'),
('first song always','link/socket.ts','first: first_song === true','first: true'),
('an address is a reason','link/socket.ts','  if (answer.ok) return;\n',''),
('not JSON breaks it','link/socket.ts','.catch(() => ({})) ?? {}',' ?? {}'),
('a save overtakes','link/dawai.ts','if (is === "save") {','if (false) {'),
('a save goes first after a break','link/dawai.ts','} else if (!p.mine) this.#put','} else if (!p.mine && !before.length) this.#put'),
('a save holds up an undo','link/dawai.ts','before.some((o) => o.steps || o.mine)','before.length'),
]
B=[
('saved before the answer','link/saving.ts','what = await dawai.ask("save", {});','what = { is: "done" } as Outcome; void dawai.ask("save", {});','pretend'),
('the second press is dropped','link/saving.ts','{ again.current = true; return; }','return;','pretend'),
('asks only once ever','link/saving.ts','      waiting.current = false;\n','','pretend'),
('a failure is not said','link/saving.ts','if (!waiting.current && saving?.saving === "failing") say','if (!waiting.current && saving?.saving === "failing" && !state) say','pretend'),
('a failure stays when saving works','link/saving.ts','if (!failing) return unsay("not saved");','if (!failing) return;','pretend'),
('not red','views/frame.tsx','(failing ? " failed" : "")','""','pretend'),
('Cmd S opens no panel','link/saving.ts','ask((n) => n + 1);\n      } else','ask((n) => n);\n      } else','pretend'),
('refused without a word','link/saving.ts','else say({ id: "save", text: `Not saved yet. ${reason','else say({ id: "save", text: `${reason','pretend'),
('a break after Cmd S is not said','link/saving.ts','else if (waiting.current && state !== "on") say','else if (false) say','pretend'),
('Cmd S while away does nothing','link/saving.ts','else if (what.is !== "refused") say','else if (what.is !== "refused") void','pretend'),
('restarted goes by the new one','link/saving.ts','savedAs(known.before)','savedAs(known.saving)','pretend'),
('said again beside the message','link/saving.ts','HERE.includes(state) && saving?.saving','saving?.saving','pretend'),
('First song is always there','link/live.tsx','stuck.first ? onFirst : undefined','onFirst','pretend'),
('First song is never there','link/live.tsx','stuck.first ? onFirst : undefined','undefined','pretend'),
('First song is not asked for','window/main.tsx','fetch("/first-song", { method: "POST", signal: AbortSignal.timeout(10_000) })','Promise.resolve()','window'),
('why it stopped is not shown later','window/main.tsx','if (JSON.stringify(now) !== JSON.stringify(stuck)) show(now);','if (stuck && !now) show(now);','window'),
('stuck for good','window/main.tsx','if (JSON.stringify(now) !== JSON.stringify(stuck)) show(now);','if (now) show(now);','window'),
('the message stays beside the panel','views/frame.tsx','=== "open") onOpen?.()','=== "open") return','pretend'),
('the keyboard is lost with it','views/frame.tsx','if (document.activeElement?.closest(".notice")) button.focus();','','pretend'),
('a done save leaves the message','link/saving.ts','        unsay("not saved");\n        say({ id: "save", text: "Saved.','        say({ id: "save", text: "Saved.','pretend'),
('an older answer counts','window/main.tsx','if (asked !== begun) throw','if (false) throw','window'),
('it asks again before it is heard','window/main.tsx','  await beginning;\n','','window'),
('pressed twice','window/main.tsx','  if (beginning) return;\n','','window'),
('the last changes are not said','link/saving.ts','saved, except perhaps your last changes.','saved.','pretend'),
('stopped after a fault sounds sure','views/frame.tsx','fault ? MAYBE :','','pretend'),
('what an earlier dawai said counts','link/dawai.ts','this.#tell({ saving: undefined });','','pretend'),
('nothing said is not saved','link/saving.ts','!s ? "unsaid"','!s ? "never"','pretend'),
('the level is above its cable','views/views.css','.out { display: grid;','.out {','pretend'),
]
P=["asks once","before the first is answered","asks once","fails by itself","fails by itself","fails by itself","fails by itself","slow disk","breaks after Cmd S","breaks after Cmd S","while saving failed","while saving failed","couldn't start","couldn't start","last song can't","then can't start","then can't start","panel opens","panel opens","slow disk","asked for once","asked for once","asked for once","while saving worked","after a fault","another version of dawai: nothing","another version of dawai: nothing","in line with"]
def copy(root,f,x,y,t=None):
    app=root+'/app'; os.makedirs(app)
    subprocess.run(f'cd {A} && cp -r $(ls -A | grep -v -e node_modules -e dist) {app}/ && ln -s {A}/node_modules {app}/node_modules && mkdir -p {root}/crates/kit {root}/crates/time && cp -r ../crates/link {root}/crates/ && cp ../crates/kit/units.json {root}/crates/kit/ && cp ../crates/time/examples.json {root}/crates/time/ && cp -r ../plan {root}/',shell=True,check=True)
    g=app+'/gallery/open.ts'; o=open(g).read(); open(g,'w').write(o.replace('30_000','5_000'))
    s=open(f'{app}/{f}').read()
    if x not in s: return None
    open(f'{app}/{f}','w').write(s.replace(x,y,1)); return app
def run(k,i,name,f,x,y,files):
    app=copy(f'/tmp/fwin/{k}{i}',f,x,y)
    if not app: return f'NOT FOUND  {name}'
    try: o=subprocess.run(['node','--test','--test-reporter=tap',*(['--test-name-pattern='+P[i]] if k=='b' else []),*files],cwd=app,capture_output=True,text=True,timeout=90).stdout
    except subprocess.TimeoutExpired: return f'TOO LONG   {name}'
    bad=[b for b in re.findall(r'^ *not ok \d+ - (.*)',o,re.M) if not b.endswith('.ts')]; n=re.search(r'# pass (\d+)',o)
    return f'{"noticed   " if bad else "NOTHING   "} {name}: {n and n[1]} pass; {"; ".join(b[:80] for b in bad[:3])}'
k=sys.argv[1]; only=[int(x) for x in sys.argv[2:]]
shutil.rmtree('/tmp/fwin',ignore_errors=True)
todo=[(i,a) for i,a in enumerate(U if k=='u' else B) if not only or i in only]
with ThreadPoolExecutor(4 if k=='u' else 1) as e:
    for r in e.map(lambda t: run(k,t[0],*t[1][:4],['link/socket.test.ts','link/dawai.test.ts'] if k=='u' else [f'gallery/{t[1][4]}.test.ts']),todo): print(r,flush=True)
shutil.rmtree('/tmp/fwin')
