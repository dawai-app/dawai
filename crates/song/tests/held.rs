//! Holding a switch for a stretch of the song, as a stutter fill does. "Fills" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::{all_nodes, by};
use song::random::Dice;
use song::*;
use time::Ticks;

mod common;

fn hold(track: Id, count: i64, from: i64, until: i64) -> HoldSwitch {
    HoldSwitch {
        track,
        node: None,
        is: "wobbler".into(),
        name: "Wobble".into(),
        switch: "hold".into(),
        with: vec![("count".into(), count.into())],
        from: Ticks(from),
        until: Ticks(until),
    }
}

fn of(node: Id) -> Switched {
    Switched {
        node,
        switch: "hold".into(),
        with: vec!["count".into()],
    }
}

/// What a curve holds at each of the first moments. Nothing if there's none.
fn holds(records: &Records, node: Id, setting: &str) -> Option<Vec<Value>> {
    let mut curves = records.naming_of(node, Kind::Curve);
    let curve = curves.find(|id| records.value(*id, "setting") == Some(setting.into()))?;
    let points = records.naming_of(curve, Kind::Point).map(|id| {
        assert_eq!(records.value(id, "then"), Some("hold".into()));
        let at = records.value(id, "at").unwrap().time().unwrap().0;
        (at, records.value(id, "value").unwrap())
    });
    let mut points: Vec<_> = points.collect();
    points.sort_by_key(|(at, _)| *at);
    let value = |now| {
        let before = points.iter().rfind(|(at, _)| *at <= now);
        before.unwrap_or(&points[0]).1.clone()
    };
    Some((0..LONG).map(value).collect())
}

const LONG: i64 = 80;

/// The count at each moment that it's held.
fn held(records: &Records, node: Id) -> Vec<Option<i64>> {
    let curves = holds(records, node, "hold").zip(holds(records, node, "count"));
    let Some((hold, count)) = curves else {
        assert_eq!(records.naming_of(node, Kind::Curve).count(), 0);
        return vec![None; LONG as usize];
    };
    let both = hold.into_iter().zip(count);
    let both = both.map(|(hold, count)| (hold == true.into()).then(|| count.whole().unwrap()));
    both.collect()
}

/// Fills that are put, moved, made longer and shorter, cut and taken away at random, against the same moment by moment.
#[test]
fn it_is_held_exactly_where_it_should_be() {
    let mut went = 0;
    for seed in 0..600 {
        let mut dice = Dice::new(seed);
        let mut desk = Desk::new(all_nodes());
        let track = desk.track("Hats");
        let node = desk.adds(Place::In(track), "wobbler", "Wobble");
        let mut should: Vec<Option<i64>> = vec![None; LONG as usize];
        for _ in 0..8 {
            let from = dice.whole(0, 30);
            let until = from + dice.whole(1, 20);
            let range = from as usize..until as usize;
            let mut draft = desk.song.draft();
            match dice.whole(1, 6) {
                1 | 2 => {
                    let count = dice.whole(1, 8);
                    draft.hold_switch(hold(track, count, from, until)).unwrap();
                    should[range].fill(Some(count));
                }
                3 => {
                    draft.let_go(&of(node), Ticks(from), Ticks(until)).unwrap();
                    should[range].fill(None);
                }
                4 => {
                    let to = dice.whole(0, 40);
                    let (from, until, to_there) = (Ticks(from), Ticks(until), Ticks(to));
                    draft.move_held(&of(node), from, until, to_there).unwrap();
                    let was = should[range.clone()].to_vec();
                    should[range].fill(None);
                    should[to as usize..to as usize + was.len()].clone_from_slice(&was);
                }
                5 => {
                    let new_from = dice.whole(0, until - 1);
                    let new_until = dice.whole(from.max(new_from) + 1, 60);
                    let was = should.clone();
                    let there = (Ticks(from), Ticks(until));
                    let new = (Ticks(new_from), Ticks(new_until));
                    draft.resize_held(&of(node), there, new).unwrap();
                    should[range].fill(None);
                    for now in new_from..new_until {
                        let inside = now.clamp(from.max(new_from), until.min(new_until) - 1);
                        should[now as usize] = was[inside as usize];
                    }
                }
                _ => {
                    let at = until as usize;
                    let is_inside = at >= 2 && should[at - 2].is_some() && should[at].is_some();
                    let done = draft.cut_held(&of(node), Ticks(until));
                    assert_eq!(done.is_ok(), is_inside, "seed {seed}");
                    if is_inside {
                        should[at - 1] = None;
                    }
                }
            }
            let steps = draft.done().0;
            went += usize::from(!steps.is_empty());
            desk.song.edit(steps, by("anna")).unwrap();
            assert_eq!(held(desk.song.records(), node), should, "seed {seed}");
        }
    }
    assert!(went > 2_000, "too little happened: {went}");
}

#[test]
fn the_first_adds_the_node_and_the_last_takes_only_the_curves() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Hats");
    desk.adds(Place::In(track), "sway", "Another");
    let without = desk.song.records().clone();
    let (first, _) = desk.does(|draft| draft.hold_switch(hold(track, 4, 10, 20)));
    assert!(first.added);
    assert_eq!(desk.song.records().name(first.node), Some("Wobble"));
    // What it's set to outside is what it was, and it starts exactly here.
    let count = holds(desk.song.records(), first.node, "count").unwrap();
    assert_eq!(
        [&count[9], &count[10], &count[20]],
        [3, 4, 3].map(Value::Whole).each_ref()
    );
    let (second, outcome) = desk.does(|draft| draft.hold_switch(hold(track, 8, 20, 30)));
    assert_eq!((second.node, second.added), (first.node, false));
    assert_eq!(outcome.automated, []);
    let held = held(desk.song.records(), first.node);
    assert!(
        held[10..30].iter().all(Option::is_some),
        "one catch: {held:?}"
    );

    let of = of(first.node);
    let (_, outcome) = desk.does(|draft| draft.let_go(&of, Ticks(0), Ticks(40)));
    assert_eq!(outcome.unautomated.len(), 2);
    let records = desk.song.records();
    assert!(records.get(first.node).is_some() && without.get(first.node).is_none());

    // With two of them, whoever asks says which.
    let other = desk.adds(Place::In(track), "wobbler", "Wobble 2");
    desk.refuses(|draft| draft.hold_switch(hold(track, 4, 10, 20)));
    let mut this = hold(track, 4, 10, 20);
    this.node = Some(other);
    let (held, _) = desk.does(|draft| draft.hold_switch(this.clone()));
    assert_eq!(held.node, other);
    this.switch = "depth".into();
    desk.refuses(|draft| draft.hold_switch(this));
    let of = Switched { node: other, ..of };
    let far = (Ticks(50), Ticks(60));
    desk.refuses(|draft| draft.resize_held(&of, (Ticks(10), Ticks(20)), far));
}

/// A person can take the last point of a curve away by itself, and then the curve is still there.
#[test]
fn a_curve_without_points_holds_nothing() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Hats");
    let node = desk.adds(Place::In(track), "wobbler", "Wobble");
    let curve = desk.song.new_id(Kind::Curve);
    let fields = [("node", node.into()), ("setting", "hold".into())];
    desk.does(|draft| draft.step(Step::make(curve, fields)));
    desk.refuses(|draft| draft.cut_held(&of(node), Ticks(10)));
    let whole = (Ticks(0), Ticks(10));
    desk.does(|draft| draft.resize_held(&of(node), whole, (Ticks(0), Ticks(5))));
    assert_eq!(desk.song.records().get(curve), None);
}
