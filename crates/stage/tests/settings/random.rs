//! Random sessions with ramps and what a person sets, while bars go round, the song jumps, and its tempo and signature change. A few lines here say
//! where the setting should be, by the running clock alone, and the stage has to agree. What the song plays has no say in it.
use super::*;
use song::random::Dice;
use stage::Landed;
use std::collections::BTreeMap;

/// From here to there, by the running clock.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    from: (Ticks, f64),
    to: (Ticks, f64),
    /// A person set it to this, and it stays.
    is_held: bool,
}

impl Way {
    /// Evenly to the ear.
    fn at(&self, now: Ticks) -> f64 {
        let ((begins, low), (ends, high)) = (self.from, self.to);
        if now >= ends {
            return high;
        }
        let gone = (now.0 - begins.0).max(0) as f64 / (ends.0 - begins.0) as f64;
        low * (high / low).powf(gone)
    }
}

const BEAT: i64 = 960;
/// How far the arrangement's curve goes.
const BEATS: i64 = 60;

struct Session {
    stage: Stage,
    /// The arrangement has a curve with a step on every beat.
    has_steps: bool,
    /// Where the last tick that was played ends. Bars that come round, or a jump, make that another place than the song is at.
    end: Ticks,
    filter: Id,
    clip: Id,
    dice: Dice,
    /// What each cue of ours does, and whether a person took the setting since it was asked for. Then it gives nothing back.
    cues: BTreeMap<u64, (Vec<Act>, bool)>,
    way: Option<Way>,
    /// The clip with the curve was launched.
    is_launched: bool,
    /// The running tick it was launched on, or the track was given back.
    switched: Option<Ticks>,
    counts: BTreeMap<&'static str, usize>,
}

impl Session {
    fn stored(&self) -> f64 {
        let stored = self.stage.sound().value(self.filter, "set.cutoff");
        stored.unwrap().number().unwrap()
    }

    /// The value a beat of the arrangement's curve has, from its first tick on. No two beats that follow have the same.
    fn step(beat: i64) -> f64 {
        [200.0, 6_000.0, 900.0, 3_000.0, 400.0][beat.rem_euclid(5) as usize]
    }

    fn should(&self, now: Ticks) -> f64 {
        if self.way.is_none() && self.switched == Some(now) {
            // Nothing of what the track plays now has been heard yet, and what was heard is as right.
            let is = is(&self.stage, self.filter);
            let beat = ((self.end.0 - 1).max(0) / BEAT).min(BEATS - 1);
            let can_be = [500.0, Session::step(beat), self.stored()];
            assert!(can_be.iter().any(|x| (is / x - 1.0).abs() < 0.001), "{is}");
            return is;
        }
        match self.way {
            Some(way) => way.at(now),
            None if self.is_launched => 500.0,
            None if self.has_steps => {
                // A step right at the end hasn't been heard yet.
                let beat = (self.end.0 - 1).max(0) / BEAT;
                Session::step(beat.min(BEATS - 1))
            }
            None => self.stored(),
        }
    }

    /// The end of what was played before this moment, as a place in the song. A copy of the stage from before plays to a little
    /// before it, and the rest is counted. So it's found without asking what comes before the moment.
    fn end_at(was: &Stage, end: Ticks, now: stage::Place) -> Ticks {
        let begins = was.now();
        let mut copy = was.clone();
        // More than two ticks at the slowest tempo.
        copy.play_to((now.sample - 120).max(was.played()));
        let near = copy.now();
        match near.running == begins.running {
            // Nothing much was played since, so it goes on from there.
            true if now.running == begins.running => end,
            _ => {
                let end = Ticks(near.song.0 + now.running.0 - near.running.0);
                // Bars that came round a tick or more ago.
                match was.course().round() {
                    Some((first, last)) if near.song < last && end > last => {
                        Ticks(first.0 + end.0 - last.0)
                    }
                    _ => end,
                }
            }
        }
    }

