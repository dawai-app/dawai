import subprocess,time,os
T0=time.time(); R='/work/heard/crates/engine/src/'
F=[('settings.rs','self.changed.movers |= !same_movers(&self.movers, &next.movers);',''),
('settings.rs','if next.same && self.held == next.held {','if next.same {'),
('voices.rs','voice.gone = ends.is_none() && !voice.apart;','voice.gone = false;'),
('voices.rs','voice.gone = ends.is_none() && !voice.apart;','voice.gone = ends.is_none();'),
('voices.rs','.max(note.least)',''),
('voices.rs','voice.gone &= ends <= at;',''),
('voices.rs','                voice.fade_from(at);\n            }\n        }\n    }\n\n    /// Does what','                (voice.cut, voice.rings) = (true, false);\n                voice.fade_from(at);\n            }\n        }\n    }\n\n    /// Does what'),
('score.rs','begins.ends = begins.ends.max(begins.written.least);',''),
('score.rs','long.min(latest(rate))','long'),
('score.rs','[before, from, written]','[before, before, before]'),
('score.rs','if turns.since >= turns.tick {','if true {'),
('place.rs','.then_some(highest).or(jumps)','.then_some(highest)'),
('place.rs','let since = asked.max(self.now.pass(at).start).min(at);','let since = asked.min(at);')]
def run():
    b=subprocess.run('timeout 60 cargo test -p engine --lib --test settings --test partway --test gone --test leaving --test changing --test random_loops --test random_changes --no-fail-fast',shell=True,cwd='/work/heard',capture_output=True,text=True)
    o=b.stdout+b.stderr
    bad=sorted({l.split()[1] for l in o.splitlines() if l.startswith('test ') and l.endswith('FAILED')})
    c=subprocess.run('timeout 60 cargo test -p engine --test random_loops --test random_changes --no-fail-fast -- --ignored in_full',shell=True,cwd='/work/heard',capture_output=True,text=True)
    full=' | in full: '+(', '.join(sorted({l.split()[1][:30] for l in (c.stdout+c.stderr).splitlines() if l.startswith('test ') and l.endswith('FAILED')})) or ('passes' if c.returncode==0 else '?'))
    return 'passes'+full if b.returncode==0 else (', '.join(bad) or 'BUILD? '+o[-300:])+full
print('nothing planted:',run(),flush=True)
for f,a,b in F:
    if time.time()-T0>240: print('out of time at',a); break
    p=R+f; s=open(p).read()
    if s.count(a)!=1: print('NOT FOUND',s.count(a),a[:50]); continue
    try: open('/work/planted','w').write(p); open(p,'w').write(s.replace(a,b)); print(f,a[:45].strip().replace('\n',' '),'=>',b[:35].strip(),':',run()[:330],flush=True)
    finally: open(p,'w').write(s); os.remove('/work/planted')
