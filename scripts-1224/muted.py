import re,glob
def sub(p,*ab):
    s=open(p).read()
    for a,b in ab:
        assert s.count(a)==1,(p,a,s.count(a)); s=s.replace(a,b)
    open(p,'w').write(s)
C='crates/mac/src/callback.rs'
s=open(C).read()
i=s.index("/// What the device is given.\n#[derive"); j=s.index("/// How far below its level the first sound on a device begins")
s=s[:i]+'''/// What the device is given: the song, for everyone in the room to hear, if it was handed over to be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Out {
    /// How far from the song's own level, which is 0. Below that is quieter. It's never made louder, and whatever is over
    /// what a device can play is held there first.
    pub db: f32,
    /// It takes this long to get there, each time a device is opened, and at least 5 ms. A song that hasn't begun yet waits
    /// for the device in silence, and it gets louder during that. So if this is short, the song begins whole.
    pub rises: Duration,
    /// Nobody knows how loud a device is turned up before they hear it. So the first sound that's heard on one begins 20 dB
    /// below that, and takes this long to get up to it. Only what can be heard counts, and only another device does it
    /// again. With no time at all, it doesn't.
    pub eases: Duration,
    /// The device gets silence. That's the very last step: up to there everything is as if it were heard, and is measured.
    pub muted: bool,
}

impl Out {
    /// Silence, at the song's own level before that.
    pub const MUTED: Out = Out {
        db: 0.0,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: true,
    };

    /// What the song is multiplied by. Nothing, if it isn't a number.
    fn level(self) -> f32 {
        match self.db {
            db if db.is_nan() => 0.0,
            db => 10_f32.powf(db.min(0.0) / 20.0),
        }
    }

    /// Which part of the way up each heard sample is.
    fn eases(self, rate: u32) -> f64 {
        match self.eases {
            Duration::ZERO => 1.0,
            eases => 1.0 / (eases.as_secs_f64() * rate as f64),
        }
    }
}

'''+s[j:]
def r(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a))
    s=s.replace(a,b)
r("each(out.rises())","each(out.rises.max(RISES))")
i=s.index("            if self.out != Out::Muted {\n"); j=s.index("        if hush && self.level == 0.0 {")
s=s[:i]+'''            for (n, sides) in heard.iter_mut().enumerate() {
                self.level = match hush {
                    true => (self.level - self.falls).max(0.0),
                    false => (self.level + self.rises).min(most),
                };
                let whole = sides.map(held);
                let level = self.level * voice.ease.next(self.device, self.eases, whole);
                *sides = whole.map(|x| x * level);
                self.counts.after_play(begun + n as i64, self.rate, *sides);
            }
            would = loudest(heard.as_flattened(), would);
            // The very last step, so whatever is measured above is what would be heard.
            if self.out.muted {
                continue;
            }
            for (to, sides) in piece.chunks_exact_mut(channels).zip(&*heard) {
                let [left, right] = *sides;
                match to {
                    [one] => *one = (left + right) / 2.0,
                    [l, r, ..] => (*l, *r) = (left, right),
                    [] => {}
                }
            }
        }
'''+s[j:]
r("        let mut song = 0.0;\n","        let (mut song, mut would) = (0.0, 0.0);\n")
r("            voice.fill(self.rate, sound, heard, &mut self.spare[..]);\n","            let begun = voice.begun();\n            voice.fill(self.rate, sound, heard, &mut self.spare[..]);\n")
r("            song,\n            // Read","            song,\n            would,\n            // Read")
open(C,'w').write(s)
sub('crates/mac/src/voice.rs',("""    /// The next part of it, if it""","""    /// How many samples of what plays now the device has been given.
    pub fn begun(&self) -> i64 {
        self.now.as_ref().map_or(0, |now| now.heard.load(Relaxed))
    }

    /// The next part of it, if it"""))
