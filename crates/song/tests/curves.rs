//! Changing a curve. "Replacing a stretch of a curve" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::{all_nodes, by};
use song::random::Dice;
use song::*;
use time::Ticks;

mod common;

fn desk() -> (Desk, Id) {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let node = desk.adds(Place::In(track), "wobbler", "Wobble");
    (desk, node)
}

fn of(node: Id, setting: &str) -> CurveOf {
    CurveOf {
        node,
        setting: setting.into(),
        clip: None,
    }
}

fn timed(at: i64, value: f64, line: bool) -> Timed {
    Timed {
        at: Ticks(at),
        value: value.into(),
        line,
    }
}

fn stretch(of: CurveOf, from: i64, until: i64, points: Vec<Timed>) -> ReplaceStretch {
    ReplaceStretch {
        of,
        from: Ticks(from),
        until: Ticks(until),
        points,
        within: None,
        ends: Ends::AsBefore,
    }
}

type Points = Vec<(i64, f64, bool)>;

fn points(records: &Records) -> Points {
    let all = records.of(Kind::Point).map(|(_, point)| {
        (
            point.get("at").unwrap().time().unwrap().0,
            point.get("value").unwrap().number().unwrap(),
            point.get("then") == Some(&"line".into()),
        )
    });
    let mut all: Points = all.collect();
    all.sort_by_key(|(at, ..)| *at);
    all
}

/// The point at this time.
fn id(records: &Records, at: i64) -> Id {
    let mut all = records.of(Kind::Point);
    let is_there = |point: &Record| point.get("at") == Some(&Value::Time(Ticks(at)));
    all.find(|(_, point)| is_there(point)).expect("a point").0
}

/// What's heard at a tick, worked out here from the rules alone.
fn heard(points: &Points, stored: f64, by_times: bool, tick: i64) -> f64 {
    let Some(first) = points.first() else {
        return stored;
    };
    let before = points.iter().rfind(|(at, ..)| *at <= tick).unwrap_or(first);
    let next = points.iter().find(|(at, ..)| *at > tick);
    match (before, next) {
        ((at, from, true), Some((end, to, _))) if *at <= tick => {
            let part = (tick - at) as f64 / (end - at) as f64;
            match by_times {
                true => from * (to / from).powf(part),
                false => from + (to - from) * part,
            }
        }
        ((_, value, _), _) => *value,
    }
}

/// A setting that goes evenly and one that goes by times, with and without a curve, and stretches with nothing to a few
/// points in them.
#[test]
fn a_new_stretch_changes_nothing_outside_it() {
    let (desk, node) = desk();
    for seed in 0..600 {
        let mut dice = Dice::new(seed);
        let (setting, by_times) = dice.pick([("depth", false), ("speed", true)]).unwrap();
        let mut any = |low, high, most| -> Points {
            let count = dice.whole(0, most);
            let mut all: Points = (0..count)
                .map(|_| {
                    let value = dice.whole(1, 100) as f64;
                    (dice.whole(low, high), value, dice.one_in(2))
                })
                .collect();
            all.sort_by_key(|(at, ..)| *at);
            all.dedup_by_key(|(at, ..)| *at);
            all
        };
        let old = any(0, 60, 5);
        let from = any(0, 40, 1).first().map_or(0, |(at, ..)| *at);
        let until = from + 1 + any(0, 25, 1).first().map_or(9, |(at, ..)| *at);
        let mut new = any(from, until, 4);
        let give = |points: &Points| -> Vec<Timed> {
            let points = points.iter();
            points.map(|(at, x, line)| timed(*at, *x, *line)).collect()
        };
        let mut desk = Desk {
            song: desk.song.clone(),
        };
        let of = of(node, setting);
        if !old.is_empty() {
            let put = PutPoints {
                of: of.clone(),
                points: give(&old),
                jump: false,
            };
            desk.does(|draft| draft.put_points(put));
        }
        assert_eq!(points(desk.song.records()), old, "seed {seed}");
        let stored = desk.song.records().value(node, &format!("set.{setting}"));
        let stored = stored.unwrap().number().unwrap();
        let change = stretch(of, from, until, give(&new));
        let mut draft = desk.song.draft();
        draft.replace_stretch(change).unwrap();
        let steps = draft.done().0;
        desk.song.edit(steps, by("anna")).unwrap();
        let is = points(desk.song.records());
        let told = format!("seed {seed}, {from} to {until}: {old:?} with {new:?} is {is:?}");
        // As the plan has it: one at the end goes a tick earlier, and the last one holds.
        if let Some(mut last) = new.pop() {
            last = (last.0.min(until - 1), last.1, false);
            new.retain(|(at, ..)| *at != last.0);
            new.push(last);
        }
        for tick in 0..100 {
            let was = |tick| heard(&old, stored, by_times, tick);
            let expected = match new.first() {
                _ if !(from..until).contains(&tick) => was(tick),
                Some((first, ..)) if tick >= *first => heard(&new, stored, by_times, tick),
                Some(_) if from > 0 => was(from - 1),
                Some((_, value, _)) => *value,
                None if from > 0 => was(from - 1),
                None => was(until),
            };
            let heard = heard(&is, stored, by_times, tick);
            let off = (heard - expected).abs() / expected;
            assert!(off < 1e-4, "at {tick} {heard}, not {expected}. {told}");
        }
    }
}

