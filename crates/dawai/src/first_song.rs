//! The song that opens the first time: what the owner heard first and liked, made by the song's own steps.
//!
//! It's written once, into the person's folder of songs. So changing it here only changes what new people get. It has no
//! recordings, and no automation: until #108, turning a knob that automation moves would do nothing.
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use time::Ticks;

/// What it's called.
pub const FIRST: &str = "First song";

const BPM: f64 = 126.0;

/// Its parts, by the beat they begin on. Two minutes in all.
const INTRO: f64 = 0.0;
const MAIN: f64 = 32.0;
const QUIET: f64 = 160.0;
const BACK: f64 = 192.0;
const END: f64 = 240.0;
const OVER: f64 = 256.0;

/// Where a note is in its clip, how long it is, its pitch and how hard it's played.
type Note = (f64, f64, i64, i64);

type Fields<'a> = &'a [(&'a str, Value)];

/// Puts it in a new song.
pub fn first_song(song: &mut Song) -> Result<(), String> {
    let mut to = Making { song };
    let tempo = to.song.records().of(Kind::Tempo).map(|(id, _)| id).next();
    let tempo = tempo.ok_or("a new song has a tempo")?;
    to.edit(vec![
        Step::set(tempo, "bpm", BPM),
        Step::set(Id::SONG, "name", FIRST),
    ])?;
    for (name, at) in [
        ("Intro", INTRO),
        ("Main", MAIN),
        ("Quiet", QUIET),
        ("Back", BACK),
        ("End", END),
    ] {
        to.make(Kind::Section, &[("name", name.into()), ("at", beats(at))])?;
    }

    // The drums. Hats and a clap come here, each on a track of its own, once there's a noise node (#295).
    let kick = to.track("Kick", 1)?;
    let hits = [("until", "The end".into()), ("velocity", 60.0.into())];
    let kit = to.node(kick, "notes", "Kit", &hits)?;
    let drum = [
        ("tune", 47.0.into()),
        ("punch", 24.0.into()),
        ("tail", 450.0.into()),
        ("level", (-5.0).into()),
    ];
    let drum = to.node(kit, "kick", "Kick", &drum)?;
    to.sound(drum, kit, "out")?;
    to.sound(kit, to.own(kick, Part::Mute)?, "sound")?;
    let four = [0.0, 1.0, 2.0, 3.0].map(|at| (at, 0.96, 36, 127));
    to.clip(kick, "Four", (INTRO, QUIET), 4.0, 0.0, &four)?;
    to.clip(kick, "Four", (BACK, OVER), 4.0, 0.0, &four)?;

    // The bass answers the kick, and dips under it.
    let bass = to.track("Bass", 2)?;
    let one = [("play", "Mono".into()), ("release", 40.0.into())];
    let (synth, low) = to.synth(bass, &[0.0], 140.0, 26.0, &one)?;
    to.ducked(bass, synth, kick)?;
    let line = [
        (0.5, 0.22, 33, 100),
        (0.75, 0.22, 33, 80),
        (1.5, 0.22, 33, 110),
        (2.75, 0.22, 36, 90),
        (3.5, 0.22, 33, 110),
        (4.5, 0.22, 33, 100),
        (4.75, 0.22, 33, 80),
        (5.5, 0.22, 33, 110),
        (6.75, 0.22, 31, 90),
        (7.5, 0.22, 40, 110),
    ];
    to.clip(bass, "Answer", (INTRO, QUIET), 8.0, 0.0, &line)?;
    to.clip(bass, "Answer", (BACK, END), 8.0, 0.0, &line)?;

    // One short minor chord, off the beat.
    let chord = to.track("Chord", 5)?;
    let short = [("release", 90.0.into()), ("voices", 8i64.into())];
    let (synth, high) = to.synth(chord, &[-0.07, 0.07], 320.0, 30.0, &short)?;
    to.ducked(chord, synth, kick)?;
    to.set_level(chord, "level", -5.0)?;
    let hits = [(1.5, 57), (4.75, 57), (9.5, 57), (12.75, 55)];
    let hits = hits.map(|(at, root)| [0, 3, 7, 10].map(|up| (at, 0.35, root + up, 95)));
    let hits = hits.as_flattened();
    to.clip(chord, "Off the beat", (MAIN, OVER), 16.0, 0.0, hits)?;
    // It opens and closes slowly, so it's never quite the same twice.
    let slow = to.node(chord, "lfo", "Slow", &[("cycle", 32.0.into())])?;
    to.moves(slow, high, "cutoff", 5.0)?;

    // The same clip again, three quarters of a beat later and softer.
    let echo = to.track("Echo", 6)?;
    let (synth, far) = to.synth(echo, &[0.0], 420.0, 24.0, &short)?;
    to.ducked(echo, synth, kick)?;
    to.set_level(echo, "level", -12.0)?;
    to.set_level(echo, "pan", 35.0)?;
    to.clip(echo, "Off the beat, later", (MAIN, OVER), 16.0, 15.25, hits)?;

    // One knob opens the bass and the chords, by way of another that only opens the chords.
    let energy = to.node(Id::SONG, "macro", "Energy", &[("value", 40.0.into())])?;
    let bright = to.node(Id::SONG, "macro", "Bright", &[])?;
    to.moves(energy, bright, "value", 100.0)?;
    to.moves(energy, low, "cutoff", 12.0)?;
    to.moves(bright, high, "cutoff", 26.0)?;
    to.moves(bright, far, "cutoff", 26.0)?;

    // Clips can't be launched yet, but there's something to see there.
    for (row, name) in [(1.0, "Main"), (2.0, "Quiet")] {
        let row = to.make(Kind::Row, &[("name", name.into()), ("order", row.into())])?;
        if name == "Main" {
            to.in_row(kick, "Four", row, 4.0, &four)?;
            to.in_row(bass, "Answer", row, 8.0, &line)?;
        }
        to.in_row(chord, "Off the beat", row, 16.0, hits)?;
    }
    Ok(())
}

fn beats(x: f64) -> Value {
    Ticks::from_quarters(x).into()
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

    /// They're in the order they're made in.
    fn track(&mut self, name: &str, colour: i64) -> Result<Id, String> {
        let order = self.song.records().of(Kind::Track).count() as f64;
        let (track, steps) = self.song.new_track(name, colour, order);
        self.edit(steps)?;
        Ok(track)
    }

    fn own(&self, track: Id, part: Part) -> Result<Id, String> {
        let own = self.song.records().own_node(track, part);
        own.ok_or_else(|| "a track has nodes of its own".into())
    }

    fn set_level(&mut self, track: Id, setting: &str, to: f64) -> Result<(), String> {
        let level = self.own(track, Part::Level)?;
        self.edit(vec![Step::set(level, format!("set.{setting}"), to)])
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

    /// A box with one or more saws through a filter that opens with each note. Gives the box and its filter.
    fn synth(
        &mut self,
        track: Id,
        saws: &[f64],
        cutoff: f64,
        opens: f64,
        more: Fields,
    ) -> Result<(Id, Id), String> {
        let synth = self.node(track, "notes", "Synth", more)?;
        let set = [("cutoff", cutoff.into()), ("resonance", 35.0.into())];
        let filter = self.node(synth, "filter", "Filter", &set)?;
        // Together they're as loud as one.
        let level = -9.0 - 10.0 * (saws.len() as f64).log10();
        for tune in saws {
            let set = [("tune", (*tune).into()), ("level", level.into())];
            let saw = self.node(synth, "saw", "Saw", &set)?;
            self.sound(saw, filter, "sound")?;
        }
        let falls = [("attack", 1.0.into()), ("decay", 220.0.into())];
        let envelope = self.node(synth, "envelope", "Opens", &falls)?;
        self.moves(envelope, filter, "cutoff", opens)?;
        self.sound(filter, synth, "out")?;
        Ok((synth, filter))
    }

    /// Sends it on to the track's mute, turned down each time the kick hits, also while the kick is muted.
    fn ducked(&mut self, track: Id, from: Id, kick: Id) -> Result<(), String> {
        let set = [
            ("threshold", (-34.0).into()),
            ("ratio", 8.0.into()),
            ("attack", 1.0.into()),
            ("release", 110.0.into()),
        ];
        let duck = self.node(track, "compressor", "Dips under the kick", &set)?;
        self.sound(from, duck, "sound")?;
        self.sound(duck, self.own(track, Part::Mute)?, "sound")?;
        let kick = [
            ("from", kick.into()),
            ("tap", "raw".into()),
            ("to", duck.into()),
            ("into", "trigger".into()),
        ];
        self.make(Kind::Cable, &kick).map(drop)
    }

    /// On the timeline, from one beat to another. `round` is how long it is before it comes round again, and `from` how far
    /// into that it begins.
    fn clip(
        &mut self,
        track: Id,
        name: &str,
        (at, until): (f64, f64),
        round: f64,
        from: f64,
        notes: &[Note],
    ) -> Result<(), String> {
        let clip = [
            ("in", track.into()),
            ("name", name.into()),
            ("loop", beats(round)),
            ("from", beats(from)),
            ("at", beats(at)),
            ("for", beats(until - at)),
        ];
        let clip = self.make(Kind::Clip, &clip)?;
        self.notes(clip, notes)
    }

    fn in_row(
        &mut self,
        track: Id,
        name: &str,
        row: Id,
        round: f64,
        notes: &[Note],
    ) -> Result<(), String> {
        let clip = [
            ("in", track.into()),
            ("name", name.into()),
            ("loop", beats(round)),
            ("from", beats(0.0)),
            ("row", row.into()),
        ];
        let clip = self.make(Kind::Clip, &clip)?;
        self.notes(clip, notes)
    }

    fn notes(&mut self, clip: Id, notes: &[Note]) -> Result<(), String> {
        let mut steps = vec![];
        for (at, len, pitch, vel) in notes {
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
