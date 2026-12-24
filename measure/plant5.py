# The five faults for #567 and #568 together, in /work/ahead. Look at git diff afterwards. Not under `timeout`.
import subprocess,time,re
T0=time.time(); W='/work/ahead/'; E=W+'crates/engine/src/'
ENG='-p engine --test moved_by_hand --test changing --test gone --test random_settings --test patches --test switches --test new_tempos'
F=[('#458 a turned knob passes through choices',W+'crates/kit/src/slide.rs','if !self.setting.slides() && !self.setting.fades() {\n            return;\n        }\n        let left','if false {\n            return;\n        }\n        let left',ENG),
('#451 other cables on a setting are not noticed',E+'settings.rs','self.changed.movers |= !same_movers(&self.movers, &next.movers);','',ENG),
('#97 a new note on a late slower tempo is left out',E+'place.rs','        self.unbroken = first;\n','        let first = Ticks(pass.ticks.0.0 + pass.running);\n        self.unbroken = first;\n',ENG),
('#97 a late tempo plays ticks twice',W+'crates/time/src/course.rs','if here.next.0 + here.running >= heard.0 {','if true {',ENG+' -p time --test courses'),
('#97 a pause leaves the clock ahead',W+'crates/dawai/src/open_song.rs','            self.stage.was_heard_to(next);\n','',"-p dawai --lib --test plays --test speakers")]
def run(what):
    r=subprocess.run('timeout 400 cargo test --no-fail-fast '+what,shell=True,cwd=W,capture_output=True,text=True)
    if 'could not compile' in r.stderr: return 'DOES NOT BUILD '+r.stderr[-600:]
    bad=re.findall(r'^test (\S+) \.\.\. FAILED',r.stdout,re.M)
    return ', '.join(bad) or ('NOT NOTICED' if r.returncode==0 else 'ENDED '+str(r.returncode))
for name,p,a,b,what in F:
    if time.time()-T0>1200: print('out of time'); break
    s=open(p).read()
    if s.count(a)!=1: print('NOT FOUND',s.count(a),name); continue
    try: open(p,'w').write(s.replace(a,b)); print(name,':',run(what),flush=True)
    finally: open(p,'w').write(s)
