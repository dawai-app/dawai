//! A song with one filter, a hand on its cutoff, and what's heard of that.
use song::{
    By, ClipAt, CurveOf, Ends, Id, Kind, NewClip, NewCurve, Records, ReplaceStretch, Song,
    SongDraft, Step, Timed, Who,
};
use stage::{Act, Ask, Loops, Recorded, Stage, When};
use std::collections::BTreeMap;
use time::Ticks;

pub const BAR: i64 = 3_840;
pub const BEAT: i64 = 960;
/// A hand tells a new place this often.
pub const STEP: i64 = 40;

pub fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn hand() -> Who {
    Who::new("p1")
}

/// What was heard at each place of the song, the newest.
pub type Heard = BTreeMap<i64, f64>;

pub struct Tried {
    pub stage: Stage,
    pub filter: Id,
    pub track: Id,
    pub heard: Heard,
}

/// One track with a filter, whose cutoff is stored at 1,000 Hz. It doesn't play yet.
pub fn tried() -> Tried {
    let mut song = Song::new(translator::nodes());
    let (track, mut steps) = song.new_track("Bass", 1, 1.0);
    let filter = song.new_id(Kind::Node);
    let fields = [
        ("in", track.into()),
        ("is", "filter".into()),
        ("name", "Filter".into()),
        ("on", true.into()),
        ("set.cutoff", 1_000.0.into()),
    ];
    steps.push(Step::make(filter, fields));
    song.edit(steps, by("p1")).unwrap();
    let stage = Stage::new(song, 48_000.0);
    let heard = Heard::new();
    Tried {
        stage,
        filter,
        track,
        heard,
    }
}

/// So far into a sweep from 200 Hz, half as high again with each beat.
pub fn sweep(into: i64) -> f64 {
    200.0 * 1.5_f64.powf(into as f64 / BEAT as f64)
}

fn point(at: i64, value: f64) -> Timed {
    Timed {
        at: Ticks(at),
        value: value.into(),
        line: false,
    }
}

impl Tried {
    pub fn cutoff(&self) -> (Id, String) {
        (self.filter, "cutoff".into())
    }

    pub fn now(&self) -> i64 {
        self.stage.now().running.0
    }

    /// In Hz, from here on.
    pub fn is(&self) -> f64 {
        let is = self.stage.are_at(&[self.cutoff()])[0];
        f64::from(is.unwrap())
    }

    pub fn song(&self) -> &Records {
        self.stage.song().records()
    }

    pub fn stored(&self) -> f64 {
        let stored = self.song().value(self.filter, "set.cutoff");
        stored.unwrap().number().unwrap()
    }

    pub fn does(&mut self, act: Act) {
        let ask = Ask::person(by("p1")).at(When::Now);
        self.stage.cue("it", vec![act], ask).unwrap();
    }

    pub fn edits(&mut self, ask: Ask, make: impl FnOnce(&mut SongDraft)) -> u64 {
        let (steps, moved_bars) = self.stage.make_steps(|song| {
            let mut draft = song.draft();
            make(&mut draft);
            let (steps, outcome) = draft.done();
            (steps, outcome.moved_bars)
        });
        let ask = Ask { moved_bars, ..ask };
        self.stage.edit(steps, ask).unwrap().unwrap().number
    }

    /// The arrangement has a line for the cutoff, with these steps.
    pub fn has_line(&mut self, steps: &[(i64, f64)]) {
        let (node, setting) = self.cutoff();
        let steps = steps.iter().map(|(at, value)| point(*at, *value));
        let change = ReplaceStretch {
            of: CurveOf {
                node,
                setting,
                clip: None,
            },
            from: Ticks(0),
            until: Ticks(16 * BAR),
            points: steps.collect(),
            within: None,
            ends: Ends::GoesOn { group: None },
        };
        self.edits(Ask::person(by("p1")), |draft| {
            draft.replace_stretch(change).unwrap();
        });
    }

