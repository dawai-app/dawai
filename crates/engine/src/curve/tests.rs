//! Held to a slower way that looks at every tick, on curves made at random.
use super::*;
use crate::plan::Clock;
use kit::describe::Unit;
use kit::engine::mix;
use std::sync::Arc;

static NUMBER: Setting = Setting {
    id: "x",
    shown: None,
    unit: Unit::Semitones,
    lowest: -100.0,
    highest: 100.0,
    start: 7.0,
    choices: &[],
    fast: false,
    help: "",
};

struct Dice(u32);

impl Dice {
    /// From `low` up to and including `high`.
    fn whole(&mut self, low: i64, high: i64) -> i64 {
        self.0 += 1;
        low + mix(99, self.0) as i64 % (high - low + 1)
    }

    fn points(&mut self, long: i64) -> Arc<[Point]> {
        let mut at: Vec<_> = (0..self.whole(1, 5)).map(|_| self.whole(0, long)).collect();
        at.sort();
        at.dedup();
        let point = |at| Point {
            at: Ticks(at),
            value: self.whole(-9, 9) as f32,
            then: [Then::Hold, Then::Line][self.whole(0, 1) as usize],
        };
        at.into_iter().map(point).collect()
    }

    fn curve(&mut self) -> Curve {
        let counts = [Clock::Song, Clock::Running][self.whole(0, 1) as usize];
        let points = self.points(60);
        let (mut patterns, mut from) = (vec![], self.whole(-5, 20));
        for _ in 0..self.whole(0, 3) {
            let to = from + self.whole(1, 30);
            patterns.push(CurvePattern {
                counts,
                from: Ticks(from),
                to: Some(Ticks(to)),
                round: Ticks(self.whole(1, 12)),
                into: Ticks(self.whole(0, 30)),
                points: self.points(15),
            });
            from = to + self.whole(0, 1) * self.whole(0, 9);
        }
        if let Some(last) = patterns.last_mut().filter(|_| self.whole(0, 2) == 0) {
            last.to = None;
        }
        Curve { points, patterns }
    }
}

fn spot(at: i64, running: i64) -> Spot {
    Spot {
        song: Ticks(at),
        running,
    }
}

/// What it is at a tick, by looking at every round and every point. `running` more ticks have been played by then.
fn slowly(curve: &Curve, at: i64, running: i64) -> f32 {
    let by = |r: &CurvePattern| match r.counts {
        Clock::Song => at,
        Clock::Running => at + running,
    };
    let playing = |r: &&CurvePattern| r.from.0 <= by(r) && r.to.is_none_or(|to| by(r) < to.0);
    let (points, at) = match curve.patterns.iter().find(playing) {
        Some(r) => (&r.points, (by(r) - r.from.0 + r.into.0) % r.round.0),
        None => (&curve.points, at),
    };
    let before = points.iter().rfind(|p| p.at.0 <= at);
    let after = points.iter().find(|p| p.at.0 > at);
    match (before, after) {
        (Some(a), Some(b)) if a.then == Then::Line => {
            a.value + (b.value - a.value) * (at - a.at.0) as f32 / (b.at.0 - a.at.0) as f32
        }
        (Some(a), _) => a.value,
        (None, b) => b.map_or(0.0, |b| b.value),
    }
}

#[test]
fn it_is_what_looking_at_every_tick_says() {
    let mut dice = Dice(0);
    for n in 0..3_000 {
        let curve = dice.curve();
        assert_eq!(check(&NUMBER, &curve), Ok(()));
        let running = dice.whole(-40, 60);
        for at in -10..120 {
            let x = value_from(&NUMBER, &curve, spot(at, running));
            let want = slowly(&curve, at, running);
            assert!(
                (x - want).abs() < 1e-4,
                "{n}: {x}, not {want} at {at} of {curve:?}"
            );
        }
        let (start, end) = (dice.whole(-10, 50), dice.whole(20, 120));
        let mut all = vec![];
        marks(&curve, (Ticks(start), Ticks(end)), running, |at| {
            all.push(at.0)
        });
        assert!(all.windows(2).all(|w| w[0] < w[1]), "{n}: {all:?}");
        assert!(all.iter().all(|at| (start..end).contains(at)));
        for at in start..end {
            let was = value_until(&NUMBER, &curve, spot(at, running));
            let steps = (value_from(&NUMBER, &curve, spot(at, running)) - was).abs() > 1e-4;
            assert!(
                !steps || all.contains(&at),
                "{n}: {at} isn't in {all:?} of {curve:?}"
            );
        }
    }
}

#[test]
fn a_very_long_one_costs_nothing_to_find() {
    let far = 9_600_000_000;
    let points: Arc<[Point]> = [(0, 1.0), (1, 2.0)]
        .map(|(at, value)| Point {
            at: Ticks(at),
            value,
            then: Then::Hold,
        })
        .into();
    let curve = Curve {
        points: points.clone(),
        patterns: vec![CurvePattern {
            counts: Clock::Song,
            from: Ticks(0),
            to: None,
            round: Ticks(2),
            into: Ticks(0),
            points,
        }],
    };
    assert_eq!(value_from(&NUMBER, &curve, spot(far, 0)), 1.0);
    assert_eq!(value_from(&NUMBER, &curve, spot(far + 1, 0)), 2.0);
    let mut count = 0;
    marks(&curve, (Ticks(far), Ticks(far + 10)), 0, |_| count += 1);
    assert_eq!(count, 10);
}
