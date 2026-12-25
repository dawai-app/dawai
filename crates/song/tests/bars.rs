//! Bars put into the whole song, or taken out of it. "Larger actions" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::{all_nodes, by};
use song::random::Dice;
use song::*;
use std::collections::BTreeMap;
use time::{Line, SignatureChange, TempoChange, Ticks, TimeMap};

mod common;

/// Long enough for every song here. What's pushed out of it isn't looked at.
const LONG: usize = 3_600;
const NONE: f64 = -1.0;

/// What the song does, tick by tick, however it's written: the tempo, the beats in a bar, which section it is, each curve, how
/// each fill is set while it's held, and on each track which clip plays and how far into its loop it is.
type Seen = BTreeMap<String, Vec<f64>>;
type Points = Vec<(i64, Value, bool)>;

fn number(value: &Value) -> f64 {
    match value {
        Value::Whole(n) => *n as f64,
        Value::Switch(on) => f64::from(u8::from(*on)),
        value => value.number().expect("it's a number"),
    }
}

/// Worked out from the points alone, in another way than the song does it.
fn goes(points: &Points, by_times: bool) -> Vec<f64> {
    let mut next = 0;
    let along = (0..LONG as i64).map(|at| {
        while points.get(next).is_some_and(|(from, ..)| *from <= at) {
            next += 1;
        }
        let Some((from, was, line)) = next.checked_sub(1).map(|n| &points[n]) else {
            return number(&points[0].1);
        };
        let Some((to, will, _)) = points.get(next).filter(|_| *line) else {
            return number(was);
        };
        let part = (at - from) as f64 / (to - from) as f64;
        let (a, b) = (number(was), number(will));
        match was {
            Value::Whole(_) => (a + (b - a) * part).round(),
            _ if by_times => a * (b / a).powf(part),
            _ => a + (b - a) * part,
        }
    });
    along.collect()
}

fn time(record: &Record, field: &str) -> i64 {
    record.get(field).unwrap().time().unwrap().0
}

fn points(records: &Records, curve: Id) -> Points {
    let all = records.naming_of(curve, Kind::Point).map(|id| {
        let point = records.get(id).unwrap();
        let line = point.get("then") == Some(&"line".into());
        (time(point, "at"), point.get("value").unwrap().clone(), line)
    });
    let mut all: Points = all.collect();
    all.sort_by_key(|(at, ..)| *at);
    all
}

/// Each line along the song with its points, and whether it goes by times. A mark holds until the next, and before the first
/// there's nothing.
fn lines(records: &Records) -> BTreeMap<String, (Points, bool)> {
    let marks = |kind, field: &str| {
        let all = records.of(kind).map(|(id, mark)| {
            let value = match kind {
                Kind::Section => (id.number() as f64).into(),
                _ => mark.get(field).unwrap().clone(),
            };
            let line = mark.get("then") == Some(&"line".into());
            (time(mark, "at"), value, line)
        });
        let mut all: Points = all.collect();
        all.sort_by_key(|(at, ..)| *at);
        if all.first().is_none_or(|(at, ..)| *at > 0) {
            all.insert(0, (0, NONE.into(), false));
        }
        (all, false)
    };
    let mut lines = BTreeMap::from([
        ("tempo".into(), marks(Kind::Tempo, "bpm")),
        ("beats".into(), marks(Kind::Signature, "top")),
        ("section".into(), marks(Kind::Section, "")),
    ]);
    for (id, curve) in records.of(Kind::Curve) {
        let setting = curve.get("setting").unwrap().text().unwrap();
        let node = curve.get("node").unwrap().id().unwrap();
        let line = (points(records, id), setting == "speed");
        lines.insert(format!("{node} {setting}"), line);
    }
    lines
}

/// What each line comes to at this place, before anything that stands there. One that goes there evenly gets there: it isn't
/// what it was a tick before.
fn comes_to(records: &Records, at: usize) -> BTreeMap<String, f64> {
    let all = lines(records)
        .into_iter()
        .map(|(name, (points, by_times))| {
            let along = goes(&points, by_times);
            let next = points.partition_point(|(from, ..)| *from < at as i64);
            let on_the_way = next.checked_sub(1).is_some_and(|n| points[n].2);
            let evenly = match points.get(next) {
                Some((to, Value::Whole(_), _)) => *to == at as i64,
                to => to.is_some(),
            };
            let gets_there = at == 0 || on_the_way && evenly;
            (name, along[if gets_there { at } else { at - 1 }])
        });
    all.collect()
}

