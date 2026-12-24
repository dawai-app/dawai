import subprocess,re,time,sys,os
L='crates/stage/src/landing.rs';S='crates/stage/src/stage.rs';T='crates/stage/src/settle.rs';A='crates/stage/src/asking.rs';O='crates/dawai/src/owner.rs'
F=[
("a landing doesn't mark answers as passed",L,"look.passed = true","look.passed = false"),
("asked again, a passed answer is kept as right",L,".filter(|look| !look.passed)",".filter(|_| true)"),
("kept though what it names has gone",L,"found.filter(|set| set.iter().all(|n| self.pending.contains_key(n)))","found"),
("a kept answer isn't known to be old",L,"old: found.is_some(),","old: false,"),
("looks at changes made after it was asked",L,"range(..=newest)","range(..)"),
("one try stands for several",L,"let one_is_all = more.len() == 1;","let one_is_all = true;"),
("the last try is forgotten when it fits",L,"if one_is_all || last.is_ok() => last","if one_is_all || last.is_ok() => Ok(())"),
("begins again for ever",T,"self.begun_again >= AGAIN","false"),
("never begins again",T,"self.begun_again >= AGAIN","true"),
("what's held is taken for new",T,"fresh.retain(|number| !self.queue[number].held);",""),
("what landed stays unlisted",T,"self.unlisted.retain(|number| !landed.contains(number));",""),
("held isn't written down",T,"item.held = true;",""),
("told even if nothing changed",T,"if item.lacks == lacks {","if false {"),
("coming loses the looks",S,"        self.landing.put_looks_back(looks);\n",""),
("coming loses what's unlisted",S,"(self.unlisted, self.begun_again) = (unlisted, begun_again);","self.begun_again = begun_again; let _ = unlisted;"),
("loaded trusts a list that isn't finished",S,"if is_new && item.due","if false && item.due"),
("loaded trusts an old answer",S,"                self.landing.forget_old(*number);\n",""),
("late if any of its files loads",S,"if waited && lacks.is_empty() && can_be_late","if waited && can_be_late"),
("a late one keeps what it lacked",S,"(item.held, item.lacks) = (false, Lacks::default());",""),
("a recording that's gone isn't asked about",S,"            self.ask_what_it_lacks(number, false);\n","            let _ = number;\n"),
("handed out before it's whole",S,"            landing.lacks(next);\n            return true;","            self.say_what_it_lacks(next); self.unlisted.remove(&next);\n            return true;"),
("the counter of beginnings is never put back",S,"        self.begun_again = 0;\n",""),
("lists aren't counted",S,"self.lists += 1;",""),
("an old answer isn't worked out again",S,"            if self.landing.forget_old(number) {","            if false {"),
("a line names what has gone",S,"needs.filter(|n| self.queue.contains_key(n))","needs.filter(|_| true)"),
("says it's worked out when it isn't",S,"worked_out: !item.due || !needs.is_empty() || !loading.is_empty()","worked_out: true"),
("an answer may be an old one",A,"            self.landing.forget_old(number);\n",""),
("an answer waits for the list",A,"            self.say_what_it_lacks(number);\n",""),
("no piece after a request",O,"more = song.work_on_the_list();","more = asked_nothing && song.work_on_the_list() || !asked_nothing;"),
("only a piece after a request",O,"more = song.work_on_the_list();","song.work_on_the_list(); more = false;"),
("goes on for ever when nobody's left",O,"Err(TryRecvError::Disconnected) => None","Err(TryRecvError::Disconnected) => Some(None)"),
]
F=[f for f in F if any(f[0].startswith(m) for m in ['kept though what', "a kept answer isn't", 'looks at changes made', 'one try stands', 'never begins again', "what's held is taken", 'what landed stays', "held isn't written", 'told even if', 'loaded trusts an old', 'late if any', "a recording that's gone", 'the counter of', "an old answer isn't", 'a line names', 'an answer may be'])]
a,b=int(sys.argv[1]),int(sys.argv[2]); t0=time.time()
env=dict(os.environ,CARGO_BUILD_JOBS="3")
def tests(cmd,t):
    try: r=subprocess.run(cmd,shell=True,capture_output=True,text=True,timeout=t,env=env)
    except subprocess.TimeoutExpired: return ["(never ended)"],""
    o=r.stdout+r.stderr
    return (["seed "+(re.findall(r"STAGE_SEED=(\d+)",o)+["?"])[0]+" "+(re.findall(r"panicked at (\S+)",o)+["?"])[0]] if "FAILED" in o else []),o
for name,f,x,y in F[a:b]:
    if time.time()-t0>98: print("STOPPED BEFORE",name); break
    s=open(f).read()
    if s.count(x)!=1: print("CAN'T PLANT",s.count(x),name); continue
    n=s.replace(x,y)
    if "asked_nothing" in n: n=n.replace("                if let Some(job) = job {","                let asked_nothing = job.is_none();\n                if let Some(job) = job {")
    open(f,'w').write(n)
    try:
        if f==O: bad,o=tests("cargo test -p dawai --lib owner",40)
        else:
            bad,o=tests("cargo test --release -p stage --test sessions -- --ignored --nocapture",40)
        if "could not compile" in o: print("DIDN'T COMPILE",name,re.findall(r"^error.*",o,re.M)[:2]); continue
        print("noticed " if bad else "MISSED  ",name,"->",", ".join(bad)[:170],flush=True)
    finally: open(f,'w').write(s)
print(round(time.time()-t0),"s")
