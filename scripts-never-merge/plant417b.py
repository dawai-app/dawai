import subprocess,re,time,sys,os
os.chdir('/work/dawai')
C='crates/mac/src/callback.rs';K='crates/mac/src/keeper.rs';N='crates/mac/src/counts.rs';V='crates/mac/src/voice.rs'
O='crates/dawai/src/open_song.rs';W='crates/dawai/src/owner.rs'
L='crates/dawai/src/launch.rs'
F=[
("starts at its level",C,"/ 20.0 * (self.way as f32 - 1.0)","/ 20.0 * (self.way as f32).min(0.0)"),
("silence counts",C,"x.abs() <= SILENT)","x.abs() < 0.0)"),
("another device doesn't rise",C,"if self.device != Some(device) {","if self.device.is_none() {"),
("any opening rises",V,"    pub fn begun(&self)","    pub fn begun(&self)"),
("takes two seconds",C,"self.way = (self.way + by)","self.way = (self.way + by / 2.0)"),
("dawai asks for no rise",L,"eases: Duration::from_secs(1),","eases: Duration::ZERO,"),
("muted isn't last",C,"if self.out.muted {","if false {"),
("measured before the level",C,"*sides = whole.map(|x| x * level);\n                self.counts.after_play(begun + n as i64, self.rate, *sides);","self.counts.after_play(begun + n as i64, self.rate, whole);\n                *sides = whole.map(|x| x * level);"),
("tenths aren't set back",N,"if sample == 0 {","if sample < 0 {"),
("every tenth is the same",N,"sample as u64 * 10 /","sample as u64 /"),
("would is the song",N,"louder(&self.would, done.would)","louder(&self.would, done.song)"),
("not held to full scale",C,"let whole = sides.map(held);","let whole = *sides;"),
("muted in dawai is lost",L,"muted: self.muted,","muted: false,"),
]
only=sys.argv[1:]
t0=time.time()
for name,f,a,b in F:
    if only and not any(o in name for o in only): continue
    s=open(f).read()
    if s.count(a)!=1: print("CAN'T PLANT",s.count(a),name); continue
    open(f,'w').write(s.replace(a,b))
    p='mac' if 'mac' in f else 'dawai'
    cmd="cargo test -p mac --no-fail-fast --lib --test instant --test settles --test keeps_playing --test callback" if p=='mac' else "cargo test -p dawai --no-fail-fast --lib --test speakers"
    try:
        r=subprocess.run(cmd,shell=True,capture_output=True,text=True,timeout=80)
        o=r.stdout+r.stderr
        bad=sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED",o,re.M)))
        print(("noticed " if bad else "DIDN'T COMPILE" if "could not compile" in o else "MISSED  "),name,"->",", ".join(bad)[:150],flush=True)
    except subprocess.TimeoutExpired: print("HANGS   ",name,flush=True)
    finally: open(f,'w').write(s); os.utime(f)
print(round(time.time()-t0),"s")
