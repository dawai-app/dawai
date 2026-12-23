"""Plants one fault at a time in a worktree, runs the tests that should notice, puts it back. plant.py <worktree> [n ...]"""
import subprocess, sys, time, os
from pathlib import Path
W=Path(sys.argv[1])
F={
1:("crates/dawai/src/agents.rs",'YOU => "the person".into()','YOU => "You".into()',["-p","dawai","--test","agents","--lib"]),
2:("crates/dawai/src/agents.rs","        self.joins(link::Someone {","        if true { return; }\n        self.joins(link::Someone {",["-p","dawai","--test","agents"]),
3:("crates/dawai/src/main.rs","say(std::io::stdout(), &ready.to_string());","say(std::io::stdout(), &in_folder.to_string());",["-p","dawai","--test","agents","--test","starts","--test","window"]),
4:("crates/tools/src/agents.rs","            asker.name.clone_from(&song.name);","            let _ = song;",["-p","tools"]),
5:("crates/tools/src/agents.rs","if !new.iter().any(is_there) {","if !new[at..=at].iter().any(is_there) {",["-p","tools"]),
6:("crates/tools/src/mcp.rs","if in_song(who).is_none() {","if in_song(who).is_none() || true {",["-p","tools"]),
7:("crates/dawai/src/kept.rs",'let new = self.folder.join(format!("{}.new", self.name));',"let new = self.path();",["-p","dawai","--test","agents"]),
8:("crates/tools/src/door.rs","if !ours.iter().any(|name| host.eq_ignore_ascii_case(name)) {","if false && !ours.iter().any(|name| host.eq_ignore_ascii_case(name)) {",["-p","tools"]),
9:("crates/tools/src/door.rs",'if request.all("origin").next().is_some() {','if false && request.all("origin").next().is_some() {',["-p","tools"]),
10:("crates/tools/src/door.rs","            self.wait(until)?;\n        }\n    }\n\n    fn body","            self.wait(Instant::now() + self.within.head)?;\n        }\n    }\n\n    fn body",["-p","tools","--test","door","--","--include-ignored"]),
11:("crates/tools/src/door.rs","Arc::strong_count(&here) > CONNECTIONS + 1;","Arc::strong_count(&here) > CONNECTIONS + 2;",["-p","tools","--test","door"])}
for n in map(int,sys.argv[2:] or F):
    f,a,b,t=F[n]; p=W/f; old=p.read_text(); assert old.count(a)==1,(n,old.count(a))
    p.write_text(old.replace(a,b)); s=time.time()
    try: r=subprocess.run(["cargo","test","--locked",*t],cwd=W,capture_output=True,text=True)
    finally: p.write_text(old)
    out=r.stdout+r.stderr; bad=[l for l in out.splitlines() if l.endswith("FAILED") and l.startswith("test ")]
    print(n,"noticed" if bad else "COMPILE?" if r.returncode else "NOT NOTICED",f"{time.time()-s:.0f} s",bad[:4] or out[-300:] if r.returncode else "",flush=True)
