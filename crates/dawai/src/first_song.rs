//! The song that opens the first time: the one the owner heard first and liked, made by the song's own steps. The
//! instruments architect worked out its settings, on #380.
//!
//! Until dawai can save songs (#326), it's made again each time and nobody keeps it. After that it's written once, into the
//! person's folder of songs, so changing it here only changes what new people get. It has no
//! recordings, and no automation: until #108, turning a knob that automation moves would do nothing.
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use time::Ticks;

/// What it's called.
pub const FIRST: &str = "First song";

const BPM: f64 = 126.0;

/// Where a note is in its clip, how long it is, its pitch and how hard it's played.
type Note = (f64, f64, i64, i64);

type Fields<'a> = &'a [(&'a str, Value)];

/// What a track plays: what the clip is called, how many beats until it comes round again, and its notes.
struct Plays {
    name: &'static str,
    round: f64,
    notes: Vec<Note>,
}

/// The knobs that move more than one track.
struct Knobs {
    /// Opens the filters.
    energy: Id,
    /// Makes the drums longer and louder.
    air: Id,
    /// How far the others dip under the kick.
    pump: Id,
}

/// Puts it in a new song. It's 64 bars, which is two minutes.
pub fn first_song(song: &mut Song, name: &str) -> Result<(), String> {
    let mut to = Making { song };
    let tempo = to.song.records().of(Kind::Tempo).map(|(id, _)| id).next();
    let tempo = tempo.ok_or("a new song has a tempo")?;
    to.edit(vec![
        Step::set(tempo, "bpm", BPM),
        Step::set(Id::SONG, "name", name),
    ])?;
    for (name, bar) in [
        ("Start", 1),
        ("Main", 17),
        ("Quiet", 33),
        ("Back", 41),
        ("End", 57),
    ] {
        to.make(
            Kind::Section,
            &[("name", name.into()), ("at", bar_line(bar))],
        )?;
    }
    let mut knob = |name, at: f64| to.node(Id::SONG, "macro", name, &[("value", at.into())]);
    let knobs = Knobs {
        energy: knob("Energy", 40.0)?,
        air: knob("Air", 50.0)?,
        pump: knob("Pump", 60.0)?,
    };

    let kick = kick(&mut to)?;
    // Each track, with the bars it plays in: from the start of one to the start of another.
    let tracks: [(Id, Plays, &[(i32, i32)]); 7] = [
        (kick, four_to_the_floor(), &[(1, 33), (41, 61)]),
        (
            drums(&mut to, &knobs)?,
            hats_and_claps(),
            &[(3, 33), (41, 61)],
        ),
        (bass(&mut to, &knobs, kick)?, answer(), &[(1, 33), (37, 59)]),
        (chord(&mut to, &knobs, kick)?, off_the_beat(), &[(9, 65)]),
        (echo(&mut to, &knobs, kick)?, repeats(), &[(9, 65)]),
        (metal(&mut to)?, struck(), &[(17, 33), (41, 61)]),
        // Between short chords there would be nothing at all while neither the kick nor the bass plays.
        (
            held(&mut to, &knobs, kick)?,
            one_chord_a_bar(),
            &[(33, 41), (57, 65)],
        ),
    ];
    for (track, plays, places) in &tracks {
        for (from, until) in *places {
            let long = beats(f64::from(until - from) * 4.0);
            let place = [("at", bar_line(*from)), ("for", long)];
            to.clip(*track, plays, &place)?;
        }
    }
    // Clips can't be launched yet, but there's something to see there.
    let rows: [(f64, &str, &[usize]); 3] = [
        (1.0, "Start", &[0, 2]),
        (2.0, "Main", &[0, 1, 2, 3, 4, 5]),
        (3.0, "Quiet", &[3, 4, 6]),
    ];
    for (order, name, play) in rows {
        let row = to.make(Kind::Row, &[("name", name.into()), ("order", order.into())])?;
        for (track, plays, _) in play.iter().filter_map(|n| tracks.get(*n)) {
            to.clip(*track, plays, &[("row", row.into())])?;
        }
    }
    // Last, because what a noise sounds like goes by its node's number, and these would move the numbers of all after them.
    for (name, row, note) in [("Kick drum", "Kick", 36), ("Clap", "Clap", 39)] {
        let records = to.song.records();
        let found = records
            .of(Kind::Node)
            .map(|(id, _)| id)
            .find(|id| records.name(*id) == Some(name));
        let the_box = found.ok_or("its Notes box is there")?;
        to.row(the_box, row, note)?;
    }
    Ok(())
}

// What the tracks play.

fn four_to_the_floor() -> Plays {
    let notes = [0.0, 1.0, 2.0, 3.0].map(|at| (at, 0.25, 36, 127));
    Plays {
        name: "Four to the floor",
        round: 4.0,
        notes: notes.into(),
    }
}

fn hats_and_claps() -> Plays {
    let hats = (0..16i64).filter(|i| i % 4 != 2);
    let hats = hats.map(|i| (i as f64 / 4.0, 0.2, 42, 60 + 20 * (i % 3)));
    let open = [0.5, 1.5, 2.5, 3.5].map(|at| (at, 0.6, 46, 100));
    let claps = [(1.0, 0.65, 39, 110), (3.0, 0.65, 39, 120)];
    Plays {
        name: "Hats and claps",
        round: 4.0,
        notes: hats.chain(open).chain(claps).collect(),
    }
}

/// It answers the kick.
fn answer() -> Plays {
    let notes = [
        (0.5, 33, 100),
        (0.75, 33, 80),
        (1.5, 33, 110),
        (2.75, 36, 90),
        (3.5, 33, 110),
        (4.5, 33, 100),
        (4.75, 33, 80),
        (5.5, 33, 110),
        (6.75, 31, 90),
        (7.5, 40, 110),
    ];
    let notes = notes.map(|(at, pitch, vel)| (at, 0.22, pitch, vel));
    Plays {
        name: "Answer",
        round: 8.0,
        notes: notes.into(),
    }
}

/// One short minor chord.
fn off_the_beat() -> Plays {
    let hits = [(1.5, 57), (4.75, 57), (9.5, 57), (12.75, 55)];
    let hits = hits.map(|(at, root)| minor(at, 0.35, root, 95));
    Plays {
        name: "Off the beat",
        round: 16.0,
        notes: hits.concat(),
    }
}

/// The last chord of each four bars, again and again, and softer each time.
fn repeats() -> Plays {
    let hits = [
        (12.75, 0.35, 95),
        (13.5, 0.35, 82),
        (14.25, 0.35, 71),
        (15.0, 0.35, 62),
        (15.75, 0.25, 53),
    ];
    let hits = hits.map(|(at, len, vel)| minor(at, len, 55, vel));
    Plays {
        name: "Repeats",
        round: 16.0,
        notes: hits.concat(),
    }
}

/// The same chords as the short ones, one after the other with nothing between.
fn one_chord_a_bar() -> Plays {
    let bars = [(0.0, 57), (4.0, 57), (8.0, 57), (12.0, 55)];
    let bars = bars.map(|(at, root)| minor(at, 4.0, root, 80));
    Plays {
        name: "Held",
        round: 16.0,
        notes: bars.concat(),
    }
}

fn minor(at: f64, len: f64, root: i64, vel: i64) -> [Note; 4] {
    [0, 3, 7, 10].map(|up| (at, len, root + up, vel))
}

fn struck() -> Plays {
    let notes = [
        (2.25, 2.5, 60, 100),
        (6.75, 0.24, 63, 70),
        (7.0, 2.5, 60, 50),
    ];
    Plays {
        name: "Struck",
        round: 12.0,
        notes: notes.into(),
    }
}

// The tracks.

/// A box that only this note plays, more softly the softer it is.
fn drum(note: i64) -> Vec<(&'static str, Value)> {
    vec![
        ("lowest", note.into()),
        ("highest", note.into()),
        ("velocity", 60.0.into()),
    ]
}

fn kick(to: &mut Making) -> Result<Id, String> {
    let track = to.track("Kick", 1, &[("level", (-1.0).into())])?;
    let the_box = [drum(36), vec![("until", "The end".into())]].concat();
    let the_box = to.node(track, "notes", "Kick drum", &the_box)?;
    // The second is three times as high and much softer, so it can also be heard on small speakers.
    for (name, tune, level) in [("Kick", 47.0, -4.0), ("Bite", 141.0, -21.6)] {
        let tone = [
            ("tune", tune.into()),
            ("punch", 38.0.into()),
            ("tail", 370.0.into()),
            ("level", level.into()),
        ];
        let tone = to.node(the_box, "kick", name, &tone)?;
        to.sound(tone, the_box, "out")?;
    }
    to.to_mute(the_box, track)?;
    Ok(track)
}

fn drums(to: &mut Making, knobs: &Knobs) -> Result<Id, String> {
    let track = to.track("Drums", 3, &[])?;
    let shape = |decay: f64, release: f64| {
        vec![
            ("attack", 0.1.into()),
            ("decay", decay.into()),
            ("sustain", 0.0.into()),
            ("release", release.into()),
        ]
    };
    for (name, note, decay, level, longer) in [
        ("Hat", 42i64, 33.0, -21.5, 2.5),
        ("Open hat", 46, 180.0, -27.5, 2.0),
    ] {
        let set = [drum(note), shape(decay, 20.0)].concat();
        let the_box = to.node(track, "notes", name, &set)?;
        to.row(the_box, name, note)?;
        let hiss = to.node(the_box, "noise", "Hiss", &[("level", level.into())])?;
        let highs = [("kind", "High".into()), ("cutoff", 7_000.0.into())];
        let highs = to.node(the_box, "filter", "Highs", &highs)?;
        to.sound(hiss, highs, "sound")?;
        to.sound(highs, the_box, "out")?;
        to.to_mute(the_box, track)?;
        to.moves(knobs.air, hiss, "level", 11.0)?;
        to.moves(knobs.air, the_box, "decay", longer)?;
    }

    let set = [drum(39), shape(125.0, 60.0)].concat();
    let clap = to.node(track, "notes", "Clap", &set)?;
    let band = [
        ("kind", "Band".into()),
        ("cutoff", 1_600.0.into()),
        ("resonance", 20.0.into()),
    ];
    let band = to.node(clap, "filter", "Band", &band)?;
    // Three hands, a moment apart, and then the room.
    for (name, attack, up) in [
        ("Hand 1", 0.1, 58.0),
        ("Hand 2", 11.0, 60.0),
        ("Hand 3", 22.0, 62.0),
    ] {
        let hand = to.node(clap, "noise", name, &[("level", (-60.0).into())])?;
        let falls = [("attack", attack.into()), ("decay", 60.0.into())];
        let falls = to.node(clap, "envelope", &format!("{name} claps"), &falls)?;
        to.moves(falls, hand, "level", up)?;
        to.sound(hand, band, "sound")?;
    }
    let room = to.node(clap, "noise", "Room", &[("level", (-16.0).into())])?;
    to.sound(room, band, "sound")?;
    to.sound(band, clap, "out")?;
    to.to_mute(clap, track)?;
    to.moves(knobs.air, room, "level", 8.0)?;
    to.moves(knobs.air, clap, "decay", 2.0)?;
    Ok(track)
}

fn bass(to: &mut Making, knobs: &Knobs, kick: Id) -> Result<Id, String> {
    let track = to.track("Bass", 5, &[])?;
    let one = [("play", "Mono".into()), ("release", 40.0.into())];
    let voice = to.node(track, "notes", "Bass synth", &one)?;
    let filter = to.opens(voice, 140.0, 26.0)?;
    let saw = to.node(voice, "saw", "Saw", &[("level", (-9.0).into())])?;
    to.sound(saw, filter, "sound")?;
    to.moves(knobs.energy, filter, "cutoff", 18.0)?;
    to.ducked(voice, track, kick, knobs)?;
    Ok(track)
}

fn chord(to: &mut Making, knobs: &Knobs, kick: Id) -> Result<Id, String> {
    let track = to.track("Chord", 7, &[("level", (-3.0).into())])?;
    stabs(to, track, "Chord synth", 60.0, knobs, kick)?;
    Ok(track)
}

/// The same sound as the chord, wider.
fn echo(to: &mut Making, knobs: &Knobs, kick: Id) -> Result<Id, String> {
    let track = to.track("Echo", 6, &[("level", (-4.5).into())])?;
    stabs(to, track, "Echo synth", 90.0, knobs, kick)?;
    Ok(track)
}

fn stabs(
    to: &mut Making,
    track: Id,
    name: &str,
    wide: f64,
    knobs: &Knobs,
    kick: Id,
) -> Result<(), String> {
    let short = [("release", 90.0.into()), ("voices", 8i64.into())];
    let voices = to.node(track, "notes", name, &short)?;
    let filter = to.opens(voices, 320.0, 30.0)?;
    saws(to, voices, filter, 0.07, wide)?;
    to.moves(knobs.energy, filter, "cutoff", 30.0)?;
    to.ducked(voices, track, kick, knobs)
}

/// Two saws, this far from the note in pitch and this far to each side.
fn saws(to: &mut Making, voices: Id, filter: Id, apart: f64, wide: f64) -> Result<(), String> {
    for (side, name) in [(-1.0, "Left"), (1.0, "Right")] {
        let saw = [("tune", (apart * side).into()), ("level", (-12.0).into())];
        let saw = to.node(voices, "saw", &format!("{name} saw"), &saw)?;
        let place = to.node(voices, "level", name, &[("pan", (wide * side).into())])?;
        to.sound(saw, place, "sound")?;
        to.sound(place, filter, "sound")?;
    }
    Ok(())
}

/// Soft and quiet, behind the others.
fn held(to: &mut Making, knobs: &Knobs, kick: Id) -> Result<Id, String> {
    let track = to.track("Pad", 9, &[("level", (-12.0).into())])?;
    let slow = [
        ("attack", 300.0.into()),
        ("sustain", 100.0.into()),
        ("release", 800.0.into()),
        ("voices", 8i64.into()),
    ];
    let voices = to.node(track, "notes", "Pad synth", &slow)?;
    let soft = to.node(voices, "filter", "Soft", &[("cutoff", 400.0.into())])?;
    to.sound(soft, voices, "out")?;
    saws(to, voices, soft, 0.06, 80.0)?;
    to.moves(knobs.energy, soft, "cutoff", 30.0)?;
    to.ducked(voices, track, kick, knobs)?;
    Ok(track)
}

/// A struck bar is a few tones that don't fit together. The kick node gives plain ones when it doesn't fall, but always at
/// the same pitch, so each of the two notes has a box of its own.
fn metal(to: &mut Making) -> Result<Id, String> {
    let track = to.track("Metal", 10, &[("pan", 35.0.into())])?;
    for (name, note, tones) in [
        ("Metal bar", 60, [523.0, 1_187.0, 1_733.0]),
        ("Higher metal bar", 63, [622.0, 1_412.0, 2_000.0]),
    ] {
        let set = [drum(note), vec![("until", "The end".into())]].concat();
        let the_box = to.node(track, "notes", name, &set)?;
        let rings = [
            ("Low tone", 1_100.0, -27.0),
            ("Middle tone", 650.0, -28.0),
            ("High tone", 450.0, -29.0),
        ];
        for (tune, (name, tail, level)) in tones.into_iter().zip(rings) {
            let tone = [
                ("tune", tune.into()),
                ("punch", 0.0.into()),
                ("tail", tail.into()),
                ("level", level.into()),
            ];
            let tone = to.node(the_box, "kick", name, &tone)?;
            to.sound(tone, the_box, "out")?;
        }
        to.to_mute(the_box, track)?;
    }
    Ok(track)
}

fn beats(x: f64) -> Value {
    Ticks::from_quarters(x).into()
}

/// The first is bar 1.
fn bar_line(bar: i32) -> Value {
    beats(f64::from(bar - 1) * 4.0)
}

/// The song while it's being made. Each of these is one edit.
struct Making<'a> {
    song: &'a mut Song,
}

impl Making<'_> {
    fn edit(&mut self, steps: Vec<Step>) -> Result<(), String> {
        let by = By::new(&Who::new("dawai"), 0, 1);
        self.song
            .edit(steps, by)
            .map(drop)
            .map_err(|no| no.to_string())
    }

    fn make(&mut self, kind: Kind, fields: Fields) -> Result<Id, String> {
        let id = self.song.new_id(kind);
        let fields = fields.iter().map(|(name, x)| (name.to_string(), x.clone()));
        self.edit(vec![Step::make(id, fields)])?;
        Ok(id)
    }

    /// They're in the order they're made in. `set` is on its own level.
    fn track(&mut self, name: &str, colour: i64, set: Fields) -> Result<Id, String> {
        let order = self.song.records().of(Kind::Track).count() as f64;
        let (track, steps) = self.song.new_track(name, colour, order);
        self.edit(steps)?;
        let level = self.own(track, Part::Level)?;
        let set = set
            .iter()
            .map(|(name, x)| Step::set(level, format!("set.{name}"), x.clone()));
        self.edit(set.collect())?;
        Ok(track)
    }

    fn own(&self, track: Id, part: Part) -> Result<Id, String> {
        let own = self.song.records().own_node(track, part);
        own.ok_or_else(|| "a track has nodes of its own".into())
    }

    fn to_mute(&mut self, from: Id, track: Id) -> Result<Id, String> {
        let mute = self.own(track, Part::Mute)?;
        self.sound(from, mute, "sound")
    }

    fn node(&mut self, holder: Id, is: &str, name: &str, set: Fields) -> Result<Id, String> {
        let set = set
            .iter()
            .map(|(name, x)| (format!("set.{name}"), x.clone()));
        let own = [
            ("in", holder.into()),
            ("is", is.into()),
            ("name", name.into()),
            ("on", true.into()),
        ];
        let own = own.map(|(name, x): (&str, Value)| (name.to_string(), x));
        let id = self.song.new_id(Kind::Node);
        self.edit(vec![Step::make(id, own.into_iter().chain(set))])?;
        Ok(id)
    }

    /// Gives this note a name in the box, so that it's drawn by that name.
    fn row(&mut self, the_box: Id, name: &str, note: i64) -> Result<Id, String> {
        let row = [
            ("in", the_box.into()),
            ("list", "rows".into()),
            ("order", 1.0.into()),
            ("set.name", name.into()),
            ("set.note", note.into()),
        ];
        self.make(Kind::Entry, &row)
    }

    fn sound(&mut self, from: Id, to: Id, into: &str) -> Result<Id, String> {
        let fields = [
            ("from", from.into()),
            ("to", to.into()),
            ("into", into.into()),
        ];
        self.make(Kind::Cable, &fields)
    }

    fn moves(&mut self, from: Id, to: Id, setting: &str, by: f64) -> Result<Id, String> {
        let fields = [
            ("from", from.into()),
            ("to", to.into()),
            ("into", setting.into()),
            ("amount", by.into()),
        ];
        self.make(Kind::Cable, &fields)
    }

    /// A filter in this box that opens with each note, and lets out what comes through.
    fn opens(&mut self, the_box: Id, cutoff: f64, by: f64) -> Result<Id, String> {
        let set = [("cutoff", cutoff.into()), ("resonance", 35.0.into())];
        let filter = self.node(the_box, "filter", "Filter", &set)?;
        let falls = [("attack", 1.0.into()), ("decay", 220.0.into())];
        let falls = self.node(the_box, "envelope", "Opens", &falls)?;
        self.moves(falls, filter, "cutoff", by)?;
        self.sound(filter, the_box, "out")?;
        Ok(filter)
    }

    /// Sends it on to the track's mute, turned down each time the kick hits, also while the kick is muted.
    fn ducked(&mut self, from: Id, track: Id, kick: Id, knobs: &Knobs) -> Result<(), String> {
        let set = [
            ("threshold", (-12.0).into()),
            ("ratio", 8.0.into()),
            ("attack", 1.0.into()),
            ("release", 90.0.into()),
        ];
        let duck = self.node(track, "compressor", "Duck", &set)?;
        self.sound(from, duck, "sound")?;
        self.to_mute(duck, track)?;
        let kick = [
            ("from", kick.into()),
            ("tap", "raw".into()),
            ("to", duck.into()),
            ("into", "trigger".into()),
        ];
        self.make(Kind::Cable, &kick)?;
        self.moves(knobs.pump, duck, "threshold", -26.0).map(drop)
    }

    /// `place`: on the timeline, or in a row.
    fn clip(&mut self, track: Id, plays: &Plays, place: Fields) -> Result<(), String> {
        let clip = [
            ("in", track.into()),
            ("name", plays.name.into()),
            ("loop", beats(plays.round)),
            ("from", beats(0.0)),
        ];
        let clip = self.make(Kind::Clip, &[&clip[..], place].concat())?;
        let mut steps = vec![];
        for (at, len, pitch, vel) in &plays.notes {
            let note: [(&str, Value); 5] = [
                ("in", clip.into()),
                ("at", beats(*at)),
                ("len", beats(*len)),
                ("pitch", (*pitch).into()),
                ("vel", (*vel).into()),
            ];
            steps.push(Step::make(self.song.new_id(Kind::Note), note));
        }
        self.edit(steps)
    }
}