sub('crates/mac/src/counts.rs',
("    out: AtomicU32,\n}\n\n/// All","    would: AtomicU32,\n    out: AtomicU32,\n    /// See [`Numbers::after_play`].\n    after_play: [AtomicU32; TENTHS],\n}\n\n/// All"),
("    /// These two are an f32's bits.","    /// These are an f32's bits."),
("/// Only one callback runs at a time,","/// How many tenths of a second are measured one by one after each Play.\npub const TENTHS: usize = 20;\n\n/// Only one callback runs at a time,"),
("    /// The loudest sample the device was given.\n    pub out: f32,\n","""    /// The loudest sample the device was given, or would have been if it weren't muted.
    pub would: f32,
    /// The loudest sample the device was given.
    pub out: f32,
    /// As `would`, but only of the player that was handed over last: in each tenth of a second, from its first sample.
    pub after_play: [f32; TENTHS],
"""),
("    pub song: f32,\n    pub out: f32,\n}\n\nimpl Counts {","    pub song: f32,\n    pub would: f32,\n    pub out: f32,\n}\n\nimpl Counts {"),
("        louder(&self.out, done.out);","        louder(&self.would, done.would);\n        louder(&self.out, done.out);"),
("            out: loud(&self.out),\n","            would: loud(&self.would),\n            out: loud(&self.out),\n            after_play: std::array::from_fn(|i| loud(&self.after_play[i])),\n"),
("            song: 0.0,\n            out: 0.0,","            song: 0.0,\n            would: 0.0,\n            out: 0.0,"),
("    pub fn numbers(&self) -> Numbers {","""    /// One sample that's given to the device, or would be: which one it is of the player that plays.
    pub(crate) fn after_play(&self, sample: i64, rate: u32, sides: [f32; 2]) {
        if sample == 0 {
            for tenth in &self.after_play {
                tenth.store(0, Relaxed);
            }
        }
        let tenth = sample as u64 * 10 / rate.max(1) as u64;
        if let Some(most) = self.after_play.get(tenth as usize) {
            louder(most, sides[0].abs().max(sides[1].abs()));
        }
    }

    pub fn numbers(&self) -> Numbers {"""))
sub('crates/mac/src/keeper.rs',("self.out != Out::Muted &&","!self.out.muted &&"))
sub('crates/mac/src/speakers.rs',("self.out == Out::Muted","self.out.muted"),
("""    /// How loud it plays, in dB from the song's own level. Nothing if it's muted.
    pub fn level(&self) -> Option<f32> {
        match self.out {
            Out::Aloud { db, .. } => Some(db),
            Out::Muted => None,
        }
    }
""","""    /// How loud it plays, in dB from the song's own level, or would play if it weren't muted.
    pub fn level(&self) -> f32 {
        self.out.db
    }
"""),("With [`Out::Muted`] nothing","If `out` is muted nothing"))
for p in glob.glob('crates/mac/tests/**/*.rs',recursive=True)+['crates/dawai/tests/speakers.rs']:
    t=open(p).read()
    t=t.replace("Out::Muted","Out::MUTED").replace("Out::Aloud {","Out {")
    t=re.sub(r"( *)eases: ((?:std::time::)?Duration::ZERO),\n",r"\1eases: \2,\n\1muted: false,\n",t)
    open(p,'w').write(t)
sub('crates/dawai/src/launch.rs',("""        match self.muted {
            true => Out::Muted,
            false => Out::Aloud {
                db: self.db,
                rises: Duration::ZERO,
                eases: Duration::from_secs(1),
            },
        }""","""        Out {
            db: self.db,
            rises: Duration::ZERO,
            eases: Duration::from_secs(1),
            muted: self.muted,
        }"""),
("Out::Aloud { db, rises, eases }","Out { db, rises, eases, muted: false }"),
("assert_eq!((muted.out(), muted.quieter()), (Out::Muted, None));","assert_eq!(muted.quieter(), None);\n        // Up to the last step it's the same as what the owner hears.\n        let usual = read(rest).expect(\"it's right\").out();\n        assert_eq!(muted.out(), Out { muted: true, ..usual });"))
sub('crates/mac/examples/speakers.rs',("(false, None) => Out::Muted,","(false, None) => Out { muted: true, ..QUIET },"),
("""        (true, db) => Out::Aloud {
            db: db.unwrap_or(-24.0),
            rises: Duration::from_secs(1),
            eases: Duration::from_secs(1),
        },""","""        (true, db) => Out {
            db: db.unwrap_or(QUIET.db),
            ..QUIET
        },"""),
("out == Out::Muted && n.out","out.muted && n.out"),
("/// How long to play, whether","""const QUIET: Out = Out {
    db: -24.0,
    rises: Duration::from_secs(1),
    eases: Duration::from_secs(1),
    muted: false,
};

/// How long to play, whether"""),
("""    println!("given to device: ""","""    println!("would be given:     {:.1} dB at its loudest", db(n.would));
    println!("given to device: """))
