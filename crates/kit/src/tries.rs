//! Runs one node on its own, for a test.
use crate::describe::{Def, Input, Moves, Runs, find, nodes};
use crate::engine::{Runner, SHOWS};
use crate::{Audio, SampleRate, Which};
use playing::Playing;
use std::sync::Arc;
use tempo::{Glide, Tempo};

mod playing;
mod tempo;

/// Samples in a second, unless a test says otherwise.
const RATE: f64 = 48_000.0;

/// Left and right at a time in seconds.
type Wave = Arc<dyn Fn(f64) -> [f32; 2] + Send + Sync>;
type Mover = Arc<dyn Fn(f64) -> f32 + Send + Sync>;

/// One node, set up to be heard. Each step gives a new one, so one setup can lead to several:
///
/// ```ignore
/// let quiet = Try::node("compressor").sound(0.05);
/// let pushed = quiet.trigger(1.0);
/// assert!(pushed.level() < quiet.level());
/// ```
///
/// It plays at 120 beats a minute, so a beat is half a second. A mistake in the test, such as a value out of range,
/// stops it and says so.
#[derive(Clone)]
pub struct Try {
    def: &'static Def,
    set: Vec<f32>,
    /// Which setting, from which beat, and to what.
    steps: Vec<(usize, f64, f32)>,
    moves: Vec<(usize, f32, Mover)>,
    entries: Vec<Vec<f32>>,
    /// Which recordings aren't there.
    without: Vec<String>,
    /// What plays in place of the test recording.
    recording: Option<Arc<Audio>>,
    sound: Option<Wave>,
    trigger: Option<Wave>,
    /// Which key, and for how many beats.
    note: Option<(f32, f64)>,
    /// Which pitch the note slides from.
    glides_from: Option<f32>,
    /// How many beats of the note have gone by when it begins to sound.
    partway: f64,
    /// Outside a Notes box, the beat on which the note begins, when it isn't there from the start.
    begins: Option<f64>,
    others: Option<f64>,
    /// For how many beats its voice played another note first.
    reused: Option<f64>,
    alone: bool,
    from: f64,
    bpm: f64,
    /// How the tempo moves, in order.
    glides: Vec<Glide>,
    /// Samples in a second.
    rate: f64,
    /// Which random numbers it gets. 0 is the usual ones.
    random: u32,
}

/// What came out: one of each for every sample.
pub struct Heard {
    /// The left side.
    pub sound: Vec<f32>,
    pub right: Vec<f32>,
    /// What a control gave. A slow one gives the same for a whole block.
    pub control: Vec<f32>,
    /// The last numbers it sent to its panel, in the order of `shows`.
    pub shown: [f32; SHOWS],
    /// The same, for every block.
    pub all_shown: Vec<[f32; SHOWS]>,
    /// The first sample of the block in which it said it had nothing left to play.
    pub finished: Option<usize>,
    /// Whether it said in every block that it will finish by itself, or had finished.
    pub will_finish: bool,
    /// Which beat was when.
    tempo: Tempo,
    /// Samples in a second.
    rate: f64,
}

impl Heard {
    /// The left side between two beats of the song.
    #[track_caller]
    fn part(&self, from: f64, to: f64) -> &[f32] {
        let sample = |beat: f64| self.tempo.sample(beat).round().max(0.0) as usize;
        let part = sample(from)..sample(to).min(self.sound.len());
        assert!(
            part.len() > 1,
            "nothing was played from beat {from} to {to}"
        );
        &self.sound[part]
    }

    /// How loud the left side is between two beats, as the ear adds it up: a steady level is itself, and a full tone 0.707.
    #[track_caller]
    pub fn loud(&self, from: f64, to: f64) -> f32 {
        let part = self.part(from, to);
        (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
    }

    /// The pitch of the left side between two beats, from how often it rises through 0. Only for a sound that does so once
    /// in each cycle.
    #[track_caller]
    pub fn hz(&self, from: f64, to: f64) -> f32 {
        let part = self.part(from, to);
        // Where between two samples it crosses, so that a short stretch is enough.
        let rises: Vec<_> = (1..part.len())
            .filter(|i| part[i - 1] < 0.0 && part[*i] >= 0.0)
            .map(|i| i as f64 - (part[i] / (part[i] - part[i - 1])) as f64)
            .collect();
        let [first, .., last] = rises[..] else {
            panic!("there's no tone from beat {from} to {to}")
        };
        (self.rate * (rises.len() - 1) as f64 / (last - first)) as f32
    }
}

/// Within 0.01 of each other.
#[track_caller]
pub fn assert_near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.01, "{a} is not near {b}");
}

