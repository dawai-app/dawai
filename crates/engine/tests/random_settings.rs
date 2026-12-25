//! Settings, curves, cables and nodes that delay, all changed at random while the song plays, with a knob turned in between.
//! Some time after the last change it has to sound just as in a player that had the last plan from the start.
//!
//! `checks/deep/engine-random-sessions` runs many more. `ENGINE_SEED` is the first and `ENGINE_SESSIONS` how many, for looking
//! into one.
mod common;
use common::*;
use engine::*;
use time::*;

/// How much is played, up to where it's changed, and how long after the last change everything has settled. In samples.
const ALL: usize = 60_000;
const CHANGES: usize = 30_000;
const SETTLED: usize = 3_000;
/// How much longer if what's heard has got later or earlier: what has to be in time with it slides there that slowly.
const SLIDES: usize = 4 * RATE as usize;
/// How far along the song something is set, in ticks.
const SPAN: i64 = 1_400;

#[derive(Clone, Debug)]
struct Song {
    /// Of a curve that a knob is turned on too.
    points: Vec<(i64, f32)>,
    switch: Vec<(i64, f32)>,
    /// Whether the curve steps or goes in lines.
    line: bool,
    /// The rest are one of three.
    source: i64,
    level: i64,
    after: i64,
    delays: i64,
    cables: i64,
    through: i64,
}

impl Song {
    fn new() -> Song {
        Song {
            points: vec![(0, 500.0), (400, 200.0), (700, 900.0)],
            switch: vec![(0, 0.0), (333, 1.0), (450, 0.0)],
            line: false,
            source: 0,
            level: 0,
            after: 0,
            delays: 0,
            cables: 0,
            through: 0,
        }
    }

    fn edit(&mut self, luck: &mut Luck) {
        let hz = |luck: &mut Luck| 100.0 + luck.below(900) as f32;
        let one_of = |luck: &mut Luck, n: usize| luck.below(n as i64) as usize;
        match luck.below(12) {
            0 | 1 => {
                let i = one_of(luck, self.points.len());
                self.points[i].1 = hz(luck);
            }
            2 => {
                let at = 1 + luck.below(SPAN);
                self.points.retain(|p| p.0 != at);
                self.points.push((at, hz(luck)));
                self.points.sort_by_key(|p| p.0);
            }
            3 => {
                let i = one_of(luck, self.switch.len());
                self.switch[i].1 = 1.0 - self.switch[i].1;
            }
            4 => self.line = !self.line,
            5 => self.source = luck.below(3),
            6 => self.level = luck.below(3),
            7 => self.after = luck.below(3),
            8 => self.delays = luck.below(3),
            9 | 10 => self.cables = luck.below(3),
            _ => self.through = luck.below(3),
        }
    }

    /// Which late node is heard, if one is. Without its cable nothing has to wait for it.
    fn heard_late(&self) -> i64 {
        if self.cables > 0 { self.delays } else { 0 }
    }

    /// It gives the node with the knob too.
    fn plan(&self) -> (Plan, NodeId) {
        let mut w = Write::default();
        let still = |x: f32| Set::Still(x);
        let then = if self.line { Then::Line } else { Then::Hold };
        let source = w.node(
            "test_hz",
            &[("x", still(100.0 + 50.0 * self.source as f32))],
        );
        let follow = w.node("test_follow", &[]);
        let fast = w.node("test_follow_fast", &[]);
        let curved = w.node("test_hz", &[("x", curve(&self.points, then))]);
        // Without its cable, nothing moves this one.
        let plain = w.node("test_level_fast", &[("x", still(-6.0 * self.level as f32))]);
        let shutter = w.node("test_fade", &[("on", curve(&self.switch, Then::Hold))]);
        let late = [w.node("test_late", &[]), w.node("test_later", &[])];
        let level = w.node("level", &[("level", still(-3.0 * self.after as f32))]);
        let mix = w.node("in", &[]);
        w.track();
        let out = w.node("out", &[]);
        match self.delays {
            0 => w.chain(&[source, follow]),
            n => w.chain(&[source, late[n as usize - 1], follow]),
        };
        w.chain(&[source, fast]);
        if self.cables > 0 {
            let amount = self.cables as f32 * 0.001;
            w.cable(follow, curved, Goes::Setting("x", amount));
        }
        if self.cables < 2 {
            let amount = 0.001 + 0.001 * self.source as f32;
            w.cable(fast, plain, Goes::Setting("x", amount));
        }
        w.chain(&[curved, mix]);
        w.chain(&[shutter, mix]);
        match self.through {
            0 => w.chain(&[plain, mix]),
            _ => w.chain(&[plain, level, mix]),
        };
        w.chain(&[mix, out]);
        (w.plan(tempo(120.0), out), curved)
    }
}