    /// A clip that repeats after so long. With a value, it has a line of its own that stays there.
    pub fn clip(&mut self, to: ClipAt, long: i64, line: Option<f64>) -> Id {
        let (node, setting) = self.cutoff();
        let curves = line.map(|value| NewCurve {
            node,
            setting,
            points: vec![point(0, value)],
        });
        let clip = NewClip {
            name: "Idea".into(),
            repeats: Ticks(long),
            from: Ticks(0),
            notes: vec![],
            curves: curves.into_iter().collect(),
            signature: None,
            to,
        };
        let mut made = None;
        self.edits(Ask::person(by("p1")), |draft| {
            made = Some(draft.put_clip(clip).unwrap().clip);
        });
        made.unwrap()
    }

    pub fn loops(&mut self, first: i64, last: i64) {
        let (from, to) = (Ticks((first - 1) * BAR), Ticks(last * BAR));
        self.does(Act::Loop(Loops::These { from, to }));
    }

    pub fn records(&mut self) {
        assert!(self.stage.starts_recording(&hand()));
    }

    pub fn over(&mut self) -> Vec<Recorded> {
        let over = self.stage.stops_recording(&by("p1")).unwrap();
        assert_eq!(self.stage.recording(), None);
        over.recorded
    }

    /// As dawai does it: whatever is over goes into the song.
    pub fn writes(&mut self) {
        while self.stage.has_recorded() {
            self.stage.writes_recording(&by("p1")).unwrap();
        }
    }

    /// Plays to a running tick, and that's 25 samples each. What's to happen right on that one happens as it's played, so only after
    /// this.
    pub fn to(&mut self, at: i64) {
        while self.stage.play_to_next(at * 25).is_some() {
            self.writes();
        }
        self.writes();
        assert_eq!(self.now(), at);
    }

    /// Plays there and listens on the way.
    pub fn hears(&mut self, to: i64) {
        self.hears_with(to, |_| None);
    }

    /// The same with a hand on the knob, that sets it to this at each running tick.
    pub fn hears_with(&mut self, to: i64, turns: impl Fn(i64) -> Option<f64>) {
        while self.now() < to {
            let now = self.now();
            let at = now - now % STEP;
            let place = self.stage.now().song.0 - now % STEP;
            if let Some(value) = turns(at) {
                self.turns(value);
            }
            self.to(now.max(at + 1));
            self.heard.insert(place, self.is());
            self.to((at + STEP).min(to));
        }
    }

    pub fn turns(&mut self, value: f64) {
        let who = hand();
        assert!(self.stage.turns(self.filter, "cutoff", value.into(), &who));
    }

    pub fn lets_go(&mut self) {
        let before = self.is();
        let went = self
            .stage
            .lets_go_recording(&[(self.filter, "cutoff".into())], &by("p1"));
        assert_eq!(went.unwrap().held.len(), 1);
        assert_near(self.is(), before, "letting go");
        self.writes();
    }

    /// When it goes back to its line, by the running clock. Nothing if it doesn't wait for that.
    pub fn comes_back(&self) -> Option<Option<i64>> {
        let one = self.stage.coming_back().pop()?;
        Some(one.at.map(|at| at.running.0))
    }

    pub fn is_written(&self) -> bool {
        let recording = self.stage.recording();
        recording.is_some_and(|one| !one.writing.is_empty())
    }
}

/// A hand's steps become a line, so it isn't exactly the same.
pub fn assert_near(is: f64, was: f64, what: &str) {
    assert!((is / was - 1.0).abs() < 0.03, "{what}: {is}, and not {was}");
}

pub fn assert_same(heard: &Heard, was: &Heard, (from, to): (i64, i64)) {
    let mut count = 0;
    for (at, was) in was.range(from..to) {
        assert_near(heard[at], *was, &format!("at {at}"));
        count += 1;
    }
    assert_eq!(count, (to - from) / STEP);
}

pub fn stretches(recorded: &[Recorded], clip: Option<Id>) -> Vec<(i64, i64)> {
    let one = recorded.iter().find(|one| one.clip == clip);
    let all = one.map_or(&[][..], |one| &one.stretches);
    all.iter().map(|(from, until)| (from.0, until.0)).collect()
}
