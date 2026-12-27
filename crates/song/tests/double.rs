//! Doubling a clip's loop. "Clips" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::{all_nodes, by};
use song::random::Dice;
use song::*;
use std::collections::BTreeSet;
use time::Ticks;

mod common;

/// A tick of what a clip plays: the notes that begin there, with how long each sounds, and what its curve comes to.
type Tick = (BTreeSet<(i64, i64, i64)>, Option<Value>);

fn time(record: &Record, field: &str) -> i64 {
    record.get(field).unwrap().time().unwrap().0
}

/// What a curve comes to at a tick of the loop, as plan/song-format.md has it.
fn value(setting: &Setting, points: &[Timed], at: i64) -> Option<Value> {
    let next = points.iter().find(|point| point.at.0 > at);
    let Some(from) = points.iter().rfind(|point| point.at.0 <= at) else {
        return Some(next?.value.clone());
    };
    Some(match next.filter(|_| from.line) {
        Some(to) => {
            let part = (at - from.at.0) as f64 / (to.at.0 - from.at.0) as f64;
            setting.between(&from.value, &to.value, part)
        }
        None => from.value.clone(),
    })
}

/// What a clip plays for so long, tick by tick, worked out from its records alone.
fn plays(records: &Records, clip: Id, setting: &Setting, long: i64) -> Vec<Tick> {
    let record = records.get(clip).unwrap();
    let (from, repeats) = (time(record, "from"), time(record, "loop"));
    let notes = records.naming_of(clip, Kind::Note);
    let notes: Vec<&Record> = notes.map(|id| records.get(id).unwrap()).collect();
    let curve = records.naming_of(clip, Kind::Curve).next();
    let points = curve.into_iter().flat_map(|curve| {
        let points = records.naming_of(curve, Kind::Point);
        points.map(|id| {
            let point = records.get(id).unwrap();
            Timed {
                at: Ticks(time(point, "at")),
                value: point.get("value").unwrap().clone(),
                line: point.get("then").unwrap().text() == Some("line"),
            }
        })
    });
    let mut points: Vec<Timed> = points.collect();
    points.sort_by_key(|point| point.at);
    let tick = |now: i64| {
        let at = (from + now) % repeats;
        let begin = notes.iter().filter(|note| time(note, "at") == at);
        let begin = begin.map(|note| {
            let whole = |field| note.get(field).unwrap().whole().unwrap();
            // It's cut where the loop ends.
            let len = time(note, "len").min(repeats - at);
            (whole("pitch"), len, whole("vel"))
        });
        (begin.collect(), value(setting, &points, at))
    };
    (0..long).map(tick).collect()
}

fn is_same(one: &Tick, other: &Tick) -> bool {
    let number = |tick: &Tick| tick.1.as_ref().and_then(Value::number);
    let is_near = match (number(one), number(other)) {
        // Where a line is cut, its new end is rounded as all values are.
        (Some(one), Some(other)) => (one - other).abs() <= 3e-5 * one.abs().max(1e-3),
        _ => one.1 == other.1,
    };
    one.0 == other.0 && is_near
}

fn wobbler() -> (Desk, Id, Id) {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let node = desk.adds(Place::In(track), "wobbler", "Wobble");
    (desk, track, node)
}

fn note(at: i64, pitch: i64, len: i64) -> NewNote {
    let (at, len, vel) = (Ticks(at), Ticks(len), 90);
    NewNote {
        at,
        pitch,
        len,
        vel,
    }
}

fn in_the_song(track: Id, long: i64) -> ClipAt {
    let (at, long) = (Ticks(7), Some(Ticks(long)));
    ClipAt::Song { track, at, long }
}

