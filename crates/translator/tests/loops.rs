//! What a player gives for a setting, loop by loop, each in a plan of its own. It has to sound like the same moves written down.
use common::*;
use engine::{Player, Ready, Start, Then, When};
use song::{Id, Kind, Part, Value};
use time::Ticks;
use translator::{IsSet, value_before};

mod common;

/// At 120 beats a minute.
const TICK: i64 = 25;
/// A little more than a beat, and no whole number of blocks.
const LONG: i64 = 1_001;
/// The player's first loop is ready here, in the middle of it.
const JOINS: i64 = 300;
const LOOPS: i64 = 6;

/// Which node, which setting, and some values that are far apart.
type Case = (&'static str, &'static str, [Value; 4]);

fn cases() -> Vec<Case> {
    let numbers = |all: [f64; 4]| all.map(Value::Number);
    vec![
        ("level", "level", numbers([0.0, -40.0, -6.0, -60.0])),
        ("level", "pan", numbers([-100.0, 100.0, 0.0, 60.0])),
        (
            "filter",
            "cutoff",
            numbers([200.0, 12_000.0, 900.0, 5_000.0]),
        ),
        ("filter", "resonance", numbers([0.0, 90.0, 10.0, 60.0])),
        ("drive", "tone", numbers([300.0, 15_000.0, 900.0, 20_000.0])),
        ("echo", "mix", numbers([0.0, 100.0, 30.0, 80.0])),
        ("width", "width", numbers([0.0, 200.0, 100.0, 50.0])),
        (
            "filter",
            "kind",
            ["Low", "High", "Band", "Low"].map(Value::from),
        ),
        ("mute", "mute", [false, true, false, true].map(Value::from)),
    ]
}

/// A held note that goes through one node: a saw, or one level that never changes by itself.
fn held(is: &str, level: Option<f32>) -> (Desk, Id) {
    let mut desk = Desk::default();
    desk.no_limiter();
    let track = desk.track("Held");
    let saw = |i: usize| (i % 437) as f32 / 437.0 - 0.5;
    let sound = (0..480_000).map(|i| match level {
        Some(level) => [level; 2],
        None => [saw(i) * 0.5, saw(i + 90) * 0.5],
    });
    let sample = desk.sample("held", sound.collect(), &[]);
    let kit = desk.node(track, "notes", &[]);
    let sampler = desk.node(kit, "sampler", &[]);
    desk.entry(sampler, "samples", Some(1.0), &[("sample", sample.into())]);
    desk.cable(sampler, kit);
    let moved = desk.node(track, is, &[]);
    desk.cable(kit, moved);
    let mute = desk.own(track, Part::Mute);
    desk.cable(moved, mute);
    let clip = desk.clip(track, 0.0, 16.0, 16.0, 0.0);
    desk.notes(clip, &[(0.0, 16.0, 60, 127)]);
    (desk, moved)
}

fn takes(desk: &mut Desk, node: Id, setting: &str, is: IsSet) {
    let all = &mut desk.performed.settings;
    all.entry(node).or_default().insert(setting.into(), is);
}

/// Where a loop's points are: right where it begins, and one in the middle of it.
fn points(n: i64, values: &[Value; 4]) -> [(Ticks, Value, Then); 2] {
    let value = |more: i64| values[((n + more) % 4) as usize].clone();
    [
        (Ticks(0), value(1), Then::Hold),
        (Ticks(500 + 13 * n), value(2), Then::Hold),
    ]
}

fn samples() -> usize {
    (LONG * LOOPS * TICK) as usize
}