sub('crates/dawai/src/open_song.rs',
("""    /// How far below the song's own level the device gets it, in dB. `Some(None)` is muted.
    pub level: Option<Option<f32>>,
    /// The loudest the song was so far, in dB, before that. Over 0 it's held to 0 first.
    pub loudest: Option<f32>,
""","""    pub sound: Option<Loudness>,
"""),
("""            level: speakers.map(Speakers::level),
            loudest: numbers.map(|n| 20.0 * n.song.log10()),
""","""            sound: speakers.map(Loudness::of),
"""),
("""impl Heard {
    /// Where in the song""","""impl Loudness {
    fn of(speakers: &Speakers) -> Loudness {
        let numbers = speakers.numbers();
        let db = |x: f32| (x > 0.0).then(|| 20.0 * x.log10());
        Loudness {
            level: speakers.level(),
            is_muted: speakers.is_muted(),
            song: db(numbers.song),
            would_be: db(numbers.would),
            given: db(numbers.out),
            after_play: numbers.after_play.map(db).to_vec(),
        }
    }
}

impl Heard {
    /// Where in the song"""),
("impl Moves {","""/// How loud it's been, in dB, where 0 is the most a device can play. `None` is silent.
#[derive(Clone, Debug, PartialEq)]
pub struct Loudness {
    /// What the song is turned down by.
    pub level: f32,
    pub is_muted: bool,
    /// The song at its loudest, before anything is done to it. Over 0 it's held to 0 first.
    pub song: Option<f32>,
    /// The loudest the device was given, or would have been if it weren't muted. What nobody pressed Play for in the window
    /// isn't in it.
    pub would_be: Option<f32>,
    /// The loudest the device was given.
    pub given: Option<f32>,
    /// As `would_be`, since it last began to play, jumped or had another rate: in each tenth of the first two seconds.
    pub after_play: Vec<Option<f32>>,
}

impl Moves {"""))
sub('crates/dawai/src/lib.rs',("Health, Moves","Health, Loudness, Moves"))
sub('crates/dawai/src/outside.rs',("                level,\n                loudest,\n","                sound,\n"),
("""                "level_db": match level {
                    None => "not known".into(),
                    Some(None) => "muted".into(),
                    Some(Some(db)) => json!(db),
                },
                // Before that level, and before what's over 0 is held to it.
                "loudest_db": match loudest {
                    Some(db) if db == f32::NEG_INFINITY => "silent so far".into(),
                    loudest => or_not_known(loudest),
                },
""","""                "sound": or_not_known(sound.map(loudness)),
"""),
("fn or_not_known(","""fn loudness(sound: Loudness) -> Value {
    let db = |x: Option<f32>| match x {
        Some(db) => json!((f64::from(db) * 100.0).round() / 100.0),
        None => "silent".into(),
    };
    json!({
        "level_db": sound.level,
        "muted": sound.is_muted,
        "loudest_db": db(sound.song),
        "would_be_loudest_db": db(sound.would_be),
        "given_db": db(sound.given),
        "after_play_db": sound.after_play.into_iter().map(db).collect::<Vec<_>>(),
    })
}

fn or_not_known("""),
("use crate::{Health, Off,","use crate::{Health, Loudness, Off,"))
sub('crates/dawai/tests/outside.rs',("""        "level_db": "not known",
        "loudest_db": "not known",
""","""        "sound": "not known",
"""))
