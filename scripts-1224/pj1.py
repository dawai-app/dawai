import json
def rep(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:70])
        s=s.replace(a,b)
    open(p,'w').write(s)
rep('crates/tools/src/lib.rs',[
('mod places;\n','mod places;\nmod project;\n'),
('pub use look::look;\n','pub use look::look;\npub use project::{Closing, Listed, Other, OtherSong, Saved, Songs, check_name};\n'),
('''    fn keep_seen(&mut self, who: &Who, seen: Seen);
}
''','''    fn keep_seen(&mut self, who: &Who, seen: Seen);
    /// Another number for each song that's opened in place of the one before. What a call began in one song never goes on in
    /// the next.
    fn run(&self) -> u64 {
        0
    }
    /// Which song is open now, for an agent that worked on the one before and hasn't been told. Only once.
    fn other_song(&mut self, _who: &Who) -> Option<OtherSong> {
        None
    }
    /// Whether the person has a window open.
    fn is_person_here(&self) -> bool {
        false
    }
    /// The songs there are, for opening another. With `copies` also what it takes to copy this one. An error says why this song
    /// is the only one.
    fn songs(&self, _copies: bool) -> Result<Box<dyn Songs>, String> {
        Err("this dawai has only this song".into())
    }
    /// Whether everything that was done to the song is on the disk. It doesn't wait.
    fn saved(&mut self) -> Saved {
        Saved::Cant("this dawai doesn't save".into())
    }
    /// Puts this song in place of the one that's open, paused. Only right after [`saved`](Self::saved) said that everything is.
    /// `by` opened it, and is called `name`.
    fn opens(&mut self, _other: Other, _by: &Who, _name: &str) -> Closing {
        Box::new(Vec::new)
    }
}
'''),
('''    /// Works without knowing who's asking,''','''    /// Goes to and fro between the song and the disk, on the agent's own thread. It has the song for each turn it asks for.
    Between(fn(&mcp::Turns) -> Result<String, Refusal>),
    /// Works without knowing who's asking,'''),
('const TOOLS: [(&str, Tool); 6]','const TOOLS: [(&str, Tool); 7]'),
('    ("hear", Tool::TakesLong(hear::hear)),\n','    ("hear", Tool::TakesLong(hear::hear)),\n    ("project", Tool::Between(project::project)),\n'),
])
rep('crates/tools/src/mcp.rs',[
('''/// Whether whoever asked is still there to read the reply.
''','''/// For a tool that goes to and fro between the song and something slow. All of it is about the song that was open when it was
/// called.
pub(crate) struct Turns<'a> {
    desk: &'a Desk,
    asker: &'a Asker,
    song: u64,
    pub fields: &'a Map<String, Value>,
    /// When its reply has to be there.
    pub until: Instant,
    is_there: IsThere<'a>,
}

impl Turns<'_> {
    /// Does something on the thread that has the song. Whatever is slow comes between two of these.
    pub fn turn<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        self.desk
            .calls(self.asker, self.song, false, self.fields, run)
    }

    /// Refuses once there's nobody to go on for.
    pub fn goes_on(&self) -> Result<(), Refusal> {
        self.desk.goes_on(self.is_there)
    }
}

/// Whether whoever asked is still there to read the reply.
'''),
('(Tool::WithSong(_) | Tool::TakesLong(_) | Tool::InTurns(_)) => with_song,','(Tool::WithSong(_)\n            | Tool::TakesLong(_)\n            | Tool::InTurns(_)\n            | Tool::Between(_)) => with_song,'),
('''        // The whole song is news to one that's new.
''','''        // From here on it's about this song, and an agent that worked on the one before is told so first. After that, looking
        // may go on. Nothing else may, or it would change the wrong song. `project` isn't about any one song.
        let who = asker.who.clone();
        let (song, other) = self.on_the_song(move |dawai| {
            let other = match tool {
                "project" => None,
                _ => dawai.other_song(&who),
            };
            (dawai.run(), other)
        })?;
        let begins = match other {
            Some(other) if tool == "look" => begins + &other.said_first(),
            Some(other) => return Err(other.instead()),
            None => begins,
        };
        if let Tool::Between(run) = run {
            return run(&Turns {
                desk: self,
                asker: &asker,
                song,
                fields: &fields,
                until,
                is_there,
            });
        }
        // The whole song is news to one that's new.
'''),
('Some(seconds) => self.waits(&asker, &fields, seconds, is_there)?','Some(seconds) => self.waits(&asker, song, &fields, seconds, is_there)?'),
('let turn = self.calls(&asker, is_new,','let turn = self.calls(&asker, song, is_new,'),
('let answer = self.calls(&asker, is_new,','let answer = self.calls(&asker, song, is_new,'),
('            Tool::InTurns(_) => unreachable!("it was done above"),','            Tool::InTurns(_) | Tool::Between(_) => unreachable!("it was done above"),'),
('''        asker: &Asker,
        fields: &Map<String, Value>,
        seconds: f64,''','''        asker: &Asker,
        song: u64,
        fields: &Map<String, Value>,
        seconds: f64,'''),
('self.calls(asker, false, fields, look::before_waiting)','self.calls(asker, song, false, fields, look::before_waiting)'),
('self.calls(asker, false, fields, look::news)','self.calls(asker, song, false, fields, look::news)'),
('''    /// Does something for this agent on the thread that has the song.
    fn calls<T: Send + 'static>(
        &self,
        asker: &Asker,
''','''    /// Does something for this agent on the thread that has the song. If that isn't the one it was called for any more, nothing
    /// is done, and it says so. This is the one place where that's looked at, for every tool, however long it took.
    fn calls<T: Send + 'static>(
        &self,
        asker: &Asker,
        song: u64,
'''),
('''        self.on_the_song(move |dawai| {
            // Asked again,''','''        let done = self.on_the_song(move |dawai| {
            if dawai.run() != song {
                let other = dawai.other_song(&asker.who);
                return Err(other.map_or_else(project::another, |other| other.instead()));
            }
            // Asked again,'''),
('''            run(&mut Call {
                by: who,
                name,
                is_new,
                fields: &fields,
                here: &here,
                dawai,
            })
        })
    }''','''            Ok(run(&mut Call {
                by: who,
                name,
                is_new,
                fields: &fields,
                here: &here,
                dawai,
            }))
        });
        done?
    }'''),
('use crate::slow::{self, Turn};\n','use crate::project;\nuse crate::slow::{self, Turn};\n'),
])
p='crates/tools/src/tools.json'
s=open(p).read(); d=json.loads(s)
assert json.dumps(d,indent=2,ensure_ascii=False)+"\n"==s, "layout"
d["tools"].append({"name":"project","description":"The songs in dawai. `do` is one of these:\nlist: every song, and which one is open\nopen: another song, by its name in the list\nnew: an empty song, called `name`\ncopy: this song as it is now, called `name`. Nothing from before can be undone in the copy. The original stays as it is.\nAfter `open`, `new` and `copy` that song is the one that's open, for everyone. Everything in the one before is saved first. They're refused while someone else is here: ask them first. While the person listens to the song they're always refused.",
"inputSchema":{"type":"object","additionalProperties":False,"required":["me","do"],"properties":{"me":{"type":"string","description":"Your name, from your first look"},"do":{"type":"string","enum":["list","open","new","copy"],"description":"What to do"},"name":{"type":"string","description":"The song's name: as `list` has it for `open`, or a new one"},"anyway":{"type":"boolean","description":"true opens it although someone else is here. Only once they've agreed"}}}})
open(p,'w').write(json.dumps(d,indent=2,ensure_ascii=False)+"\n")
