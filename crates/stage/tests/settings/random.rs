//! Random sessions with ramps, while bars go round, the song jumps, and its tempo and signature change. A few lines here say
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

struct Session {
    stage: Stage,
    filter: Id,
    clip: Id,
    dice: Dice,
    /// What each cue of ours does.
    cues: BTreeMap<u64, Vec<Act>>,
    way: Option<Way>,
    /// The clip with the curve was launched.
    is_launched: bool,
    counts: BTreeMap<&'static str, usize>,
}

impl Session {
    fn stored(&self) -> f64 {
        let stored = self.stage.sound().value(self.filter, "set.cutoff");
        stored.unwrap().number().unwrap()
    }

    fn should(&self, now: Ticks) -> f64 {
        match self.way {
            Some(way) => way.at(now),
            None if self.is_launched => 500.0,
            None => self.stored(),
        }
    }

    /// `before` is what was heard just before this.
    fn landed(&mut self, landed: &Landed, before: f64) {
        let now = landed.at.running;
        let mut ramp = None;
        for number in &landed.cues {
            for act in self.cues.remove(number).unwrap_or_default() {
                match act {
                    Act::GiveBack { .. } => self.way = None,
                    // Only the clip has a curve.
                    Act::AutomationOn { .. } => self.way = None,
                    Act::Launch { .. } => (self.way, self.is_launched) = (None, true),
                    Act::Back { .. } => self.is_launched = false,
                    Act::EndRamp { .. } => {
                        if let Some(way) = self.way.filter(|way| now < way.to.0) {
                            let here = (now, way.at(now));
                            self.way = Some(Way {
                                from: here,
                                to: here,
                            });
                        }
                    }
                    Act::Ramp { to, over, .. } => ramp = Some((to, over)),
                    _ => {}
                }
            }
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
            });
            let one = (self.filter, "cutoff".to_string());
            assert!(landed.settings.contains(&one), "{landed:?}");
            *self.counts.entry("ramps").or_default() += 1;
        }
    }

    /// The stage's own line, and where it says the setting is.
    fn agrees(&mut self, after: &str) {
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
            (Some(way), Some((IsSet::Line { from, to }, is_moving))) => {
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
            // The next thing begins where this one leaves it, so it's asked before that.
            let before = self.way;
            let (was_launched, stored) = (self.is_launched, self.stored());
            let Some(landed) = self.stage.play_to_next(to) else {
                break;
            };
            let now = landed.at.running;
            let heard = match before {
                Some(way) => way.at(now),
                None if was_launched => 500.0,
                None => stored,
            };
            self.landed(&landed, heard);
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
        self.cues.insert(asked.number, acts);
        if let Some(landed) = &asked.landed {
            assert_eq!(landed.at.running, now);
            self.landed(landed, before);
        }
        self.agrees("asking");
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
        let last = first + self.dice.whole(1, 4);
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
                let step = match self.dice.whole(1, 3) {
                    1 => {
                        let bpm = self.dice.whole(60, 180) as f64;
                        Step::set(first(&self.stage, Kind::Tempo), "bpm", bpm)
                    }
                    2 => {
                        let top = self.dice.whole(2, 7);
                        Step::set(first(&self.stage, Kind::Signature), "top", top)
                    }
                    _ => Step::set(node, "set.cutoff", self.dice.whole(100, 9_000) as f64),
                };
                let ask = match self.dice.one_in(2) {
                    true => Ask::person(by("p1")),
                    false => Ask::agent(by("a1")),
                };
                let before = self.should(self.stage.now().running);
                if let Ok(Some(asked)) = self.stage.edit(vec![step], ask)
                    && let Some(landed) = &asked.landed
                {
                    self.landed(landed, before);
                }
                return self.agrees("an edit");
            }
            _ => {
                // Everything stands still, and so does a ramp.
                self.stage.pause();
                self.agrees("pausing");
                self.stage.play();
                return self.agrees("playing");
            }
        };
        let also = self.dice.one_in(3).then(|| self.ramp());
        self.asks([act].into_iter().chain(also).collect());
    }
}

fn session(seed: u64, counts: &mut BTreeMap<&'static str, usize>) {
    let (stage, filter, clip) = with_a_clip();
    let mut session = Session {
        stage,
        filter,
        clip,
        dice: Dice::new(seed.wrapping_mul(0xd134_2543_de82_ef95)),
        cues: BTreeMap::new(),
        way: None,
        is_launched: false,
        counts: std::mem::take(counts),
    };
    for _ in 0..60 {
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
    for what in ["ramps", "a line while bars go round"] {
        let often = counts.get(what).copied().unwrap_or_default();
        assert!(all < 20 || often as u64 >= all, "{what}: {often}");
    }
}
