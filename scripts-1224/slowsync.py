# Slows the end of each save of the history on purpose, and shows what's refused. Puts the file back.
import subprocess,sys,re
F='/work/saved/crates/song/src/saving/disk.rs'; T='/work/saved/crates/dawai/tests/together/songs.rs'
was,test=open(F).read(),open(T).read()
a="        // On a Mac this waits until it's on the disk itself, and not only in the disk's own memory.\n"
assert was.count(a)==1
old=subprocess.run(['git','show','origin/main:crates/dawai/tests/together/songs.rs'],cwd='/work/saved',capture_output=True,text=True).stdout
try:
    open(F,'w').write(was.replace(a,a+'        if name == super::HISTORY { std::thread::sleep(std::time::Duration::from_millis(200)); }\n'))
    for n,x in (('old test',old),('new test',test)):
        open(T,'w').write(x)
        for i in range(3 if n=='new test' else 2):
            r=subprocess.run('CARGO_BUILD_JOBS=3 cargo test --locked -p dawai --test together a_song_that_cant -- --nocapture',shell=True,cwd='/work/saved',capture_output=True,text=True,timeout=300)
            o=r.stdout+r.stderr; print(n,re.findall(r'^error.*|was refused:.*\n.*|panicked.*|test result.*',o,re.M)[:4],flush=True)
finally:
    open(F,'w').write(was); open(T,'w').write(test)
