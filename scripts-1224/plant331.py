import subprocess,re,time,sys,os
os.chdir('/work/dawai')
C='crates/mac/src/callback.rs';K='crates/mac/src/keeper.rs';N='crates/mac/src/counts.rs';V='crates/mac/src/voice.rs'
O='crates/dawai/src/open_song.rs';W='crates/dawai/src/owner.rs'
F=[
("NEW comes back on a new device",V,"if playing && was.has_begun()","if was.has_begun()"),
("NEW stop doesn't close",W,"            song.close_speakers();\n",""),
("NEW a new one cuts the last",V,"if playing && was.has_begun()","if !playing && was.has_begun()"),
("first block lost",V,"kept: BLOCK,","kept: 0,"),
("first block cut wrong",V,"self.first[BLOCK - self.kept..]","self.first[0..]"),
("other rate plays anyway",V,"is_some_and(|now| now.rate == rate)","is_some_and(|now| now.rate > 0)"),
("one before is cut, no fade",V,"was.has_begun() && was.rate == rate && was.loud > 0.0","false"),
("one before never leaves",V,"let aloud = stays && self","let aloud = self"),
("agent's play is loud",V,"loud: if aloud { 1.0 } else { 0.0 }","loud: 1.0"),
("muted players are heard",V,"self.aloud.load(Relaxed);\n        for","true;\n        for"),
("audio thread frees",V,"if let Err(PushError::Full(old)) = self.old.push(old) {\n            self.leaves = Some(old);\n        }","drop(old);"),
("first of several wins",V,"                continue;","                break;"),
("play doesn't end the rest",V,"self.rest.now.store(false, Relaxed);",""),
("doesn't fade in what goes on",C,"} else if !voice.goes_on() {","} else {"),
("faults with nothing playing count as the song's",C,"self.settling.is_some() || !voice.plays(self.rate)","self.settling.is_some()"),
("a stop doesn't keep the song away",C,"\n            && !hush",""),
("never closes",K,"self.counts.quiet() >= RESTS","false"),
("closes while it plays silence",K,"self.open.is_some() && self.rest.is_on()","self.open.is_some()"),
("closes a minute after sound, not after pause",K,"        if self.rest.is_new() {\n            self.counts.heard_now();\n        }\n",""),
("not opened again for play",K,"self.resting &= self.rest.is_on();",""),
("agent's play heard in dawai",O,"self.play_from_here(false)","self.play_from_here(true)"),
("person's play not heard",O,"self.play_from_here(true)","self.play_from_here(false)"),
("sound not turned on while it plays",O,"heard.let_it_be_heard();",""),
("stays aloud after pause",O,"self.aloud = aloud || self.aloud && self.stage.is_playing();","self.aloud |= aloud;"),
("clock ignores the rate",O,"i128::from(device.samples()) * i128::from(RATE) / i128::from(heard.rate)","i128::from(device.samples())"),
("clock begins at 0 again",O,"heard.since + samples as i64","samples as i64"),
("no new player for another rate",O,"device.rate != heard.rate\n","false\n"),
("tries for ever",O,"Err(_) => Some(device.rate)","Err(_) => None"),
("doesn't rest at pause",O,"speakers.rest();",""),
]
only=sys.argv[1:]
t0=time.time()
for name,f,a,b in F:
    if only and not any(o in name for o in only): continue
    s=open(f).read()
    if s.count(a)!=1: print("CAN'T PLANT",s.count(a),name); continue
    open(f,'w').write(s.replace(a,b))
    p='mac' if 'mac' in f else 'dawai'
    cmd="cargo test -p mac --no-fail-fast --test instant --test settles --test keeps_playing --test callback" if p=='mac' else "cargo test -p dawai --no-fail-fast --test speakers"
    try:
        r=subprocess.run(cmd,shell=True,capture_output=True,text=True,timeout=80)
        o=r.stdout+r.stderr
        bad=sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED",o,re.M)))
        print(("noticed " if bad else "DIDN'T COMPILE" if "could not compile" in o else "MISSED  "),name,"->",", ".join(bad)[:150],flush=True)
    except subprocess.TimeoutExpired: print("HANGS   ",name,flush=True)
    finally: open(f,'w').write(s); os.utime(f)
print(round(time.time()-t0),"s")