    /// `before` is what was heard just before this.
    fn landed(&mut self, landed: &Landed, before: f64) {
        let now = landed.at.running;
        let mut ramp = None;
        for number in &landed.cues {
            let (acts, spares) = self.cues.remove(number).unwrap_or_default();
            for act in acts {
                let way = self.way;
                match act {
                    Act::GiveBack { .. } => self.way = None,
                    // Only the clip has a curve.
                    Act::AutomationOn { .. } => self.way = None,
                    Act::Launch { .. } => {
                        (self.way, self.is_launched) = (None, true);
                        self.switched = Some(now);
                    }
                    Act::Back { .. } => {
                        self.is_launched = false;
                        self.switched = Some(now);
                    }
                    Act::EndRamp { .. } => {
                        if let Some(way) = self.way.filter(|way| now < way.to.0) {
                            let here = (now, way.at(now));
                            self.way = Some(Way {
                                from: here,
                                to: here,
                                is_held: false,
                            });
                        }
                    }
                    Act::Ramp { to, over, .. } => ramp = Some((to, over)),
                    _ => {}
                }
                if spares {
                    self.way = way;
                }
            }
        }
        if landed.turn.is_some() {
            self.end = self.stage.now().song;
        }
        if let Some((to, over)) = ramp {
            let long = match over {
                Long::Ticks(ticks) => ticks.0,
                Long::Bars(bars) => {
                    let map = self.stage.time_map();
                    let bar = map.bar_beat(self.stage.now().song).bar;
                    let line = |bar| map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
                    line(bar + i64::from(bars)).unwrap().0 - line(bar).unwrap().0
                }
            };
            self.way = Some(Way {
                from: (now, before),
                to: (Ticks(now.0 + long), to),
                is_held: false,
            });
            let one = (self.filter, "cutoff".to_string());
            assert!(landed.settings.contains(&one), "{landed:?}");
            *self.counts.entry("ramps").or_default() += 1;
        }
    }

    /// What a window is told of it, so that a hand can begin there: what's heard from now on.
    fn window_agrees(&self, after: &str) {
        let now = self.stage.now();
        let should = match self.way {
            Some(way) if way.is_held => None, // the hand has it
            Some(way) => Some(way.at(now.running)),
            None if self.is_launched => Some(500.0),
            None if self.has_steps => Some(Session::step((now.song.0 / BEAT).min(BEATS - 1))),
            None => None,
        };
        let stored = self.stage.song().records().value(self.filter, "set.cutoff");
        let stored = stored.unwrap().number().unwrap();
        let near = |a: f64, b: f64| (a / b - 1.0).abs() < 0.02;
        let all = self.stage.moving(&mut Translator::default());
        let is = all.first().map(|one| f64::from(one.is));
        let is_right = match (is, should) {
            (Some(is), Some(should)) => near(is, should),
            // Then it's where the window has it already. A curve can also be on what's heard while a newer value waits.
            (None, Some(should)) => {
                near(should, stored) || self.way.is_none() && near(should, self.stored())
            }
            (is, None) => is.is_none(),
        };
        assert!(is_right, "after {after}: {all:?}, not {should:?}");
        // And what has it there.
        if let Some(one) = all.first() {
            let on_its_way = self.way.map(|way| now.running < way.to.0);
            let says = match &one.by {
                Some(Mover::Curve) => None,
                Some(Mover::Ramp { on_its_way, .. }) => Some(on_its_way.is_some()),
                Some(Mover::Player { .. }) | None => panic!("after {after}: {all:?}"),
            };
            assert_eq!(says, on_its_way, "after {after}");
        }
    }

    /// The stage's own line, and where it says the setting is.
    fn agrees(&mut self, after: &str) {
        self.window_agrees(after);
        let now = self.stage.now().running;
        let should = self.should(now);
        let is = is(&self.stage, self.filter);
        // The stage says it for the tick before.
        let much = (is / should - 1.0).abs();
        assert!(much < 0.02, "after {after}: {is}, not {should}");
        let line = self.stage.settings().into_iter().next();
        let line = line.map(|one| (one.is, one.is_moving));
        match (self.way, line) {
            (None, None) => {}
            (Some(way), Some((IsSet::Still(value), false))) if way.is_held => {
                assert_eq!(value.number(), Some(way.to.1), "after {after}");
            }
            (Some(way), Some((IsSet::Line { from, to }, is_moving))) if !way.is_held => {
                assert_eq!((from.0, to.0), (way.from.0, way.to.0), "after {after}");
                assert!((from.1 / way.from.1 - 1.0).abs() < 0.02, "after {after}");
                assert!((to.1 / way.to.1 - 1.0).abs() < 0.02, "after {after}");
                assert_eq!(is_moving, now < to.0, "after {after}");
            }
            both => panic!("after {after}: {both:?}"),
        }
    }

