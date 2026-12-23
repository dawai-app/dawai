import subprocess,sys,time
import os
D=os.environ.get('COPY','/work/dawai')
R=D+'/crates/song/src/'
F=[
('saving/write.rs',"        self.disk.sync(HISTORY)?;\n        self.now.history += more","        self.now.history += more",'history not synced'),
('saving/write.rs',"            self.disk.sync(HISTORY)?;\n            self.synced = true;\n            return Ok(());","            self.synced = true;\n            return Ok(());",'opening: no sync when nothing to mend'),
('saving/read.rs',"let sure = whole && keep.is_empty() || changes_end(&history.lines[keep.clone()]) == Some(last);","let sure = true;",'opening: later edits only synced'),
('saving/write.rs',"        self.now.history += more.len() as u64;\n        self.now.last = last;","        self.now.last = last;",'history length forgotten'),
('saving/write.rs',"        if self.done > self.now.last {","        if false {",'song may be ahead'),
('saving/write.rs',"            let _ = self.disk.remove(&half(name));","            let _ = half(name);",'half files stay on opening'),
('saving/disk.rs',"        let _ = disk.remove(&new);","",'half file stays on failure'),
('saving/disk.rs',"written.and_then(|()| disk.sync(&new))","written",'swap without sync'),
('saving/disk.rs',"    disk.sync_names()\n}","    Ok(())\n}",'swap without names'),
('saving/disk.rs',"if there.is_ok_and(|there| (there.dev(), there.ino()) == (ours.dev(), ours.ino()))","if there.is_ok_and(|there| there.dev() == ours.dev())",'another folder accepted'),
('saving/disk.rs',"            file.set_len(after)?;","",'tail not cut'),
('saving/mod.rs',"                shared.counts.works_again();","",'waits never again'),
('saving/mod.rs',"behind = song.is_err().then(Instant::now);","behind = None;",'failed song forgotten'),
('saving/mod.rs',"result.is_ok() && (closing","(closing",'song tried after failure'),
('saving/mod.rs',"            changes.clear();","",'changes kept'),
('saving/mod.rs',"    let on_disk = writer.mend().and_then(|()| writer.set_aside(aside));","    let on_disk = writer.mend();",'numbers not set aside on opening'),
('saving/mod.rs',"                shared.counts.go_without();","",'waits while failing'),
('saving/read.rs',"Some(numbers) => numbers.max(found)","Some(numbers) => numbers",'numbers below found'),
('saving/read.rs',"            && *after == newest\n","",'gap not noticed'),
('saving/read.rs',"for line in &self.lines[place.unwrap_or(0)..]","for line in &self.lines[self.lines.len()..]",'newer half-opened'),
('song.rs',"                song.groups.retain(|_, group| group.first != first);","                let _ = first;",'ended groups go on'),
('song.rs',"            first_new: given.ids + 1,","            first_new: 1,",'old ids can be made'),
('history.rs',"                if !self.has_all_of(group.first) {","                if false {",'partly lost group undone'),
('aside.rs',"!given.plus(HALF).is_within(known.wanted)","!given.is_within(known.wanted)",'asks late'),
]
def main():
    pick=sys.argv[1:]
    for f,a,b,n in F:
        s=open(R+f).read(); assert s.count(a)==1,(n,s.count(a))
    if not pick: print(len(F),'fit'); return
    for i,(f,a,b,n) in enumerate(F):
        if pick!=['all'] and str(i) not in pick: continue
        s=open(R+f).read()
        try:
            open(R+f,'w').write(s.replace(a,b)); t=time.time()
            r=subprocess.run(['cargo','test','--quiet','--offline','-p','song','--lib','--test','saving','--no-fail-fast','--','--test-threads='+os.environ.get('THREADS','3')],cwd=D,capture_output=True,text=True,timeout=400)
            o=r.stdout+r.stderr
            fails=sorted({l.split()[1] for l in o.splitlines() if l.startswith('test ') and l.endswith('FAILED')}|{l.strip() for l in o.splitlines() if l.startswith('    ') and '::' not in l and ' ' not in l.strip()})
            print(i,n,'->','GOT PAST' if r.returncode==0 else ('DOES NOT COMPILE' if 'could not compile' in o else 'noticed '+', '.join(fails)[:200]),round(time.time()-t),flush=True)
        finally: open(R+f,'w').write(s)
main()