/// A number, a switch or a choice, as a setting keeps it.
pub trait AsNumber {
    fn number(self) -> f32;
}

impl AsNumber for f32 {
    fn number(self) -> f32 {
        self
    }
}

impl AsNumber for bool {
    fn number(self) -> f32 {
        self as u8 as f32
    }
}

impl Try {
    /// Set up as its `test_with` says, with one entry in its list if it has one, and a held A3 if it takes notes.
    #[track_caller]
    pub fn node(id: &str) -> Self {
        let Some(def) = find(id) else {
            let all: Vec<_> = nodes().iter().map(|def| def.id).collect();
            if all.is_empty() {
                panic!("there are no nodes in this test. Put `use nodes as _;` at its top");
            }
            panic!("there's no node \"{id}\". There are: {}", all.join(", "));
        };
        let mut new = Try {
            def,
            set: def.settings.iter().map(|s| s.start).collect(),
            steps: vec![],
            moves: vec![],
            entries: vec![],
            without: vec![],
            recording: None,
            sound: None,
            trigger: None,
            note: def.takes(Input::Notes).then_some((57.0, f64::MAX)),
            glides_from: None,
            partway: 0.0,
            begins: None,
            others: None,
            reused: None,
            alone: false,
            from: 0.0,
            bpm: 120.0,
            glides: vec![],
            rate: RATE,
            random: 0,
        };
        for (id, value) in def.test_with {
            new = new.set(id, value());
        }
        if def.list.is_some() {
            new.entry(&[])
        } else {
            new
        }
    }

    #[track_caller]
    fn place(&self, id: &str) -> usize {
        let settings = self.def.settings;
        settings.iter().position(|s| s.id == id).unwrap_or_else(|| {
            let all: Vec<_> = settings.iter().map(|s| s.id).collect();
            panic!(
                "{} has no setting \"{id}\". It has: {}",
                self.def.id,
                all.join(", ")
            )
        })
    }

    #[track_caller]
    fn checked(&self, id: &str, x: impl AsNumber) -> (usize, f32) {
        let (place, x) = (self.place(id), x.number());
        if let Err(wrong) = self.def.settings[place].check(x) {
            panic!("{}: {wrong}", self.def.id);
        }
        (place, x)
    }

    /// `.set("cycle", 2.0)`, `.set("shape", Shape::Saw)`, `.set("hold", true)`.
    #[track_caller]
    pub fn set(&self, id: &str, x: impl AsNumber) -> Self {
        let (place, x) = self.checked(id, x);
        let mut new = self.clone();
        new.set[place] = x;
        new
    }

    /// The same, from this beat on, as automation would.
    #[track_caller]
    pub fn then(&self, beat: f64, id: &str, x: impl AsNumber) -> Self {
        let (place, x) = self.checked(id, x);
        let mut new = self.clone();
        new.steps.push((place, beat, x));
        new.steps.sort_by(|a, b| a.1.total_cmp(&b.1));
        new
    }

    /// Connects a control to a setting. `f` is what it gives, from -1 to 1, at a time in seconds. The amount is as it's
    /// written in a song: 7 for 7 semitones, 2 for "x2".
    #[track_caller]
    pub fn moves(
        &self,
        id: &str,
        amount: f32,
        f: impl Fn(f64) -> f32 + Send + Sync + 'static,
    ) -> Self {
        let place = self.place(id);
        let Some(amount) = self.def.settings[place].amount(amount) else {
            panic!(
                "{}: {id} can't be moved by {amount}. Either it can only be set, or a \"times\" isn't above 0",
                self.def.id
            );
        };
        let mut new = self.clone();
        new.moves.push((place, amount, Arc::new(f)));
        new
    }