#[test]
fn a_point_on_another_replaces_it_or_makes_a_jump() {
    let (mut desk, node) = desk();
    let put = |points, jump| PutPoints {
        of: of(node, "depth"),
        points,
        jump,
    };
    let first = vec![timed(10, 20.0, true), timed(50, 60.0, true)];
    desk.does(|draft| draft.put_points(put(first, false)));
    let there = id(desk.song.records(), 50);
    let plain = vec![timed(50, 70.0, false)];
    desk.does(|draft| draft.put_points(put(plain, false)));
    let is = points(desk.song.records());
    assert_eq!(is, [(10, 20.0, true), (50, 70.0, false)]);
    assert_eq!(id(desk.song.records(), 50), there, "it's the same point");

    // The old one goes a tick earlier, and the new one goes on as that did.
    desk.does(|draft| draft.put_points(put(vec![timed(10, 90.0, false)], true)));
    let jump = [(9, 20.0, false), (10, 90.0, true), (50, 70.0, false)];
    assert_eq!(points(desk.song.records()), jump);
    // A third takes the place of the end it's nearer to.
    desk.does(|draft| draft.put_points(put(vec![timed(10, 30.0, false)], true)));
    desk.does(|draft| draft.put_points(put(vec![timed(10, 80.0, false)], true)));
    let jump = [(9, 30.0, false), (10, 80.0, true), (50, 70.0, false)];
    assert_eq!(points(desk.song.records()), jump);

    // Sideways both ends go, up and down only one.
    let to = |id, at, value: f64| MovePoint {
        id,
        at: Ticks(at),
        value: value.into(),
    };
    let later = id(desk.song.records(), 10);
    desk.does(|draft| draft.move_points(&[to(later, 20, 75.0)], false));
    let moved = [(19, 30.0, false), (20, 75.0, true), (50, 70.0, false)];
    assert_eq!(points(desk.song.records()), moved);
    // One that's moved onto another alone can make a jump too.
    let last = id(desk.song.records(), 50);
    let mut other = Desk {
        song: desk.song.clone(),
    };
    other.does(|draft| draft.move_points(&[to(last, 20, 40.0)], true));
    assert_eq!(
        points(other.song.records()),
        [(19, 40.0, false), (20, 75.0, true)]
    );
    // To the very start, where a jump has no room.
    other.does(|draft| draft.move_points(&[to(later, 0, 75.0)], false));
    assert_eq!(points(other.song.records()), [(0, 75.0, true)]);

    // Without its later end, the earlier one goes on as that did.
    desk.does(|draft| draft.remove_points(&[later]));
    let is = points(desk.song.records());
    assert_eq!(is, [(19, 30.0, true), (50, 70.0, false)]);
    let refusal = desk.refuses(|draft| draft.remove_points(&[later]));
    assert_eq!(refusal.why, Why::NotThere);
}

/// Points that are moved together are all lifted first.
#[test]
fn points_moved_together_never_take_each_others_place() {
    let (mut desk, node) = desk();
    let put = PutPoints {
        of: of(node, "depth"),
        points: [10, 20, 30, 40].map(|at| timed(at, at as f64, true)).into(),
        jump: false,
    };
    desk.does(|draft| draft.put_points(put));
    let to = |desk: &Desk, at: i64| MovePoint {
        id: id(desk.song.records(), at),
        at: Ticks(at + 10),
        value: (at as f64).into(),
    };
    let moves = [to(&desk, 10), to(&desk, 20), to(&desk, 30)];
    desk.does(|draft| draft.move_points(&moves, false));
    let is = points(desk.song.records());
    assert_eq!(is, [(20, 10.0, true), (30, 20.0, true), (40, 30.0, true)]);
}