    fn goes_on(&mut self, samples: i64) {
        let to = self.stage.played() + samples;
        let coming = self.stage.coming(to);
        let mut all = vec![];
        loop {
            let was = self.stage.clone();
            let stored = self.stored();
            let Some(landed) = self.stage.play_to_next(to) else {
                self.end = Session::end_at(&was, self.end, self.stage.now());
                break;
            };
            self.end = Session::end_at(&was, self.end, landed.at);
            if self
                .stage
                .course()
                .round()
                .is_some_and(|round| landed.at.song == round.0)
            {
                *self.counts.entry("landing as bars come round").or_default() += 1;
            }
            // An edit of the value may have landed right there, and that hasn't been heard yet.
            let is_stored = self.way.is_none() && !self.is_launched && !self.has_steps;
            let before = match self.switched == Some(landed.at.running) && self.way.is_none() {
                true => is(&was, self.filter),
                false if is_stored => stored,
                false => self.should(landed.at.running),
            };
            self.landed(&landed, before);
            self.agrees("a landing");
            all.push(landed);
        }
        assert_eq!(coming, all, "what was coming");
        self.agrees("going on");
    }

    fn asks(&mut self, acts: Vec<Act>) {
        let when = [When::Bar, When::Beat, When::Now, When::FourBars];
        let when = self.dice.pick(when).unwrap();
        let ask = Ask::agent(by("a1")).at(when);
        let now = self.stage.now().running;
        let before = self.should(now);
        let Ok(asked) = self.stage.cue("it", acts.clone(), ask) else {
            return; // such as a loop that isn't made of whole bars
        };
        self.cues.insert(asked.number, (acts, false));
        if let Some(landed) = &asked.landed {
            assert_eq!(landed.at.running, now);
            self.landed(landed, before);
        }
        self.agrees("asking");
    }

    /// A person has set it, so nothing that waits does anything to it any more.
    fn is_taken(&mut self, value: f64) {
        for (acts, spares) in self.cues.values_mut() {
            *spares = true;
            acts.retain(|act| {
                !matches!(
                    act,
                    Act::Ramp { .. } | Act::EndRamp { .. } | Act::GiveBack { .. }
                )
            });
        }
        let here = (self.stage.now().running, value);
        self.way = Some(Way {
            from: here,
            to: here,
            is_held: true,
        });
        *self.counts.entry("set by a person").or_default() += 1;
    }

    fn ramp(&mut self) -> Act {
        let over = match self.dice.whole(1, 3) {
            1 => Long::Ticks(Ticks(self.dice.whole(480, 9_600))),
            _ => Long::Bars(self.dice.whole(1, 9) as u32),
        };
        Act::Ramp {
            node: self.filter,
            setting: "cutoff".into(),
            to: self.dice.whole(50, 9_000) as f64,
            over,
        }
    }

