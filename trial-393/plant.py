import subprocess,os,sys,glob
R='/work/dawai/crates/engine/'
F=[('player/changes.rs','if again {\n                setting.look_again();','if false {\n                setting.look_again();'),
('settings.rs','self.changed.movers |= !same_movers(&self.movers, &next.movers);',''),
('settings.rs','if next.same && self.held == next.held {','if next.same {'),
('settings.rs','start.0 += 1;\n        } else if let Some(went','start.0 += 0;\n        } else if let Some(went'),
('player/changes.rs','                out.go_on_from(old);',''),
('gate.rs','(self.from, self.to) = (was.from, was.to);','(self.from, self.to) = (was.to, 0.5);'),
('joined.rs','lines[i].wait == line.wait && ',''),
('place.rs','let since = asked.max(self.now.pass(at).start).min(at);','let since = asked.min(at);'),
('player/changes.rs','self.way.turn(at, asked, swap.tempo, time);','self.way.turn(at, at, swap.tempo, time);'),
('place.rs','.then_some(highest).or(jumps)','.then_some(highest)'),
('score.rs','begins.ends = begins.ends.max(begins.written.least);',''),
('notes_box.rs','Event::Begins(begins) if left || leaves && begins.new','Event::Begins(begins) if leaves && begins.new'),
('voices.rs','voice.gone = ends.is_none() && !voice.apart;','voice.gone = false;')]
env=dict(os.environ,RULE='new',CARGO_BUILD_JOBS='3',CARGO_INCREMENTAL='0')
def run():
    b=subprocess.run('cargo test --release -p engine --test zz_trial --no-run',shell=True,cwd='/work/dawai',env=env,capture_output=True,text=True)
    if b.returncode: return 'DOES NOT BUILD '+b.stderr[-400:]
    exe=[l.split('(')[1].rstrip(')') for l in b.stderr.splitlines() if 'Executable' in l][0]
    out=''
    for t,e in(('zz_settings',{'SESSIONS':'300'}),('zz_random',{'SESSIONS':'150','ONLY':'rmcpdl rpl mpl rtl'})):
        try: p=subprocess.run([ '/work/dawai/'+exe,'--nocapture',t],cwd=R,env=dict(env,**e),capture_output=True,text=True,timeout=60)
        except subprocess.TimeoutExpired: out+=t+' HANGS; '; continue
        o=p.stdout+p.stderr
        out+=' | '.join(l[3:] for l in o.splitlines() if l.startswith('=='))+(' PANIC' if p.returncode else '')+' | '
    return out
for f,a,b in F:
    p=R+'src/'+f; s=open(p).read()
    if s.count(a)<1: print('NOT FOUND',f,a[:50]); continue
    if '--dry' in sys.argv: continue
    try:
        open(p,'w').write(s.replace(a,b,1)); print(f,a[:55].strip(),'->',run(),flush=True)
    finally: open(p,'w').write(s)
if '--dry' not in sys.argv: print('unchanged ->',run())