fn seen(records: &Records, fills: &[Switched]) -> Seen {
    let all = lines(records).into_iter();
    let all = all.map(|(name, (points, by_times))| (name, goes(&points, by_times)));
    let mut seen: Seen = all.collect();
    for fill in fills {
        let mut its = ["hold", "count"].map(|s| seen.remove(&format!("{} {s}", fill.node)));
        let nothing = || vec![0.0; LONG];
        let [on, count] = [0, 1].map(|n| its[n].take().unwrap_or_else(nothing));
        let held = on.into_iter().zip(count);
        let held = held.map(|(on, count)| if on == 1.0 { count } else { NONE });
        seen.insert(held_by(fill), held.collect());
    }
    for (track, _) in records.of(Kind::Track) {
        let mut plays = vec![NONE; LONG];
        let clips = records.naming_of(track, Kind::Clip);
        for clip in clips.map(|id| records.get(id).unwrap()) {
            let name: i64 = clip.get("name").unwrap().text().unwrap().parse().unwrap();
            let [at, long, from, repeats] = ["at", "for", "from", "loop"].map(|f| time(clip, f));
            for tick in (0..long).filter(|tick| at + tick < LONG as i64) {
                let into = (from + tick) % repeats;
                let place = &mut plays[(at + tick) as usize];
                assert_eq!(*place, NONE, "two clips at once");
                *place = (name * 1_000 + into) as f64;
            }
        }
        seen.insert(format!("clip on {track}"), plays);
    }
    seen
}

fn held_by(fill: &Switched) -> String {
    format!("held {}", fill.node)
}

/// Numbers are stored with six digits, so a line that was cut can be off by as much.
#[track_caller]
fn same(is: &Seen, should: &Seen, what: &str) {
    assert!(is.keys().eq(should.keys()), "{what}");
    for ((name, is), should) in is.iter().zip(should.values()) {
        for (at, (is, should)) in is.iter().zip(should).enumerate() {
            let near = (is - should).abs() <= 1e-5 * should.abs().max(1.0);
            assert!(near, "{what}: {name} at {at} is {is}, not {should}");
        }
    }
}

/// From when until when a fill is held that's held here.
fn catch(held: &[f64], at: usize) -> Option<(usize, usize)> {
    if held[at] == NONE {
        return None;
    }
    let from = held[..at].iter().rposition(|x| *x == NONE);
    let until = held[at..].iter().position(|x| *x == NONE);
    Some((
        from.map_or(0, |last| last + 1),
        until.map_or(held.len(), |n| at + n),
    ))
}

/// The same with each fill let go that goes across this place, from there on. And how many did.
fn cut_at(mut seen: Seen, fills: &[Switched], at: usize) -> (Seen, usize) {
    let mut cut = 0;
    for fill in fills {
        let held = seen.get_mut(&held_by(fill)).unwrap();
        if let Some((_, until)) = catch(held, at).filter(|(from, _)| *from < at) {
            held[at..until].fill(NONE);
            cut += 1;
        }
    }
    (seen, cut)
}

/// What it should be with empty bars, tick by tick. `holds` is what each line has in them.
fn with_bars(
    seen: &Seen,
    holds: &BTreeMap<String, f64>,
    fills: &[Switched],
    at: usize,
    long: usize,
) -> Seen {
    let mut seen = cut_at(seen.clone(), fills, at).0;
    for (name, all) in &mut seen {
        let empty = name.starts_with("held") || name.starts_with("clip");
        let gap = match name.as_str() {
            _ if empty => NONE,
            "section" if at == 0 => NONE,
            name => holds[name],
        };
        all.splice(at..at, std::iter::repeat_n(gap, long));
        all.truncate(LONG);
    }
    seen
}

fn without_bars(seen: &Seen, fills: &[Switched], from: usize, until: usize) -> Seen {
    let mut seen = seen.clone();
    for fill in fills {
        let held = seen.get_mut(&held_by(fill)).unwrap();
        match catch(held, until) {
            Some((start, end)) if (from..until).contains(&start) => held[start..end].fill(NONE),
            // It's pressed again at the join.
            Some((start, _)) if start == until && from > 0 => held[from - 1] = NONE,
            _ => {}
        }
    }
    for all in seen.values_mut() {
        all.drain(from..until);
    }
    seen
}