/// With notes that ring past the loop's end, and notes and points that lie past it, also where a line goes towards one.
#[test]
fn a_clip_whose_loop_is_doubled_plays_what_it_did() {
    let (mut desk, track, node) = wobbler();
    let nodes = all_nodes();
    let info = nodes.get("wobbler").unwrap();
    let mut dice = Dice::new(1489);
    let (mut rang, mut past, mut lines) = (0, 0, 0);
    for round in 0..300 {
        let name = ["depth", "count", "shape", "hold"][round % 4];
        let setting = info.setting(name).unwrap();
        let repeats = dice.whole(1, 24);
        let mut places = BTreeSet::new();
        for _ in 0..dice.whole(0, 6) {
            places.insert((dice.whole(0, 40), dice.whole(40, 42)));
        }
        let notes = places.into_iter();
        let notes: Vec<NewNote> = notes
            .map(|(at, pitch)| note(at, pitch, dice.whole(1, 40)))
            .collect();
        let mut at = dice.whole(0, 9);
        let mut points: Vec<Timed> = vec![];
        for _ in 0..dice.whole(1, 5) {
            let value: Value = match name {
                "depth" => (dice.whole(0, 3) as f64 * 30.0).into(),
                "count" => dice.whole(1, 8).into(),
                "shape" => ["round", "square"][dice.whole(0, 1) as usize].into(),
                _ => dice.one_in(2).into(),
            };
            let line = ["depth", "count"].contains(&name) && !dice.one_in(3);
            points.push(Timed {
                at: Ticks(at),
                value,
                line,
            });
            at += dice.whole(1, 14);
        }
        let is_past = |at: Ticks| at.0 >= repeats;
        let gone = (
            notes.iter().filter(|note| is_past(note.at)).count(),
            points.iter().filter(|point| is_past(point.at)).count(),
        );
        rang += notes
            .iter()
            .filter(|note| !is_past(note.at) && is_past(Ticks(note.at.0 + note.len.0 - 1)))
            .count();
        past += gone.0;
        let two = points.windows(2);
        lines += two
            .filter(|two| two[0].line && !is_past(two[0].at) && is_past(two[1].at))
            .count();
        let curve = NewCurve {
            node,
            setting: name.into(),
            points,
        };
        let new = NewClip {
            name: "Line".into(),
            repeats: Ticks(repeats),
            from: Ticks(dice.whole(0, 30)),
            notes,
            curves: vec![curve],
            signature: None,
            to: in_the_song(track, 50),
        };
        let clip = desk.does(|draft| draft.put_clip(new)).0.clip;
        let records = desk.song.records();
        let was = records.get(clip).unwrap().clone();
        let long = 4 * repeats;
        let before = plays(records, clip, setting, long);
        let within = |records: &Records| -> BTreeSet<Id> {
            let curve = records.naming_of(clip, Kind::Curve).next().unwrap();
            let points = records.naming_of(curve, Kind::Point);
            let all = records.naming_of(clip, Kind::Note).chain(points);
            all.filter(|id| time(records.get(*id).unwrap(), "at") < repeats)
                .collect()
        };
        let first_half = within(records);

        // This also sees that undo gives back exactly what was there.
        let (_, outcome) = desk.does(|draft| draft.double_loop(clip));

        let records = desk.song.records();
        let after = plays(records, clip, setting, long);
        for (tick, (was, is)) in before.iter().zip(&after).enumerate() {
            assert!(
                is_same(was, is),
                "round {round}, {name}, tick {tick}: {was:?} was heard, and now {is:?}"
            );
        }
        assert!(
            within(records).is_superset(&first_half),
            "they keep their ids"
        );
        let is = records.get(clip).unwrap();
        assert_eq!(time(is, "loop"), 2 * repeats);
        for field in ["from", "at", "for"] {
            assert_eq!(is.get(field), was.get(field));
        }
        // A copy is a note of its own, so it doesn't ring over what comes after it.
        for note in records.naming_of(clip, Kind::Note) {
            let note = records.get(note).unwrap();
            let (at, end) = (time(note, "at"), time(note, "at") + time(note, "len"));
            assert_eq!(at / repeats, (end - 1) / repeats, "round {round}");
        }
        let told = outcome.past_end.iter();
        let told: Vec<_> = told.map(|one| (one.clip, one.notes, one.points)).collect();
        let should = Some((clip, gone.0, gone.1)).filter(|_| gone != (0, 0));
        assert_eq!(told, should.into_iter().collect::<Vec<_>>());
    }
    assert!(
        rang > 50 && past > 50 && lines > 20,
        "{rang} {past} {lines}"
    );
}

