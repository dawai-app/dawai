//! A clip's curve, written out for as long as the clip went round. On every tick it has to be what it was.
use common::all_nodes;
use common::desk::Desk;
use song::random::Dice;
use song::*;
use time::Ticks;

mod common;

/// What a curve comes to at a tick, as plan/song-format.md has it: its first value before its first point, and its last after its
/// last.
fn value(setting: &Setting, points: &[Timed], at: i64) -> Value {
    let before = points.iter().rev().find(|point| point.at.0 <= at);
    let after = points.iter().find(|point| point.at.0 > at);
    match (before, after) {
        (Some(from), Some(to)) if from.line => {
            let part = (at - from.at.0) as f64 / (to.at.0 - from.at.0) as f64;
            setting.between(&from.value, &to.value, part)
        }
        (Some(from), _) => from.value.clone(),
        (None, Some(first)) => first.value.clone(),
        (None, None) => panic!("no points"),
    }
}

fn is_same(one: &Value, other: &Value) -> bool {
    match (one.number(), other.number()) {
        // Where a line is cut, its new end is rounded as all values are.
        (Some(one), Some(other)) => (one - other).abs() <= 3e-5 * one.abs().max(1e-3),
        _ => one == other,
    }
}

fn wobbler() -> (Desk, Id) {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let node = desk.adds(Place::In(track), "wobbler", "Wobble");
    (desk, node)
}

#[test]
fn a_curve_thats_written_out_is_the_same_on_every_tick() {
    let (desk, node) = wobbler();
    let records = desk.song.records();
    let nodes = all_nodes();
    let info = nodes.get("wobbler").unwrap();
    let mut dice = Dice::new(975);
    let mut lines_cut = 0;
    for name in ["speed", "depth", "count", "shape", "hold"] {
        let setting = info.setting(name).unwrap();
        for _ in 0..300 {
            let repeats = dice.whole(1, 40);
            // Some are beyond the round's end, and a line can go towards one of those.
            let mut points: Vec<Timed> = vec![];
            let mut at = dice.whole(0, 12);
            for _ in 0..dice.whole(1, 5) {
                let value: Value = match name {
                    "speed" => (dice.whole(1, 20_000) as f64).into(),
                    "depth" => (dice.whole(0, 3) as f64 * 30.0).into(),
                    "count" => dice.whole(1, 8).into(),
                    "shape" => ["round", "square"][dice.whole(0, 1) as usize].into(),
                    _ => dice.one_in(2).into(),
                };
                points.push(Timed {
                    at: Ticks(at),
                    value,
                    line: dice.one_in(2),
                });
                at += dice.whole(1, 20);
            }
            let from = dice.whole(0, repeats - 1);
            let long = dice.whole(1, 130);
            let curve = NewCurve {
                node,
                setting: name.into(),
                points,
            };
            let out = records.curve_written_out(&curve, Ticks(repeats), Ticks(from), Ticks(long));
            let out = out.unwrap();
            assert!(out.windows(2).all(|two| two[0].at < two[1].at), "{out:?}");
            assert!(out.iter().all(|one| (0..long).contains(&one.at.0)));
            for tick in 0..long {
                let was = value(setting, &curve.points, (from + tick) % repeats);
                let is = value(setting, &out, tick);
                assert!(
                    is_same(&was, &is),
                    "{name} on {tick} of {long}, from {from} of {repeats}: {was} was heard and {is} is written\n{curve:?}\n{out:?}"
                );
            }
            let last = curve.points.last().unwrap();
            lines_cut += usize::from(last.at.0 > repeats && long > repeats);
        }
    }
    assert!(lines_cut > 100, "{lines_cut}");
}

#[test]
fn it_writes_no_more_points_than_it_needs() {
    let (desk, node) = wobbler();
    let records = desk.song.records();
    let out = |points: &[(i64, f64, bool)]| {
        let points = points.iter().map(|(at, value, line)| Timed {
            at: Ticks(*at),
            value: (*value).into(),
            line: *line,
        });
        let curve = NewCurve {
            node,
            setting: "depth".into(),
            points: points.collect(),
        };
        let out = records.curve_written_out(&curve, Ticks(100), Ticks(0), Ticks(400));
        let out = out.unwrap().into_iter();
        let out = out.map(|one| (one.at.0, one.value.number().unwrap(), one.line));
        out.collect::<Vec<_>>()
    };
    // It never moves, so it's said once, and not in every round.
    assert_eq!(out(&[(0, 20.0, false)]), [(0, 20.0, false)]);
    // Up and down again, without a jump where it comes round.
    let up_and_down = out(&[(0, 0.0, true), (50, 80.0, true), (100, 0.0, false)]);
    assert_eq!(up_and_down.len(), 9, "{up_and_down:?}");
    // Up, and then a jump back.
    let up = out(&[(0, 0.0, true), (100, 80.0, false)]);
    assert_eq!(
        up[..3],
        [(0, 0.0, true), (99, 79.2, false), (100, 0.0, true)]
    );
    assert_eq!(up.len(), 8, "{up:?}");
}