fn bars(records: &Records) -> TimeMap {
    let whole = |mark: &Record, field| mark.get(field).unwrap().whole().unwrap() as u32;
    let all = records
        .of(Kind::Signature)
        .map(|(_, mark)| SignatureChange {
            at: Ticks(time(mark, "at")),
            top: whole(mark, "top"),
            bottom: whole(mark, "bottom"),
        });
    let mut all: Vec<_> = all.collect();
    all.sort_by_key(|one| one.at);
    let tempo = TempoChange {
        at: Ticks(0),
        bpm: 120.0,
        glides: false,
    };
    TimeMap::new(&all, &[tempo]).unwrap()
}

fn clip(name: &str, repeats: Ticks, from: Ticks, to: ClipAt) -> NewClip {
    NewClip {
        name: name.into(),
        repeats,
        from,
        notes: vec![],
        curves: vec![],
        signature: None,
        to,
    }
}

/// Two tracks with a bit of everything along the song. Bars are very short, so that every tick can be looked at.
fn a_song(dice: &mut Dice) -> (Desk, Vec<Switched>) {
    let mut desk = Desk::new(all_nodes());
    let tracks = ["Hats", "Bass"].map(|name| desk.track(name));
    let moved = tracks.map(|track| desk.adds(Place::In(track), "wobbler", "Wobble"));
    let filled = tracks.map(|track| desk.adds(Place::In(track), "wobbler", "Fill"));
    let never = desk.adds(Place::In(tracks[0]), "wobbler", "Never held");
    let mut draft = desk.song.draft();
    let place = |dice: &mut Dice| Ticks(dice.whole(0, 20) * 120);
    let first = |draft: &SongDraft, kind| draft.records().of(kind).next().unwrap().0;
    let signature = first(&draft, Kind::Signature);
    draft.step(Step::set(signature, "top", 2i64)).unwrap();
    draft.step(Step::set(signature, "bottom", 32i64)).unwrap();
    if dice.one_in(2) {
        let tempo = first(&draft, Kind::Tempo);
        draft.step(Step::set(tempo, "then", "line")).unwrap();
    }
    for _ in 0..dice.whole(0, 3) {
        // Not only at a bar line, so some bars are cut short.
        let at = Ticks(dice.whole(1, 40) * 60);
        let beats = vec![("top", dice.whole(1, 3).into()), ("bottom", 32i64.into())];
        draft.put_mark(Kind::Signature, at, beats).unwrap();
        let name = vec![("name", "Part".into())];
        draft.put_mark(Kind::Section, place(dice), name).unwrap();
        let at = Ticks(place(dice).0 + 120);
        let then = if dice.one_in(2) { "line" } else { "hold" };
        let bpm = dice.whole(60, 180) as f64;
        let fields = vec![("bpm", bpm.into()), ("then", then.into())];
        draft.put_mark(Kind::Tempo, at, fields).unwrap();
    }
    for (node, setting) in moved
        .into_iter()
        .flat_map(|node| ["speed", "depth", "count", "hold"].map(|setting| (node, setting)))
    {
        let points = (0..dice.whole(1, 5)).map(|_| {
            let off = if dice.one_in(3) {
                dice.whole(0, 119)
            } else {
                0
            };
            let value: Value = match setting {
                "count" => dice.whole(1, 8).into(),
                "hold" => dice.one_in(2).into(),
                _ => (dice.whole(1, 100) as f64).into(),
            };
            let line = setting != "hold" && dice.one_in(2);
            let at = Ticks(place(dice).0 + off);
            Timed { at, value, line }
        });
        let points: Vec<Timed> = points.collect();
        let of = CurveOf {
            node,
            setting: setting.into(),
            clip: None,
        };
        let jump = dice.one_in(2);
        draft.put_points(PutPoints { of, points, jump }).unwrap();
    }
    for (track, node) in tracks.into_iter().zip(filled) {
        for _ in 0..dice.whole(1, 4) {
            let from = place(dice);
            let long = dice.whole(1, 6) * if dice.one_in(3) { 50 } else { 120 };
            let hold = HoldSwitch {
                track,
                node: Some(node),
                is: "wobbler".into(),
                name: String::new(),
                switch: "hold".into(),
                with: vec![("count".into(), dice.whole(1, 8).into())],
                from,
                until: Ticks(from.0 + long),
            };
            draft.hold_switch(hold).unwrap();
        }
        // The last is the song's end, so that every section goes on until there.
        for name in 0..5 {
            let (at, long) = match name {
                4 => (Ticks(LONG as i64 - 60), Some(Ticks(4_000))),
                _ => (place(dice), Some(Ticks(dice.whole(1, 8) * 60))),
            };
            let (repeats, from) = (dice.whole(1, 4) * 90, dice.whole(0, 2) * 30);
            let to = ClipAt::Song { track, at, long };
            let new = clip(&name.to_string(), Ticks(repeats), Ticks(from), to);
            draft.put_clip(new).unwrap();
        }
    }
    let steps = draft.done().0;
    desk.song.edit(steps, by("anna")).unwrap();
    // One that nobody ever held is no reason to refuse anything.
    let fills = filled.into_iter().chain([never]).map(|node| Switched {
        node,
        switch: "hold".into(),
        with: vec!["count".into()],
    });
    (desk, fills.collect())
}

