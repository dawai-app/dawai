//! A small song with players that move settings. The test says what each loop gives and when that comes. At 120 beats a minute in
//! 4/4, a bar is 3,840 ticks and 96,000 samples.
use super::{by, finds};
use players::{Gave, Moves, Setting, Stopped};
use song::{Id, Kind, Song, Step, Value, Who};
use stage::{Act, Ask, Ended, Landed, Mover, PlayerIs, PlayersSetting, Stage, Taker, When};
use time::Ticks;
use translator::Translator;

pub const BAR: i64 = 3_840;
pub const SAMPLES: i64 = 96_000;

pub struct Tried {
    pub stage: Stage,
    pub filter: Id,
    pub tracks: [Id; 2],
    pub clips: [Id; 2],
    /// One on each clip.
    pub players: [Id; 2],
}

pub fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

pub fn make(id: Id, fields: &[(&'static str, Value)]) -> Step {
    Step::make(id, fields.iter().cloned())
}

/// The cutoff goes from 100 Hz to 200 Hz in the first bar. In the arrangement, or in this clip.
pub fn curve(song: &mut Song, filter: Id, clip: Option<Id>) -> Vec<Step> {
    let curve = song.new_id(Kind::Curve);
    let mut fields = vec![("node", filter.into()), ("setting", "cutoff".into())];
    fields.extend(clip.map(|clip| ("in", clip.into())));
    let mut steps = vec![make(curve, &fields)];
    for (at, value) in [(0, 100.0), (BAR, 200.0)] {
        let fields = [
            ("in", curve.into()),
            ("at", time(at)),
            ("value", value.into()),
            ("then", "line".into()),
        ];
        steps.push(make(song.new_id(Kind::Point), &fields));
    }
    steps
}

/// Two tracks, each with a clip that goes round every bar for eight, and a player on each. The first has a filter that automation
/// moves.
pub fn tried(in_the_clip: bool) -> Tried {
    let mut song = Song::new(translator::nodes());
    let filter = song.new_id(Kind::Node);
    let mut all = vec![];
    for (n, name) in ["Bass", "Drums"].into_iter().enumerate() {
        let (track, steps) = song.new_track(name, n as i64 + 1, 1.0);
        let [clip, note, player] = [Kind::Clip, Kind::Note, Kind::Player].map(|k| song.new_id(k));
        song.edit(steps, by("p1")).unwrap();
        let clips = [
            ("in", track.into()),
            ("name", "Riff".into()),
            ("loop", time(BAR)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(8 * BAR)),
        ];
        let notes = [
            ("in", clip.into()),
            ("at", time(0)),
            ("pitch", 36i64.into()),
            ("len", time(2 * BAR)),
            ("vel", 100i64.into()),
        ];
        let its = [
            ("on", clip.into()),
            ("name", format!("Mover {n}").into()),
            ("code", format!("// {n}").into()),
            ("seed", 7i64.into()),
            ("by", "Agent".into()),
        ];
        let steps = vec![make(clip, &clips), make(note, &notes), make(player, &its)];
        song.edit(steps, by("p1")).unwrap();
        all.push((track, clip, player));
    }
    let fields = [
        ("in", all[0].0.into()),
        ("is", "filter".into()),
        ("name", "Filter".into()),
        ("on", true.into()),
    ];
    let mut steps = vec![make(filter, &fields)];
    steps.extend(curve(&mut song, filter, in_the_clip.then_some(all[0].1)));
    song.edit(steps, by("p1")).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    Tried {
        stage,
        filter,
        tracks: [all[0].0, all[1].0],
        clips: [all[0].1, all[1].1],
        players: [all[0].2, all[1].2],
    }
}

pub type Went = Option<Result<Gave, Stopped>>;

pub fn sets(name: &str, moves: Moves) -> Gave {
    Gave {
        set: vec![(name.into(), moves)],
        ..Gave::default()
    }
}

pub fn to(value: f64) -> Moves {
    Moves::To(Setting::Number(value))
}

/// It gives only this.
pub fn cutoff(value: f64) -> Went {
    Some(Ok(sets("Filter.cutoff", to(value))))
}

impl Tried {
    pub fn cue(&mut self, acts: Vec<Act>) {
        let ask = Ask::agent(by("a1")).at(When::Now);
        self.stage.cue("it", acts, ask).unwrap();
    }

    pub fn starts(&self, which: usize) -> Act {
        let player = self.players[which];
        Act::StartPlayer { player }
    }

    pub fn ends(&self, which: usize) -> Act {
        let player = self.players[which];
        Act::EndPlayer { player }
    }

    pub fn gives_back(&self) -> Act {
        let (node, setting) = (self.filter, "cutoff".into());
        Act::GiveBack { node, setting }
    }

    /// Plays on up to this many bars, or until the song stops, and answers at once with what this gives for a player and its loop. Gives all that landed.
    pub fn plays_on(&mut self, bars: f64, answer: impl Fn(usize, u64) -> Went) -> Vec<Landed> {
        let to = (bars * SAMPLES as f64) as i64;
        let mut all = vec![];
        loop {
            for (id, ask) in self.stage.loops_to_run() {
                let which = usize::from(!ask.code.contains('0'));
                if let Some(went) = answer(which, ask.n) {
                    all.extend(self.stage.loop_came(id, went, &finds));
                }
            }
            if self.stage.played() >= to || !self.stage.is_playing() {
                return all;
            }
            let next = (self.stage.played() + 480).min(to);
            all.extend(self.stage.play_to_next(next));
        }
    }

    /// In whole Hz.
    pub fn is(&self) -> f32 {
        self.stage.is_at(self.filter, "cutoff").unwrap().round()
    }

    pub fn mover(&self) -> Option<Mover> {
        let mut all = self.stage.moving(&mut Translator::default());
        all.pop().and_then(|one| one.by)
    }

    /// The number of the player that has it, if one does.
    pub fn has(&self) -> Option<usize> {
        let line = self.stage.settings().pop()?;
        let Taker::Player { player } = line.line.by else {
            return None;
        };
        self.players.iter().position(|one| *one == player)
    }

    pub fn how(&self, which: usize) -> Vec<PlayersSetting> {
        let all = self.stage.settings_of(self.players[which]);
        all.into_iter().map(|(_, _, how)| how).collect()
    }

    /// A person turns the knob to this. The edit's number.
    pub fn turns(&mut self, x: f64) -> u64 {
        let who = Who::new("p1");
        self.stage.turns(self.filter, "cutoff", x.into(), &who);
        self.edits(Step::set(self.filter, "set.cutoff", x))
    }

    pub fn edits(&mut self, step: Step) -> u64 {
        let asked = self.stage.edit(vec![step], Ask::person(by("p1")));
        asked.unwrap().unwrap().number
    }

    pub fn undoes(&mut self, number: u64) -> u64 {
        let ask = Ask::person(by("p1"));
        self.stage.undo(number, ask).unwrap().number
    }

    pub fn failed(&self, which: usize) -> String {
        match self.stage.player(self.players[which]) {
            PlayerIs::Ended {
                how: Ended::Failed { why, .. } | Ended::DidntStart { why, .. },
                ..
            } => why,
            other => panic!("it's {other:?}"),
        }
    }

    pub fn runs(&self, which: usize) -> bool {
        let is = self.stage.player(self.players[which]);
        matches!(is, PlayerIs::Running { .. })
    }
}

/// One more node on the first track, called Both. A Multiply's amount is in %, and a Drive's is in dB.
pub fn with_a(is: &'static str) -> (Tried, Id) {
    let mut t = tried(false);
    let node = t.stage.make_steps(|song| song.new_id(Kind::Node));
    let fields = [
        ("in", t.tracks[0].into()),
        ("is", is.into()),
        ("name", "Both".into()),
        ("on", true.into()),
    ];
    t.edits(make(node, &fields));
    (t, node)
}
