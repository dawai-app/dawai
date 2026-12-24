"""Plants one fault at a time in hear's render and says which tests notice. Never run it under `timeout`: it has a limit of its own."""
import os, re, subprocess, sys, time
os.chdir('/work/dawai')
R='crates/dawai/src/render.rs'; N='crates/dawai/src/render/ends.rs'; G='crates/engine/src/player/render.rs'; A='crates/translator/src/alone.rs'; O='crates/dawai/src/open_song.rs'
F=[
('no fade',N,'sample.map(|x| x * left as f32 / FADE as f32)','sample.map(|x| x + 0.0 * left as f32)'),
('quiet for 1 s',N,'const QUIET: usize = 2 *','const QUIET: usize = 1 *'),
('only the mix keeps it going',N,'pieces.iter().filter_map(last).max()','pieces.iter().take(1).filter_map(last).max()'),
('never says it was cut',N,'since + QUIET > clips + MOST','since + QUIET > clips + MOST + QUIET'),
('forgets the last clip',N,'clips.max(since) + QUIET','since + QUIET'),
('piece start is left out',N,'*since = from + last + 1','*since = last + 1'),
('no run-in',R,'(run_in(from, &time), from, ends, places, only)','(from, from, ends, places, only)'),
('the others are heard',R,'if only_these { &tracks[..] } else { &[] }','if only_these { &tracks[..0] } else { &[] }'),
('notes of the whole song',R,'ready.notes(*track, from, to)','ready.notes(*track, Ticks(0), to)'),
('hears what sounds, without what waits',O,'song: self.stage.song().records().clone()','song: self.stage.sound().clone()'),
('renders what waits too',O,'song: self.stage.sound().clone(),\n            recordings: self.recordings.clone(),\n            what: What::Song','song: self.stage.song().records().clone(),\n            recordings: self.recordings.clone(),\n            what: What::Song'),
('places are not lined up',G,'wait: latest - late','wait: 0 * (latest - late)'),
('the delay stays at the start',G,'render.skip(latest);','render.skip(0 * latest);'),
('one track off',R,'Ok((at, song.own_node','Ok((at - 1, song.own_node'),
('the copy is not shut',A,'copied.map(|_| copy_id(way.cable))','copied.map(|_| cable_id(way.cable))'),
('none is the whole mix',R,'if only_these && tracks.is_empty()','if false && tracks.is_empty()'),
('nothing is shut',G,'gates[gate].1.shut(true)','gates[gate].1.shut(false)'),
('a lone track loses its reverb',A,'after.contains(&way.from) || before','before'),
('a group loses its tracks',A,'|| before.contains(&way.to) || unheard','|| unheard'),
('a trigger group is shut',A,'|| before.contains(&way.to) || unheard','|| before.contains(&way.to) || (unheard && false)'),
]
end=time.time()+float(sys.argv[1]); only=sys.argv[2:]
for f in F: assert open(f[1]).read().count(f[2])==1,f
env=dict(os.environ,CARGO_BUILD_JOBS='3',CARGO_INCREMENTAL='0')
def run():
    names=[]
    for a in (['-p','engine','--test','listening'],['-p','translator','--test','alone'],['-p','dawai','--lib','--test','some_bars','--test','plays']):
        p=subprocess.run(['cargo','test','--locked','--no-fail-fast']+a,capture_output=True,text=True,env=env)
        t=p.stdout+p.stderr
        names+=re.findall(r'^test (\S+) .*FAILED',t,re.M)
        if re.search(r'^error(\[|: could not compile)',t,re.M): return ['DOES NOT COMPILE']
    return names
if not only: print('as it is:',run() or 'all pass',flush=True)
for i,(what,file,old,new) in enumerate(F):
    if only and not any(o in what for o in only): continue
    if time.time()>end: print('STOPPED, not tried from here:',what); break
    s=open(file).read()
    try:
        open(file,'w').write(s.replace(old,new)); r=run()
    finally: open(file,'w').write(s)
    print(('noticed  ' if r and r[0][0]!='D' else 'NOT      ')+what+': '+', '.join(r[:3]),flush=True)