/// Bars put in and taken out again, and then others taken out, against the same worked out tick by tick.
fn goes_along(songs: u64) {
    let mut cut = 0;
    for seed in 0..songs {
        let mut dice = Dice::new(seed);
        let (mut desk, fills) = a_song(&mut dice);
        let before = seen(desk.song.records(), &fills);
        let was = desk.song.records().clone();
        let map = bars(&was);
        let at = map.next(Line::Bar, Ticks(dice.whole(0, 20) * 120));
        let place = at.0 as usize;
        // Whole bars of the signature that's there just before.
        let count = dice.whole(1, 3);
        let long = Ticks(before["beats"][place.saturating_sub(1)] as i64 * 120 * count);
        let (_, outcome) = desk.does(|draft| draft.insert_bars(at, long, &fills));
        let moved = MovedBars {
            at,
            by: long,
            bar: map.bar_beat(at).bar,
            bars: count,
        };
        assert_eq!(outcome.moved_bars, [moved]);
        let after = Ticks(at.0 + long.0);
        let now = bars(desk.song.records()).bar_beat(after);
        assert_eq!((now.bar, now.beat), (moved.bar + count, 1.0), "seed {seed}");
        let is = seen(desk.song.records(), &fills);
        let should = with_bars(
            &before,
            &comes_to(&was, place),
            &fills,
            place,
            long.0 as usize,
        );
        same(&is, &should, &format!("seed {seed}, put in at {place}"));

        let (_, outcome) = desk.does(|draft| draft.remove_bars(at, after, &fills));
        assert_eq!(outcome.moved_bars, [moved.back()], "seed {seed}");
        let again = seen(desk.song.records(), &fills);
        let (should, across) = cut_at(before, &fills, place);
        same(
            &again,
            &should,
            &format!("seed {seed}, out again at {place}"),
        );
        cut += across;

        let map = bars(desk.song.records());
        let from = map.next(Line::Bar, Ticks(dice.whole(0, 12) * 120));
        let until = map.next(Line::Bar, Ticks(from.0 + dice.whole(1, 900)));
        let (_, outcome) = desk.does(|draft| draft.remove_bars(from, until, &fills));
        let bar = map.bar_beat(from).bar;
        let moved = MovedBars {
            at: from,
            by: Ticks(from.0 - until.0),
            bar,
            bars: bar - map.bar_beat(until).bar,
        };
        assert_eq!(outcome.moved_bars, [moved], "seed {seed}");
        let now = bars(desk.song.records()).bar_beat(from);
        assert_eq!((now.bar, now.beat), (bar, 1.0), "seed {seed}");
        let [from, until] = [from, until].map(|at| at.0 as usize);
        let is = seen(desk.song.records(), &fills);
        let should = without_bars(&again, &fills, from, until);
        same(
            &is,
            &should,
            &format!("seed {seed}, without {from} to {until}"),
        );
    }
    assert!(cut as u64 > songs / 10, "too few fills were cut: {cut}");
}

#[test]
fn everything_goes_along_and_nothing_else_changes() {
    goes_along(10);
}

#[test]
#[ignore = "takes long: checks/full/tests-in-full runs it"]
fn everything_goes_along_in_full() {
    goes_along(1_000);
}

/// A track with a wobbler, in bars of 4/4, and a clip in its first eight.
fn one_track() -> (Desk, Id, Id, Id) {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let node = desk.adds(Place::In(track), "wobbler", "Wobble");
    let to = ClipAt::Song {
        track,
        at: bar(1),
        long: Some(bar(9)),
    };
    let line = clip("Line", bar(2), Ticks(0), to);
    let line = desk.does(|draft| draft.put_clip(line)).0.clip;
    (desk, track, node, line)
}