#[test]
fn after_random_changes_it_sounds_like_the_last_plan() {
    compares(0, 20);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn after_random_changes_it_sounds_like_the_last_plan_in_full() {
    let get = |name: &str, or: u64| std::env::var(name).map_or(or, |x| x.parse().unwrap());
    compares(get("ENGINE_SEED", 0), get("ENGINE_SESSIONS", 300));
}

/// It's as far out of time as the slide has left to go, wherever something changes, and in the end not at all.
#[test]
fn when_the_cable_of_something_late_comes_or_goes_a_switch_slides_into_time() {
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(200), Ticks(511))),
    };
    // 3 ms at 1.2 ms a second.
    let (at, late, slides) = (28_416, 144.0, 120_000);
    let all = at + 2 * slides;
    for (from, to) in [(0, 1), (1, 0)] {
        let plan = |cables| {
            let mut song = Song::new();
            (song.delays, song.cables) = (1, cables);
            song.plan().0
        };
        let heard = play_on(plan(from), start, &[change(at, plan(to), When::Now)], all);
        let whole = play_on(plan(to), start, &[], all);
        let changes = |sound: &[[f32; 2]]| -> Vec<usize> {
            let is_on = |i: usize| sound[i][1] > 0.5;
            (at..all).filter(|&i| is_on(i) != is_on(i - 1)).collect()
        };
        let (heard_on, whole_on) = (changes(&heard), changes(&whole));
        assert_eq!(heard_on.len(), whole_on.len());
        assert!(heard_on[0] < at + 5_000, "nothing changes early on");
        for (i, was) in heard_on.iter().zip(whole_on) {
            let off = i.abs_diff(was) as f64;
            let left = (late - (i - at) as f64 * late / slides as f64).max(0.0);
            assert!(
                (off - left).abs() < 3.0,
                "{from} to {to}, {i}: {off}, not {left}"
            );
        }
        for i in at + slides + SETTLED..all {
            let [left, right] = [0, 1].map(|side| (heard[i][side] - whole[i][side]).abs());
            assert!(left.max(right) < 0.02, "{from} to {to}, {i}");
        }
    }
}

/// Goes through all of them, and then names every one that failed.
fn compares(from: u64, count: u64) {
    let failed: Vec<_> = (from..from + count)
        .filter_map(|seed| session(seed).err().map(|why| format!("seed {seed}: {why}")))
        .collect();
    assert!(
        failed.is_empty(),
        "{} of {count} sessions failed.\n{}",
        failed.len(),
        failed.join("\n")
    );
}

fn session(seed: u64) -> Result<(), String> {
    let mut luck = Luck::of(seed + 1);
    let from = luck.below(3) * 100;
    let long = 150 + luck.below(700);
    let round = (luck.below(3) > 0).then_some((Ticks(from), Ticks(from + long)));
    let start = Start {
        at: Ticks(0),
        round,
    };
    let mut song = Song::new();
    song.edit(&mut luck);
    let (mut last, knob) = song.plan();
    let ready = Ready::new(last.clone(), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, start).unwrap();
    let mut sound = vec![[0.0; 2]; ALL + SLIDES];
    let (mut played, mut changed) = (0, 0);
    let (mut all, mut settled) = (ALL, SETTLED);
    // Where the knob is, if it was turned since the last plan was asked for.
    let mut turned = None;
    while played < all {
        if played < CHANGES {
            for _ in 0..1 + luck.below(3) {
                if luck.below(3) == 0 {
                    let x = 100.0 + luck.below(900) as f32;
                    if remote.turn(knob, "x", x).is_ok() {
                        (turned, changed) = (Some(x), changed.max(played));
                    }
                    continue;
                }
                let mut next = song.clone();
                next.edit(&mut luck);
                let when = match luck.below(3) {
                    0 => When::Now,
                    1 => When::At(played as i64 - luck.below(3_000)),
                    _ => When::At(played as i64 + luck.below(1_500)),
                };
                let (plan, _) = next.plan();
                // It's refused when too many are on their way. Then nothing has changed.
                if remote.change(plan.clone(), when, &[]).is_ok() {
                    if next.heard_late() != song.heard_late() {
                        (all, settled) = (ALL + SLIDES, SETTLED + SLIDES);
                    }
                    (song, last, turned) = (next, plan, None);
                }
            }
        }
        let much = (1 + luck.below(5_000) as usize).min(all - played);
        let before = kit::CountMemory::uses();
        player.fill(&mut sound[played..played + much]);
        let after = kit::CountMemory::uses();
        if before != after {
            return Err("it reserves or frees".into());
        }
        played += much;
        while let Some((_, at)) = remote.landed() {
            changed = changed.max(at as usize);
        }
    }
    if let Some(failed) = remote.failed() {
        return Err(format!("{failed:?}"));
    }

    let turn = |remote: &mut Remote| {
        if let Some(x) = turned {
            remote.turn(knob, "x", x).unwrap();
        }
    };
    let asks: [Ask; 1] = [(0, Box::new(turn))];
    let whole = play_on(last, start, &asks, all);
    let apart = |i: usize| {
        let [left, right] = [0, 1].map(|side| (sound[i][side] - whole[i][side]).abs());
        left.max(right)
    };
    if let Some(i) = (changed + settled..all).find(|&i| apart(i) > 0.02) {
        return Err(format!(
            "sample {i}, last changed on {changed}: {:?}, not {:?}. The knob: {turned:?}. {round:?}, {song:?}",
            sound[i], whole[i]
        ));
    }
    Ok(())
}
