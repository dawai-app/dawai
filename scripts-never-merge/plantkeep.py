"""Plants one fault at a time in "keep what plays" and says which tests notice. Args filter by name. Never under `timeout`."""
import subprocess,re,sys,time
R='/work/dawai/crates/'
F=[
("kept after the muting",'mac/src/callback.rs',"            voice.keep(begun, heard, began);\n","            if !self.out.muted { voice.keep(begun, heard, began); }\n"),
("the song without its level",'mac/src/callback.rs',"voice.keep(begun, heard, began);","voice.keep(begun, sound, began);"),
("a pause isn't in it",'mac/src/callback.rs',"            voice.keep_silence(samples);\n",""),
("silence before Play is in it",'mac/src/voice.rs',"self.keep.as_mut().filter(|keep| keep.has_begun())","self.keep.as_mut()"),
("a full line leaves a gap",'mac/src/keep.rs',"=> self.ends(FULL),","=> {}"),
("another rate goes on",'mac/src/keep.rs',"if self.rate != rate && !self.has_ended() {","if false {"),
("its place is that of the last player",'dawai/src/keeping.rs',"players.find(|player| player.number == began.player)?","players.next_back()?"),
("later players are noted too, and the first is taken",'dawai/src/keeping.rs',"player.number == began.player","player.number >= 1"),
("the place forgets what was heard before",'dawai/src/keeping.rs',"let later = began.sample as f64 / f64::from(self.rate);","let later = 0.0;"),
("when it was asked for, not when it began",'mac/src/keep.rs',"self.0.made.1 + Duration::from_nanos(self.0.asked.load(Relaxed))","self.0.made.1"),
("two at a time",'dawai/src/open_song.rs',"is_some_and(|one| !one.has_ended())","is_some_and(|_| false)"),
("also when it isn't muted",'dawai/src/open_song.rs',"if !speakers.is_muted() {","if false {"),
("a closed device never ends it",'mac/src/keep.rs',"_ if gone =>","_ if gone && false =>"),
("the next one waits for one nobody wants",'mac/src/voice.rs',"take_if(|keep| keep.has_ended())","take_if(|_| false)"),
("what rings after a pause begins it",'mac/src/voice.rs',"let from = if plays { self.count } else { self.count + 1 };","let from = 0;"),
("the player that plays is skipped",'mac/src/voice.rs',"let from = if plays { self.count } else { self.count + 1 };","let from = self.count + 1;"),
("the file is made last",'dawai/src/open_song.rs',"        let kept = speakers.keep(seconds, rate, plays)?;\n","").__class__(("the file is made last",'dawai/src/open_song.rs',"let wav = NewWav::create(&to, rate).map_err(no)?;\n        let kept = speakers.keep(seconds, rate, plays)?;","let kept = speakers.keep(seconds, rate, plays)?;\n        let wav = NewWav::create(&to, rate).map_err(no)?;")),
("a sample too many",'mac/src/keep.rs',"if self.left == 0 {","if self.left == 1 {"),
("memory on the audio thread",'mac/src/voice.rs',"        keep.add(heard.iter().copied());","        let v = heard.to_vec(); keep.add(v.into_iter());"),
]
began=time.time()
for n,p,a,b in F:
    if len(sys.argv)>1 and not any(w in n for w in sys.argv[1:]): continue
    if time.time()-began>95: print('NOT TRIED',n); continue
    f=R+p; s=open(f).read()
    if s.count(a)!=1: print('NOT PLANTED',s.count(a),n); continue
    try:
        open(f,'w').write(s.replace(a,b))
        r=subprocess.run('CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 cargo test --locked -p mac -p dawai --no-fail-fast --lib --test keeps --test instant',shell=True,cwd='/work/dawai',capture_output=True,text=True)
    finally: open(f,'w').write(s)
    t=re.findall(r'^test (\S+) \.\.\. FAILED',r.stdout,re.M)
    e='' if t or not r.returncode else 'BUILD? '+' '.join(re.findall(r'^error.*',r.stderr,re.M)[:2])
    print('noticed' if t else 'PASSED ' if not r.returncode else 'ERROR  ',n,':',', '.join(t),e,flush=True)
print(subprocess.run('git status -s',shell=True,cwd='/work/dawai',capture_output=True,text=True).stdout or 'clean')
