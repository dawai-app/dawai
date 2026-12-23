"""#438's planted faults in Rust, about who gets the key. In place, one at a time, each put back at once. Never under `timeout`."""
import subprocess,re,sys,time
R='/work/dawai/'; T0=time.time()
F=[
('the address prints itself','crates/link/src/lib.rs','f.write_str("Address(not shown)")','f.write_str(&self.address)',['-p','link','--test','windows','the_address']),
('offered while agents can only look','crates/link/src/windows.rs','if dawai.agents_can_edit() {','if true {',['-p','link','--test','windows','the_address']),
('never offered','crates/link/src/windows.rs','if dawai.agents_can_edit() {','if false {',['-p','link','--test','windows','the_address']),
('the key goes to running.json','crates/dawai/src/main.rs','    folder.says(&in_folder.to_string())?;','    in_folder["key"] = std::fs::read_to_string(asked.data.join(agents::KEY)).unwrap_or_default().trim().into();\n    folder.says(&in_folder.to_string())?;',['-p','dawai','--test','agents']),
('nobody hears that the key is new','crates/dawai/src/agents.rs','                is_new = true;\n','                is_new = false;\n',['-p','dawai','--test','agents']),
]
if subprocess.run(['git','diff','--quiet'],cwd=R).returncode: sys.exit('not clean')
for name,f,a,b,what in F:
    if time.time()-T0>400: sys.exit('out of time')
    s=open(R+f).read()
    if s.count(a)!=1: print('NOT FOUND ',name); continue
    if '--plan' in sys.argv: print('found     ',name); continue
    try:
        open(R+f,'w').write(s.replace(a,b))
        r=subprocess.run(['cargo','test',*what],cwd=R,capture_output=True,text=True); o=r.stdout+r.stderr
        bad=re.findall(r'^test (\S+) \.\.\. FAILED',o,re.M)
        print('noticed   ' if bad else 'NOT BUILT ' if 'could not compile' in o else 'NOTHING   ',name,bad[:3],'' if bad else [l for l in o.splitlines() if l.startswith('error')][:2],flush=True)
    finally: open(R+f,'w').write(s)
print('clean' if not subprocess.run(['git','diff','--quiet'],cwd=R).returncode else 'NOT CLEAN')