/// The player isn't copied, and the title says what was done.
#[test]
fn a_clip_in_the_grid_is_doubled_again_and_again() {
    let (mut desk, track, node) = wobbler();
    let points = [(0, 10.0), (480, 40.0)].map(|(at, value)| Timed {
        at: Ticks(at),
        value: value.into(),
        line: false,
    });
    let new = NewClip {
        name: "Beat".into(),
        repeats: Ticks(3_840),
        from: Ticks(0),
        notes: (0..4).map(|n| note(n * 960, 36, 240)).collect(),
        curves: vec![NewCurve {
            node,
            setting: "depth".into(),
            points: points.into(),
        }],
        signature: None,
        to: ClipAt::Grid {
            track,
            row: RowAt::New("Row".into()),
        },
    };
    let clip = desk.does(|draft| draft.put_clip(new)).0.clip;
    let player = desk.song.new_id(Kind::Player);
    let fields = [
        ("name", "Turns".into()),
        ("on", clip.into()),
        ("code", "".into()),
        ("seed", 1i64.into()),
        ("by", "anna".into()),
    ];
    let steps = vec![Step::make(player, fields)];
    desk.song.edit(steps, by("anna")).unwrap();
    for bars in [2, 4, 8] {
        let mut draft = desk.song.draft();
        draft.double_loop(clip).unwrap();
        let (steps, outcome) = draft.done();
        assert_eq!(outcome.past_end, []);
        let deed = outcome.deed.as_ref();
        let number = desk
            .song
            .edit_as(deed, vec![], &[], None, steps, by("anna"));
        let change = desk.song.change(number.unwrap().unwrap()).unwrap();
        let was = match bars {
            2 => "1 bar".to_string(),
            _ => format!("{} bars", bars / 2),
        };
        let title = format!("doubled the loop of \"Beat\" on Bass, from {was} to {bars} bars");
        assert_eq!(change.title.replace('\u{a0}', " "), title);
        let records = desk.song.records();
        assert_eq!(time(records.get(clip).unwrap(), "loop"), bars * 3_840);
        let notes = records.naming_of(clip, Kind::Note).count();
        assert_eq!(notes as i64, bars * 4);
        let curve = records.naming_of(clip, Kind::Curve).next().unwrap();
        let points = records.naming_of(curve, Kind::Point).count();
        assert_eq!(points as i64, bars * 2);
        assert_eq!(records.of(Kind::Player).count(), 1);
    }
}

#[test]
fn too_much_or_too_long_is_refused_and_changes_nothing() {
    let (mut desk, track, node) = wobbler();
    let clip = |notes: i64, points: i64, repeats: i64| NewClip {
        name: "Many".into(),
        repeats: Ticks(repeats),
        from: Ticks(0),
        notes: (0..notes).map(|n| note(n / 100, n % 100, 1)).collect(),
        curves: vec![NewCurve {
            node,
            setting: "depth".into(),
            points: (0..points)
                .map(|n| Timed {
                    at: Ticks(n),
                    value: ((n % 2) as f64).into(),
                    line: false,
                })
                .collect(),
        }],
        signature: None,
        to: in_the_song(track, 50),
    };
    let put = |desk: &mut Desk, new| desk.does(|draft| draft.put_clip(new)).0.clip;
    let most = put(&mut desk, clip(4_900, 100, 100));
    desk.does(|draft| draft.double_loop(most));
    let more = put(&mut desk, clip(4_901, 100, 100));
    let refusal = desk.refuses(|draft| draft.double_loop(more));
    assert!(refusal.wrong.contains("5001"), "{refusal}");
    let long = put(&mut desk, clip(1, 1, LONGEST / 2 + 1));
    let refusal = desk.refuses(|draft| draft.double_loop(long));
    assert!(refusal.wrong.contains("too long"), "{refusal}");
    let refusal = desk.refuses(|draft| draft.double_loop(track));
    assert_eq!(refusal.why, Why::NotThere);
}