    /// Some whole bars as they are now.
    fn some_bars(&mut self) -> Option<Loops> {
        let first = self.dice.whole(1, 9);
        // Often one or two, so that something lands as they come round.
        let last = first + self.dice.pick([1, 1, 2, 4]).unwrap();
        let map = stage::time_map(self.stage.song().records());
        let line = |bar| map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 }).ok();
        let (from, to) = (line(first)?, line(last)?);
        Some(Loops::These { from, to })
    }

    fn does_something(&mut self) {
        let first = |stage: &Stage, kind| stage.song().records().of(kind).next().unwrap().0;
        let setting = || "cutoff".to_string();
        let node = self.filter;
        let act = match self.dice.whole(1, 16) {
            1..=3 => self.ramp(),
            4 | 5 => match self.some_bars() {
                Some(loops) => Act::Loop(loops),
                None => return,
            },
            6 => Act::Loop(self.dice.pick([Loops::Off, Loops::Remove]).unwrap()),
            7 => Act::EndRamp {
                node,
                setting: setting(),
            },
            8 => Act::GiveBack {
                node,
                setting: setting(),
            },
            9 => Act::Launch { clip: self.clip },
            10 => Act::Back { track: None },
            11 => Act::AutomationOn { track: None },
            12 => Act::Play {
                from: Some(Ticks(self.dice.whole(0, 40) * 480)),
            },
            13..=15 => {
                let mut sets = None;
                let step = match self.dice.whole(1, 4) {
                    1 => {
                        let bpm = self.dice.whole(60, 180) as f64;
                        Step::set(first(&self.stage, Kind::Tempo), "bpm", bpm)
                    }
                    2 => {
                        let top = self.dice.whole(2, 7);
                        Step::set(first(&self.stage, Kind::Signature), "top", top)
                    }
                    _ => {
                        let value = self.dice.whole(100, 9_000) as f64;
                        sets = Some(value);
                        Step::set(node, "set.cutoff", value)
                    }
                };
                let is_person = self.dice.one_in(2);
                let ask = match is_person {
                    true => Ask::person(by("p1")),
                    false => Ask::agent(by("a1")),
                };
                let before = self.should(self.stage.now().running);
                let asked = self.stage.edit(vec![step], ask);
                if let Ok(Some(asked)) = &asked
                    && let Some(landed) = &asked.landed
                {
                    self.landed(landed, before);
                }
                // The clip has a curve for it, so there's always something to take it from.
                if let Some(value) = sets.filter(|_| is_person && asked.is_ok()) {
                    self.is_taken(value);
                }
                self.agrees("an edit");
                // An agent's edit and this land together on the bar.
                if !self.dice.one_in(4) {
                    let ramp = self.ramp();
                    self.asks(vec![ramp]);
                }
                return;
            }
            _ => {
                // Everything stands still, and so does a ramp.
                self.stage.pause();
                self.agrees("pausing");
                self.stage.play();
                return self.agrees("playing");
            }
        };
        // A ramp with anything else at the same moment.
        let also = self.dice.one_in(2).then(|| self.ramp());
        self.asks([act].into_iter().chain(also).collect());
    }
}

fn session(seed: u64, counts: &mut BTreeMap<&'static str, usize>) {
    let (mut stage, filter, clip) = with_a_clip();
    let has_steps = seed % 3 != 0;
    if has_steps {
        let curve = stage.make_steps(|song| song.new_id(Kind::Curve));
        let fields = [("node", filter.into()), ("setting", "cutoff".into())];
        let mut steps = vec![Step::make(curve, fields)];
        for beat in 0..BEATS {
            let point = stage.make_steps(|song| song.new_id(Kind::Point));
            let fields: [(&str, Value); 4] = [
                ("in", curve.into()),
                ("at", Value::Time(Ticks(beat * BEAT))),
                ("value", Session::step(beat).into()),
                ("then", "hold".into()),
            ];
            steps.push(Step::make(point, fields));
        }
        stage.edit(steps, Ask::person(by("p1"))).unwrap();
    }
    let mut session = Session {
        stage,
        has_steps,
        end: Ticks(0),
        filter,
        clip,
        dice: Dice::new(seed.wrapping_mul(0xd134_2543_de82_ef95)),
        cues: BTreeMap::new(),
        way: None,
        is_launched: false,
        switched: None,
        counts: std::mem::take(counts),
    };
    for _ in 0..50 {
        session.does_something();
        let samples = session.dice.whole(1, 200_000);
        session.goes_on(samples);
        if session.stage.course().round().is_some() && session.way.is_some() {
            *session
                .counts
                .entry("a line while bars go round")
                .or_default() += 1;
        }
    }
    *counts = session.counts;
}

/// `RAMP_SEED=n RAMP_SESSIONS=1` runs one again.
#[test]
fn ramps_go_by_the_running_clock_in_random_sessions() {
    let from_outside = |name: &str, usual| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse::<u64>().expect("a number"))
    };
    let first = from_outside("RAMP_SEED", 1);
    let mut counts = BTreeMap::new();
    let all = from_outside("RAMP_SESSIONS", 20);
    for seed in first..first + all {
        println!("session {seed}");
        session(seed, &mut counts);
    }
    for what in [
        "ramps",
        "a line while bars go round",
        "landing as bars come round",
        "set by a person",
    ] {
        let often = counts.get(what).copied().unwrap_or_default();
        assert!(all < 20 || often as u64 >= all, "{what}: {often}");
    }
}