/// Recording a knob for the first time: it doesn't jump back when a hand lets go. Everything else that was there comes back.
#[test]
fn only_a_first_recording_goes_on_after_its_end() {
    let (first, node) = desk();
    let turn = |song: &mut Song, who: &str, from, value: f64| {
        let group = song.group(&Who::new(who), "take");
        let mut change = stretch(
            of(node, "depth"),
            from,
            from + 10,
            vec![timed(from, value, false)],
        );
        change.ends = Ends::GoesOn { group };
        let mut draft = song.draft();
        let goes_on = draft.replace_stretch(change).unwrap().goes_on;
        let steps = draft.done().0;
        song.edit_group("take", steps, by(who)).unwrap();
        goes_on
    };
    let last = |song: &Song| points(song.records()).last().copied().unwrap();

    let mut song = first.song.clone();
    assert!(turn(&mut song, "anna", 10, 30.0));
    let after_one = song.clone();
    assert!(turn(&mut song, "anna", 40, 70.0));
    assert_eq!(last(&song), (40, 70.0, false));
    // One undo takes the whole take back, and the curve with it.
    let number = song.group(&Who::new("anna"), "take").unwrap();
    song.undo(number, by("anna")).unwrap();
    assert!(song.records() == first.song.records());
    // The name begins a new take, with no curve there again.
    assert!(turn(&mut song, "anna", 10, 30.0));

    // Someone else's point in between, even if it's gone again.
    for goes_again in [false, true] {
        let mut song = after_one.clone();
        let mut draft = song.draft();
        let put = PutPoints {
            of: of(node, "depth"),
            points: vec![timed(25, 50.0, false)],
            jump: false,
        };
        draft.put_points(put).unwrap();
        let steps = draft.done().0;
        song.edit(steps, by("ben")).unwrap();
        if goes_again {
            let point = id(song.records(), 25);
            song.edit(vec![Step::Remove(point)], by("ben")).unwrap();
        }
        assert!(!turn(&mut song, "anna", 40, 70.0));
        let before = if goes_again { 30.0 } else { 50.0 };
        assert_eq!(last(&song), (50, before, false));
    }
    // The history doesn't go back to the take's first edit.
    let mut song = after_one.clone();
    let mut change = stretch(of(node, "depth"), 40, 50, vec![timed(40, 70.0, false)]);
    let group = Some(9_999);
    change.ends = Ends::GoesOn { group };
    assert!(!song.draft().replace_stretch(change).unwrap().goes_on);
    // Inside what was recorded, the rest stays.
    let mut song = after_one.clone();
    assert!(turn(&mut song, "anna", 40, 70.0));
    assert!(!turn(&mut song, "anna", 20, 90.0));
    assert_eq!(last(&song), (40, 70.0, false));
    // A take of someone else's is another take, and the curve was there before it.
    assert!(!turn(&mut song, "ben", 60, 10.0));
    assert_eq!(last(&song), (70, 70.0, false));
}

#[test]
fn whoever_asks_is_told_which_settings_got_a_curve_or_lost_one() {
    let (mut desk, node) = desk();
    let track = desk.song.records().get(node).unwrap().owner().unwrap();
    let clip = desk.song.new_id(Kind::Clip);
    let fields = [
        ("in", track.into()),
        ("name", "Answer".into()),
        ("at", Value::Time(Ticks(0))),
        ("for", Value::Time(Ticks(960))),
        ("from", Value::Time(Ticks(0))),
        ("loop", Value::Time(Ticks(960))),
    ];
    let steps = vec![Step::make(clip, fields)];
    desk.song.edit(steps, by("anna")).unwrap();
    let in_song = of(node, "depth");
    let in_clip = CurveOf {
        clip: Some(clip),
        ..in_song.clone()
    };
    let mut puts = |of: &CurveOf, value| {
        let points = vec![timed(20, value, false)];
        let change = stretch(of.clone(), 10, 30, points);
        let (done, outcome) = desk.does(|draft| draft.replace_stretch(change));
        (done.curve.unwrap(), outcome.automated)
    };
    let (curve, told) = puts(&in_song, 80.0);
    let covers = None;
    assert_eq!(told, [Automated { curve, covers }]);
    let (other, told) = puts(&in_clip, 80.0);
    let covers = Some(curve);
    assert_eq!(
        told,
        [Automated {
            curve: other,
            covers
        }]
    );
    assert_eq!(puts(&in_clip, 60.0), (other, vec![]), "it had one already");

    let mut empty = |curve: Id| {
        let points = desk.song.records().naming_of(curve, Kind::Point);
        let points: Vec<Id> = points.collect();
        let (_, outcome) = desk.does(|draft| draft.remove_points(&points));
        assert_eq!(desk.song.records().get(curve), None);
        outcome.unautomated
    };
    let follows = Some(curve);
    assert_eq!(
        empty(other),
        [Unautomated {
            of: in_clip,
            follows
        }]
    );
    let follows = None;
    assert_eq!(
        empty(curve),
        [Unautomated {
            of: in_song,
            follows
        }]
    );
}

/// A sweep drawn by hand becomes a few points, and a stretch that isn't one is refused.
#[test]
fn many_values_become_few_points() {
    let (mut desk, node) = desk();
    let values = (0..=480).map(|at| timed(at, 100.0 * 2f64.powf(at as f64 / 96.0), true));
    let mut change = stretch(of(node, "speed"), 0, 480, values.collect());
    change.within = Some(0.01);
    desk.does(|draft| draft.replace_stretch(change));
    let is = points(desk.song.records());
    assert!(is.len() <= 4, "{is:?}");
    assert_eq!(is.last(), Some(&(480, 800.0, false)));
    for (from, until, at) in [(10, 10, 10), (-1, 10, 5), (10, 20, 21), (10, 20, 9)] {
        let change = stretch(
            of(node, "speed"),
            from,
            until,
            vec![timed(at, 300.0, false)],
        );
        desk.refuses(|draft| draft.replace_stretch(change));
    }
    let wrong = stretch(of(node, "nothing"), 0, 10, vec![]);
    desk.refuses(|draft| draft.replace_stretch(wrong));
}
