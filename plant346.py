import subprocess,re
R='/work/ahead/'
E=['-p','engine','--test','elsewhere'];D=['-p','dawai','--test','plays','--test','launches','--test','loops','--test','speakers']
F=[
("never_begins does nothing",'crates/engine/src/place.rs',"if std::mem::take(&mut self.begins) {","if false && std::mem::take(&mut self.begins) {",E+D),
("may_begin without its block",'crates/engine/src/place.rs',"stops => stops + BLOCK as i64,","stops => stops,",E+D),
("what nobody was to hear goes on with a player that's heard",'crates/dawai/src/open_song.rs',"PlayedBy::Device(device) => device.is_aloud() == is_wanted,","PlayedBy::Device(_) => is_wanted || !is_wanted,",D),
("what was let go is held again after a pause",'crates/engine/src/place.rs',"let elsewhere = begins_again || before.running != pass.running;","let elsewhere = before.running != pass.running;",E+D),
("stood is always false",'crates/engine/src/place.rs',"turn.stopped.is_some_and(|stopped| stopped <= played);","turn.stopped.is_some_and(|stopped| stopped <= played) && false;",E+D),
]
import sys
for _,f,o,n,_ in F: assert open(R+f).read().count(o)==1,(f,o)
for name,f,o,n,where in F:
    s=open(R+f).read()
    try:
        open(R+f,'w').write(s.replace(o,n))
        r=subprocess.run(['cargo','test','--no-fail-fast']+where,cwd=R,capture_output=True,text=True,timeout=200)
        out=r.stdout+r.stderr
        bad=sorted(set(re.findall(r'^test (\S+) \.\.\. FAILED',out,re.M)))
        print(name,'->',bad or ('BUILD FAILED '+out[-600:] if 'could not compile' in out else 'NOT NOTICED'),flush=True)
    except subprocess.TimeoutExpired: print(name,'-> TOO LONG',flush=True)
    finally: open(R+f,'w').write(s)
