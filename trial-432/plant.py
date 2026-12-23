# Eight faults in First song (#432), planted one at a time. By reviewer-102; it has only ever been started, never finished.
#   git worktree add --detach <folder> <commit>   and then   PLANT=<folder> python3 -I trial-432/plant.py
# Every fault should name a test that failed. "[]" beside exit 0 is one that nobody noticed. The first line is a control.
import subprocess, os, time, re
W=os.environ["PLANT"]; S=W+"/crates/dawai/src/"  # a git worktree of its own, with nothing in it that matters
F=[("first-song starts a new song","main.rs","Starts::First => our_first()?","Starts::First => Song::new(translator::nodes())"),
# The same once saving (#326) is in: only one of these two fits, and the other says SKIPPED.
("first-song makes an empty song","songs.rs","        first_song(&mut song, name)?;\n",""),
("render ignores first song","main.rs","None => our_first()?","None => test_song(1)?"),
("pump listens to its own track","first_song.rs",'("from", kick.into()),\n            ("tap", "raw".into()),','("from", track.into()),\n            ("tap", "raw".into()),'),
("clap's row in the kick's box","first_song.rs",'("Clap", "Clap", 39)]','("Kick drum", "Clap", 39)]'),
("pad starts late","first_song.rs","&[(33, 41), (57, 65)]","&[(35, 41), (59, 65)]"),
("pad 20 dB quieter","first_song.rs",'"Pad", 9, &[("level", (-12.0)','"Pad", 9, &[("level", (-32.0)'),
("filter goes to the box twice as open","first_song.rs","self.moves(falls, filter, \"cutoff\", by)?","self.moves(falls, filter, \"cutoff\", -by)?"),
("no refusal of both songs","launch.rs","(true, Some(_)) => return Err(format!(\"{NOT_BOTH}. {HOW_TO_RENDER}\")),","(true, Some(_)) => None,"),
]
env={**os.environ,"CARGO_INCREMENTAL":"0","CARGO_BUILD_JOBS":"3"}
def go():
    t=time.time()
    r=subprocess.run("cargo test --quiet --locked -p dawai --lib --test first_song --no-fail-fast",shell=True,cwd=W,env=env,capture_output=True,text=True)
    o=r.stdout+r.stderr
    bad=sorted(set(re.findall(r"^---- (\S+) stdout",o,re.M)))
    build="BUILD FAILED "+"\n".join(re.findall(r"^error.*",o,re.M)[:3]) if "could not compile" in o else ""
    return f"exit {r.returncode} {time.time()-t:.0f}s {bad} {build}"
print("control",go(),flush=True)
for name,f,a,b in F:
    p=S+f; was=open(p).read()
    if was.count(a)!=1: print("SKIPPED",name,was.count(a),flush=True); continue
    open(p,"w").write(was.replace(a,b))
    try: print(name,"->",go(),flush=True)
    finally: open(p,"w").write(was)