/// Where a bar begins, or how long it is until there.
fn bar(n: i64) -> Ticks {
    Ticks((n - 1) * 3_840)
}

fn puts(desk: &mut Desk, node: Id, setting: &str, all: &[(Ticks, Value, bool)]) -> Id {
    let points = all.iter().cloned();
    let points = points.map(|(at, value, line)| Timed { at, value, line });
    let put = PutPoints {
        of: CurveOf {
            node,
            setting: setting.into(),
            clip: None,
        },
        points: points.collect(),
        jump: false,
    };
    desk.does(|draft| draft.put_points(put)).0.unwrap()
}

#[test]
fn what_a_line_does_exactly_at_the_place_isnt_heard_in_the_gap() {
    let (mut desk, _, node, _) = one_track();
    let before = Ticks(bar(5).0 - 1);
    let (low, high) = (Value::from(20.0), Value::from(90.0));
    let jump = [(before, low.clone(), false), (bar(5), high.clone(), false)];
    let jump = puts(&mut desk, node, "depth", &jump);
    let arrives = [
        (bar(1), low.clone(), true),
        (bar(5), high.clone(), true),
        (bar(9), low.clone(), false),
    ];
    let arrives = puts(&mut desk, node, "speed", &arrives);
    desk.does(|draft| draft.insert_bars(bar(5), bar(3), &[]));
    let is = |curve| points(desk.song.records(), curve);
    let should = [
        (before.0, low.clone(), false),
        (bar(7).0, high.clone(), false),
    ];
    assert_eq!(is(jump), should);
    let should = [
        (bar(1).0, low.clone(), true),
        (bar(5).0, high.clone(), false),
        (bar(7).0, high, true),
        (bar(11).0, low, false),
    ];
    assert_eq!(is(arrives), should);
}

#[test]
fn a_fill_that_ends_exactly_at_the_place_isnt_held_in_the_gap() {
    let (mut desk, track, node, _) = one_track();
    let hold = HoldSwitch {
        track,
        node: Some(node),
        is: "wobbler".into(),
        name: String::new(),
        switch: "hold".into(),
        with: vec![("count".into(), 8i64.into())],
        from: Ticks(bar(5).0 - 960),
        until: bar(5),
    };
    desk.does(|draft| draft.hold_switch(hold));
    let fill = Switched {
        node,
        switch: "hold".into(),
        with: vec!["count".into()],
    };
    let mut other = Desk {
        song: desk.song.clone(),
    };
    let was = desk.song.records().clone();
    desk.does(|draft| draft.insert_bars(bar(5), bar(3), &[fill]));
    // If nobody says that it's a fill it's held on, as a mute is.
    other.does(|draft| draft.insert_bars(bar(5), bar(3), &[]));
    for curve in was.naming_of(node, Kind::Curve) {
        let [before, fill, other] =
            [&was, desk.song.records(), other.song.records()].map(|song| points(song, curve));
        assert_eq!(fill, before);
        assert_eq!(other.last().unwrap().0, bar(7).0);
    }
}

fn marks(desk: &Desk, kind: Kind) -> Vec<(i64, Id)> {
    let all = desk.song.records().of(kind);
    let mut all: Vec<_> = all.map(|(id, mark)| (time(mark, "at"), id)).collect();
    all.sort();
    all
}

#[test]
fn a_signature_and_a_section_go_on_after_the_bars_they_began_in() {
    let (mut desk, ..) = one_track();
    let named = |name: &str| vec![("name", name.into())];
    let ((verse, three), _) = desk.does(|draft| {
        draft.put_mark(Kind::Section, bar(1), named("Intro"))?;
        let verse = draft.put_mark(Kind::Section, bar(3), named("Verse"))?;
        let beats = vec![("top", 3i64.into()), ("bottom", 4i64.into())];
        Ok((verse, draft.put_mark(Kind::Signature, bar(3), beats)?))
    });
    // Bars 2 to 4, of which the last two are in 3/4.
    let end = Ticks(bar(3).0 + 2 * 2_880);
    desk.does(|draft| draft.remove_bars(bar(2), end, &[]));
    assert_eq!(marks(&desk, Kind::Signature)[1..], [(bar(2).0, three)]);
    assert_eq!(marks(&desk, Kind::Section)[1..], [(bar(2).0, verse)]);
    // The first signature can't go, so it gets the beats of the one in force. A section can.
    desk.does(|draft| draft.remove_bars(bar(1), Ticks(bar(2).0 + 2_880), &[]));
    let [(0, first)] = marks(&desk, Kind::Signature)[..] else {
        panic!("one is left");
    };
    let top = desk.song.records().value(first, "top");
    assert_eq!((first == three, top), (false, Some(3i64.into())));
    assert_eq!(marks(&desk, Kind::Section), [(0, verse)]);
}

