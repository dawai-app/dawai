import re,sys
H=re.compile(r"<<<<<<< HEAD\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n",re.S)
def res(p,how):
    s=open(p).read(); i=iter(how) if isinstance(how,list) else None
    def f(m):
        w=next(i) if i else how
        o,t=m.group(1),m.group(2)
        return {'o':o,'t':t,'ot':o+t,'to':t+o}.get(w,w)
    s=H.sub(f,s); open(p,'w').write(s); assert '<<<<<<<' not in s,p
D='crates/dawai/'
res(D+'Cargo.toml','to');res('Cargo.lock','to')
res('checks/parts.json',['''    "link":       { "uses": ["stage", "song", "kit", "time"], "outside": ["serde_json", "tungstenite"] },
    "mac":        { "uses": ["engine", "kit", "time"], "outside": ["coreaudio-rs", "objc2-core-audio", "rtrb"] },
'''])
res(D+'src/launch.rs',['''const HOW: &str = "Start it with: dawai --data <folder> --agents-port <port> --window-port <port>. Port 0 means any free one. A web page may only connect as the window if its address is given with --window-page <address>. For tests there's also --stepped, --muted and --test-song <number>.";
''','''    let (mut stepped, mut muted, mut pages) = (false, false, vec![]);
'''])
s=open(D+'src/main.rs').read()
hs=H.findall(s); print(len(hs))
res(D+'src/main.rs',['to','''    if let Some(why) = moves.silent_because() {
        say(std::io::stderr(), &why);
    }
'''+hs[1][1],hs[2][1].replace('if asked.stepped {','if asked.stepped || asked.muted {'),hs[3][0]+"}\n\n"+hs[3][1]])
hs=H.findall(open(D+'src/open_song.rs').read()); print(len(hs)); 
res(D+'src/open_song.rs',['use link::Someone;\nuse mac::{Speakers, State};\nuse song::{By, Fact, Id, Kind, Song, Step, Value};\n',
 hs[1][1].replace('/// Samples a second, until a sound device says otherwise.\n','')+hs[1][0],'ot','ot','to'])
s=open(D+'src/owner.rs').read()
hs=H.findall(s); print(len(hs))
nxt=hs[0][0][hs[0][0].index('/// What was asked next'):].replace('Job','Work').replace('job','work')
wakes=hs[0][0][hs[0][0].index('/// How often'):hs[0][0].index('type Job')]
use=hs[0][1].replace('use std::sync::mpsc::{Receiver, Sender, channel};','use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};')
use=use.replace('type Job =',wakes+'type Job =')
res(D+'src/owner.rs',[use+"}\n\n"+nxt,'t'])
s=open(D+'src/owner.rs').read()
a=s.index('fn keep(');b=s.index('/// Nobody is left waiting')
s=s[:a]+'''fn keep(song: &mut OpenSong, windows: &mut Windows, asked: &Receiver<Work>) {
    let mut more = true;
    while let Some(work) = next(asked, more, song.moves_by_itself()) {
        // Whatever is due on the song's clock goes first, here and before the piece below. Each of the two can take some
        // 20 ms.
        song.wake();
        match work {
            None => {}
            Some(Work::Job(job)) => job(song),
            Some(Work::Window(heard)) => windows.heard(heard, song),
            Some(Work::Stop(told)) => {
                windows.stop(GOODBYE);
                let _ = told.send(());
            }
        }
        // Whatever that was, this is the one place to look at what's new in the song. Handing it on to be saved comes
        // here too, with `stage().song().since(number)` (#60).
        windows.look(song);
        song.wake();
        // One piece after every request, even if the next is there already. Or while they never stop, there would never
        // be a whole list.
        more = song.work_on_the_list();
    }
}

'''+s[b:]
open(D+'src/owner.rs','w').write(s)