    /// Adds an entry to its list. What isn't given is as the list says it starts.
    #[track_caller]
    pub fn entry(&self, with: &[(&str, f32)]) -> Self {
        let Some(list) = &self.def.list else {
            panic!("{} has no list", self.def.id)
        };
        for (id, x) in with {
            match list.each.iter().find(|s| s.id == *id).map(|s| s.check(*x)) {
                Some(Ok(())) => {}
                Some(Err(wrong)) => panic!("{}: {wrong}", self.def.id),
                None => panic!("{}: an entry in {} has no \"{id}\"", self.def.id, list.id),
            }
        }
        let given = |id| with.iter().find(|w| w.0 == id).map(|w| w.1);
        let mut new = self.clone();
        new.entries.push(
            list.each
                .iter()
                .map(|s| given(s.id).unwrap_or(s.start))
                .collect(),
        );
        new
    }

    /// Empties its list.
    pub fn no_entries(&self) -> Self {
        Try {
            entries: vec![],
            ..self.clone()
        }
    }

    /// Takes away the recording that a `Sample` is given for the test, in a setting or in a list. It's then as if it were
    /// still loading.
    #[track_caller]
    pub fn no_sample(&self, id: &str) -> Self {
        let listed = self
            .def
            .list
            .iter()
            .flat_map(|list| list.each)
            .any(|s| s.id == id);
        if !listed {
            self.place(id);
        }
        let mut new = self.clone();
        new.without.push(id.into());
        new
    }

    /// Every `Sample` is this recording, in place of the test one: a short slice, or one that loops. `rate` is its own.
    pub fn recording(&self, recording: Audio) -> Self {
        Try {
            recording: Some(Arc::new(recording)),
            ..self.clone()
        }
    }

    /// The same level coming in all the time, for when only loudness matters.
    #[track_caller]
    pub fn sound(&self, level: f32) -> Self {
        self.wave(move |_| level)
    }

    /// Any sound coming in, given a time in seconds.
    #[track_caller]
    pub fn wave(&self, f: impl Fn(f64) -> f32 + Send + Sync + 'static) -> Self {
        self.stereo(move |t| [f(t); 2])
    }

    /// The same, with its own left and right.
    #[track_caller]
    pub fn stereo(&self, f: impl Fn(f64) -> [f32; 2] + Send + Sync + 'static) -> Self {
        self.must_take(Input::Sound);
        Try {
            sound: Some(Arc::new(f)),
            ..self.clone()
        }
    }

    /// Something connected to the trigger, always at this level.
    #[track_caller]
    pub fn trigger(&self, level: f32) -> Self {
        self.trigger_wave(move |_| level)
    }

    /// Any sound connected to the trigger, given a time in seconds: a kick's rhythm, for one.
    #[track_caller]
    pub fn trigger_wave(&self, f: impl Fn(f64) -> f32 + Send + Sync + 'static) -> Self {
        self.must_take(Input::Trigger);
        Try {
            trigger: Some(Arc::new(move |t| [f(t); 2])),
            ..self.clone()
        }
    }

    #[track_caller]
    fn must_take(&self, input: Input) {
        let Def { id, takes, .. } = self.def;
        assert!(
            self.def.takes(input),
            "{id} can't be given a {input:?}. It takes {takes:?}"
        );
    }

    /// Puts it in a Notes box, where this key is held for so many beats. A node that runs `Once` hears the note from
    /// outside.
    pub fn note(&self, key: f32, beats: f64) -> Self {
        Try {
            note: Some((key, beats)),
            ..self.clone()
        }
    }

    /// The note's pitch slides from this one to its own key over the first tenth of a second.
    pub fn glides_from(&self, pitch: f32) -> Self {
        Try {
            glides_from: Some(pitch),
            ..self.clone()
        }
    }

    /// The song starts this many beats into the note, and plays the rest of it.
    pub fn partway(&self, beats: f64) -> Self {
        Try {
            partway: beats,
            ..self.clone()
        }
    }