/// A section goes on until the next one, or until the song ends. So this one doesn't go on.
#[test]
fn a_last_section_goes_with_the_last_of_its_bars() {
    let (mut desk, ..) = one_track();
    let outro = vec![("name", "Outro".into())];
    let (outro, _) = desk.does(|draft| draft.put_mark(Kind::Section, bar(5), outro));
    desk.does(|draft| draft.remove_bars(bar(4), bar(8), &[]));
    assert_eq!(marks(&desk, Kind::Section), [(bar(4).0, outro)]);
    desk.does(|draft| draft.remove_bars(bar(4), bar(5), &[]));
    assert_eq!(marks(&desk, Kind::Section), []);
}

#[test]
fn a_clip_across_is_split_and_the_clips_grid_stays() {
    let (mut desk, track, _, line) = one_track();
    let to = ClipAt::Grid {
        track,
        row: RowAt::New("Row 1".into()),
    };
    let idea = clip("Idea", bar(2), Ticks(0), to);
    let idea = desk.does(|draft| draft.put_clip(idea)).0.clip;
    let was = desk.song.records().get(idea).cloned();
    let (_, outcome) = desk.does(|draft| draft.insert_bars(bar(4), bar(3), &[]));
    let [(first, second)] = outcome.cut[..] else {
        panic!("it's cut once: {:?}", outcome.cut);
    };
    let place = |desk: &Desk, id| {
        let clip = desk.song.records().get(id).unwrap();
        (time(clip, "at"), time(clip, "for"))
    };
    assert_eq!(first, line);
    assert_eq!(place(&desk, first), (0, bar(4).0));
    assert_eq!(place(&desk, second), (bar(6).0, bar(6).0));
    // Its beginning goes, and it's still the same clip. In its middle it becomes two.
    let (_, outcome) = desk.does(|draft| draft.remove_bars(bar(4), bar(7), &[]));
    assert_eq!((outcome.cut, outcome.gone), (vec![], vec![]));
    assert_eq!(place(&desk, second), (bar(4).0, bar(5).0));
    let (_, outcome) = desk.does(|draft| draft.remove_bars(bar(5), bar(6), &[]));
    assert_eq!(outcome.cut.len(), 1);
    assert_eq!(desk.song.records().get(idea).cloned(), was);
}

#[test]
fn only_whole_bars_at_bar_lines() {
    let (mut desk, ..) = one_track();
    let no = desk.refuses(|draft| draft.insert_bars(Ticks(bar(3).0 + 960), bar(2), &[]));
    let inside = "that's inside bar 3";
    let choose = "Bars are put in and taken out whole. Choose the start of bar 3 or 4";
    assert_eq!((&*no.wrong, &*no.fix), (inside, choose));
    let no = desk.refuses(|draft| draft.insert_bars(bar(3), Ticks(960), &[]));
    let one = "Give a length in bars. One is 4 quarter notes there";
    assert_eq!(
        (&*no.wrong, &*no.fix),
        ("that isn't a number of whole bars", one)
    );
    for (at, long) in [
        (bar(3).0, 0),
        (-3_840, 3_840),
        (0, i64::MAX),
        (i64::MAX, 3_840),
    ] {
        desk.refuses(|draft| draft.insert_bars(Ticks(at), Ticks(long), &[]));
    }
    for (from, until) in [(3_840, 7_681), (960, 3_840), (3_840, 3_840), (7_680, 3_840)] {
        desk.refuses(|draft| draft.remove_bars(Ticks(from), Ticks(until), &[]));
    }
}

/// By the time the switch is looked at, the bars were noted.
#[test]
fn bars_that_were_refused_arent_told() {
    let (mut desk, track, node, _) = one_track();
    let no_switch = Switched {
        node,
        switch: "depth".into(),
        with: vec![],
    };
    let mut draft = desk.song.draft();
    assert!(draft.insert_bars(bar(2), bar(2), &[no_switch]).is_err());
    draft.step(Step::set(track, "name", "Low")).unwrap();
    assert_eq!(draft.done().1.moved_bars, []);
}
