import subprocess,re,time
C='crates/mac/src/callback.rs';K='crates/mac/src/keeper.rs';N='crates/mac/src/counts.rs'
F=[
("waits half as long",C,"Duration::from_millis(250)","Duration::from_millis(125)"),
("gives up after 3 s",C,"LONGEST: Duration = Duration::from_secs(2)","LONGEST: Duration = Duration::from_secs(3)"),
("a dropout doesn't start the wait again",C,"dropout == Some(true) || overloads","overloads"),
("an overload doesn't start it again",C,"|| overloads != self.overloads",""),
("one overload restarts it for ever",C,"(self.even, self.overloads) = (0, overloads)","self.even = 0"),
("waits even if nothing is known",C,"!known || ",""),
("overloads alone aren't enough to know",C,"dropout.is_some() || counts.is_told_of_overloads()","dropout.is_some()"),
("a stop doesn't keep the song away",C,"\n            && !hush",""),
("the first block isn't played early",C,"if !song_plays && self.kept == 0","if false"),
("the first block is lost",C,"self.kept = BLOCK;","self.kept = 0;"),
("the kept block is cut wrong",C,"self.first[BLOCK - self.kept..]","self.first[0..]"),
("the place moves on in the silence",K,"if !self.counts.is_waiting()","if true"),
("it says Playing too early",K,"open.began && !self.counts.is_waiting()","open.began"),
("the last early dropout counts as the song's",C,"            early,\n","            early: self.settling.is_some(),\n"),
("early overloads aren't counted apart",N,"fetch_add(early as u64, Relaxed);\n        self.overloads","fetch_add(0, Relaxed);\n        self.overloads"),
("late overloads count as early",N,"let early = self.waiting.load(Relaxed);","let early = true;"),
("a second device doesn't make it wait",C,"        counts.waits();\n",""),
]
t0=time.time()
for name,f,a,b in F:
    s=open(f).read()
    if s.count(a)!=1: print("CAN'T PLANT",s.count(a),name); continue
    open(f,'w').write(s.replace(a,b))
    try:
        r=subprocess.run("cargo test -p mac --no-fail-fast --test settles --test keeps_playing --test callback",shell=True,capture_output=True,text=True,timeout=60)
        o=r.stdout+r.stderr
        bad=sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED",o,re.M)))
        print(("noticed " if bad else "DIDN'T COMPILE" if "could not compile" in o else "MISSED  "),name,"->",", ".join(bad)[:150])
    finally: open(f,'w').write(s)
print(round(time.time()-t0),"s")
