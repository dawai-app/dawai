import re,sys
R={'crates/dawai/src/open_song.rs':"""use song::saving::{Opened, Samples, Saver};
use song::{By, Fact, Id, Kind, Records, Song, Step, Value, Who};
use sound_files::NewWav;
use stage::{Act, Ask, Asked, Cancelled, Landed, Refused, Stage, Told, Turn};
"""}
n=0
def f(path):
    s=open(path).read()
    def sub(m):
        a,b=m.group(1),m.group(2)
        if 'use song::saving' in a: return R[path]
        if 'pub use find' in a: return """pub use find::{Found, Is, Item, Things};
pub use performing::{OnTrack, TrackPlays};
pub use said::{Act, Ask, Asked, Cancelled, Landed, News, Told, Turn, Waiting};
"""
        return a+("" if a.startswith("//!") else "\n")+b
    s=re.sub(r"<<<<<<< HEAD\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n",sub,s,flags=re.S)
    open(path,'w').write(s)
for p in ['crates/dawai/src/open_song.rs','crates/stage/src/lib.rs','crates/tools/src/lib.rs']: f(p)