/// The player has the setting from `JOINS` on, and each loop comes with a plan that's there this long before its moment.
fn by_loops((is, setting, values): &Case, early: i64) -> Vec<[f32; 2]> {
    let (mut desk, node) = held(is, None);
    takes(&mut desk, node, setting, IsSet::Still(values[0].clone()));
    let ready = Ready::new(desk.plan(), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    let mut sound = vec![[0.0; 2]; samples()];
    let (mut played, mut before) = (0, values[0].clone());
    for n in 0..LOOPS {
        let points = points(n, values);
        let last = points[1].1.clone();
        let is = IsSet::Loop {
            from: Ticks(n * LONG),
            long: Ticks(LONG),
            before: std::mem::replace(&mut before, last),
            points: points.into(),
        };
        takes(&mut desk, node, setting, is);
        let moment = if n == 0 { JOINS } else { n * LONG } * TICK;
        let until = (moment - early) as usize;
        player.fill(&mut sound[played..until]);
        played = until;
        remote
            .change(desk.plan(), When::At(moment), &[])
            .unwrap_or_else(|no| panic!("{no}"));
    }
    player.fill(&mut sound[played..]);
    assert_eq!(remote.failed(), None);
    sound
}

/// The same moves as automation in the arrangement.
fn written((is, setting, values): &Case) -> Vec<[f32; 2]> {
    let (mut desk, node) = held(is, None);
    let mut all = vec![(Ticks(0), values[0].clone())];
    for n in 0..LOOPS {
        for (at, value, _) in points(n, values) {
            all.push((Ticks((n * LONG + at.0).max(JOINS)), value));
        }
    }
    let curve = desk.make(
        Kind::Curve,
        &[("node", node.into()), ("setting", (*setting).into())],
    );
    for (at, value) in all {
        let point = [
            ("in", curve.into()),
            ("at", at.into()),
            ("value", value),
            ("then", "hold".into()),
        ];
        desk.make(Kind::Point, &point);
    }
    desk.hear(0.0, samples())
}

/// How far apart two sounds ever are, and on which sample.
fn apart(one: &[[f32; 2]], other: &[[f32; 2]]) -> (f32, usize) {
    let each = one.iter().zip(other).enumerate();
    let each = each.map(|(i, (a, b))| ((a[0] - b[0]).abs().max((a[1] - b[1]).abs()), i));
    each.fold(
        (0.0, 0),
        |most, one| if one.0 > most.0 { one } else { most },
    )
}

/// The slide to where a loop begins is over right there, as it is for a point in a curve, and so is the one to the middle of a loop
/// that comes then.
#[test]
fn a_players_loops_sound_like_the_same_moves_written_down() {
    for case in cases() {
        let written = written(&case);
        let still = held(case.0, None).0.hear(0.0, samples());
        assert!(apart(&written, &still).0 > 0.05, "nothing moves: {case:?}");
        for early in [4_800, 1_000] {
            let off = apart(&by_loops(&case, early), &written);
            assert!(off.0 < 1e-6, "{case:?}, {early} early: off by {off:?}");
        }
    }
}

/// Twenty loops of a level that goes all the way down and up again on a sound that never changes by itself, so each step from one
/// sample to the next is the level's. Or the same with a plain value in each plan. Gives the largest step.
fn largest_step(long: i64, early: i64, by_loops: bool) -> f32 {
    let (mut desk, node) = held("level", Some(0.5));
    let loops = 20;
    let level = |n: i64| Value::from(if n % 2 == 0 { 0.0 } else { -60.0 });
    takes(&mut desk, node, "level", IsSet::Still(level(0)));
    let ready = Ready::new(desk.plan(), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    let mut sound = vec![[0.0; 2]; (loops * long * TICK) as usize];
    let mut played = 0;
    for n in 1..loops {
        let is = match by_loops {
            true => IsSet::Loop {
                from: Ticks(n * long),
                long: Ticks(long),
                before: level(n - 1),
                points: [(Ticks(0), level(n), Then::Hold)].into(),
            },
            false => IsSet::Still(level(n)),
        };
        takes(&mut desk, node, "level", is);
        let moment = n * long * TICK;
        let until = (moment - early) as usize;
        player.fill(&mut sound[played..until]);
        played = until;
        remote.change(desk.plan(), When::At(moment), &[]).unwrap();
    }
    player.fill(&mut sound[played..]);
    // Once the note has faded in.
    let steps = sound[1_000..].windows(2);
    steps
        .map(|two| (two[1][0] - two[0][0]).abs())
        .fold(0.0, f32::max)
}

/// A loop can be as short as a sixteenth of a beat, and a plan can come too late for its moment. One that comes only just before it
/// leaves less time to slide, as it does whatever changes.
#[test]
fn a_step_where_a_loop_begins_never_clicks() {
    for long in [LONG, 61] {
        for early in [1_000, 300, 100, 0, -700] {
            let [loops, still] = [true, false].map(|by| largest_step(long, early, by));
            let what = format!("loops of {long}, {early} early: {loops}, and {still} for a value");
            assert_eq!(loops, still, "{what}");
            // Half of the full level in 5 ms is 0.002 a sample.
            assert!(loops > 0.001 && (loops < 0.0025 || early == 100), "{what}");
        }
    }
}

/// What the setting is just before these ticks, for a loop from 1,000 on that's 100 long.
#[track_caller]
fn is_before(points: &[(i64, f64, Then)], want: &[(i64, f32)]) {
    let (mut desk, node) = held("filter", None);
    let points = points
        .iter()
        .map(|(at, value, then)| (Ticks(*at), (*value).into(), *then));
    let is = IsSet::Loop {
        from: Ticks(1_000),
        long: Ticks(100),
        before: 5.0.into(),
        points: points.collect(),
    };
    takes(&mut desk, node, "resonance", is);
    Ready::new(desk.plan(), RATE).unwrap();
    let records = desk.song.records();
    for (at, want) in want {
        // The song is somewhere else than the running clock.
        let moment = (Ticks(at + 40_000), Ticks(*at));
        let is = value_before(records, &desk.performed, (node, "resonance"), moment).unwrap();
        assert!((is - want).abs() < 1e-3, "{is} at {at}, not {want}");
    }
}

#[test]
fn only_what_is_inside_the_loop_is_heard_of_a_players_points() {
    use Then::{Hold, Line};
    // Nothing before the loop, what was there until the first point, and the last value for good.
    is_before(
        &[(20, 10.0, Line), (60, 50.0, Hold)],
        &[
            (500, 5.0),
            (1_020, 5.0),
            (1_021, 11.0),
            (1_040, 30.0),
            (1_090, 50.0),
            (9_000, 50.0),
        ],
    );
    // A line from before the loop, and one past its end that's cut there.
    is_before(
        &[(-50, 0.0, Line), (50, 100.0, Line), (150, 0.0, Hold)],
        &[
            (1_000, 5.0),
            (1_010, 60.0),
            (1_050, 100.0),
            (1_100, 50.0),
            (1_150, 50.0),
            (9_000, 50.0),
        ],
    );
    // One that's held from before it. The one at its end is the next loop's.
    is_before(
        &[(-50, 70.0, Hold), (100, 20.0, Hold)],
        &[(1_000, 5.0), (1_001, 70.0), (1_100, 70.0), (9_000, 70.0)],
    );
    // Of two on one tick the later counts, in whatever order the rest is.
    is_before(
        &[(50, 80.0, Hold), (10, 20.0, Hold), (10, 30.0, Hold)],
        &[(1_010, 5.0), (1_011, 30.0), (1_051, 80.0)],
    );
    // As far away as they can be, past the range, and none at all.
    is_before(
        &[(i64::MIN, 0.0, Line), (i64::MAX, 100.0, Hold)],
        &[(1_050, 50.0), (9_000, 50.0)],
    );
    is_before(&[(0, 900.0, Hold)], &[(1_050, 100.0)]);
    is_before(&[], &[(1_050, 5.0), (9_000, 5.0)]);
}