    /// Outside a Notes box, and the note begins at this beat of the song. The node is already running when it comes,
    /// as in the engine. Inside a box a node starts with its note, so there's no hearing what it does before one.
    pub fn note_begins(&self, beat: f64) -> Self {
        Try {
            begins: Some(beat),
            ..self.clone()
        }
    }

    /// Starts the song from this beat.
    pub fn jump_to(&self, beat: f64) -> Self {
        Try {
            from: beat,
            ..self.clone()
        }
    }

    pub fn bpm(&self, bpm: f64) -> Self {
        Try {
            bpm,
            ..self.clone()
        }
    }

    /// The tempo goes to this many beats a minute, evenly from the first beat to the second. With the same beat twice, it
    /// steps there: `.bpm_to(4.0, 90.0, 4.0)`. Give them in order. `.play`, `.then` and `loud` still count in beats.
    pub fn bpm_to(&self, from: f64, bpm: f64, to: f64) -> Self {
        let mut new = self.clone();
        new.glides.push(Glide { from, bpm, to });
        new
    }

    /// Runs it at this many samples a second. It's 48,000 otherwise. The test recording then has another rate too, so a
    /// node can't take that one for granted either.
    pub fn rate(&self, rate: f64) -> Self {
        Try {
            rate,
            ..self.clone()
        }
    }

    /// Gives it other random numbers, as another note would get, with all else the same. Each `which` has its own, and 0
    /// is the usual ones.
    pub fn random(&self, which: u32) -> Self {
        Try {
            random: which,
            ..self.clone()
        }
    }

    /// The voice has just played another note for this many beats, with other settings, and was cleared.
    pub fn reused(&self, beats: f64) -> Self {
        Try {
            reused: Some(beats),
            ..self.clone()
        }
    }

    /// Seven more notes start this many beats after the one that's heard, or before it if that's below 0. Each has its
    /// own settings, sound and key.
    pub fn others_start(&self, beat: f64) -> Self {
        Try {
            others: Some(beat),
            ..self.clone()
        }
    }

    /// Runs it as one voice, not as one of eight.
    pub fn alone(&self) -> Self {
        Try {
            alone: true,
            ..self.clone()
        }
    }

    /// Whether it's inside a Notes box.
    fn in_box(&self) -> bool {
        self.note.is_some() && self.def.runs == Runs::Either && self.begins.is_none()
    }

    /// Plays this many beats.
    #[track_caller]
    pub fn play(&self, beats: f64) -> Heard {
        let rate = SampleRate(self.rate as f32);
        match self.def.eight {
            Some(eight) if !self.alone => self.play_on(&mut *eight(rate), beats),
            _ => self.play_on(&mut *(self.def.one)(rate), beats),
        }
    }

    #[track_caller]
    fn play_on<const V: usize>(&self, runner: &mut dyn Runner<V>, beats: f64) -> Heard {
        if let Some(beats) = self.reused {
            let key = self.note.map_or(57.0, |note| note.0) + 19.0;
            let mut before = self.note(key, 0.4);
            for (place, s) in self
                .def
                .settings
                .iter()
                .enumerate()
                .filter(|(_, s)| s.unit.moves() != Moves::Never)
            {
                before.steps.push((place, self.from + 0.2, s.at_place(0.5)));
            }
            before.steps.sort_by(|a, b| a.1.total_cmp(&b.1));
            Playing::new(&before).blocks(runner, beats);
            runner.clear_voices(Which::ALL);
        }
        let heard = Playing::new(self).blocks(runner, beats);
        // Some nodes copy a filter for a moment while they run. Only what's there at the end counts.
        #[cfg(debug_assertions)]
        crate::sound::Left::take();
        heard
    }

    /// What a control gives at this beat, playing from the start.
    #[track_caller]
    pub fn control_at_beat(&self, beat: f64) -> f32 {
        self.play((beat - self.from).max(0.001))
            .control
            .last()
            .copied()
            .unwrap_or(0.0)
    }

    /// Where the sound's level is after four beats.
    #[track_caller]
    pub fn level(&self) -> f32 {
        self.play(4.0).sound.last().map_or(0.0, |x| x.abs())
    }
}
