//! A plan with a mistake in it is refused, in words that say where.
mod common;
use common::*;
use engine::*;

fn refused(write: impl FnOnce(&mut Write) -> NodeId) -> String {
    let mut w = Write::default();
    let heard = write(&mut w);
    let ready = Ready::new(w.plan(tempo(120.0), heard), RATE);
    ready.err().expect("it was allowed")
}

#[test]
fn a_loop_says_which_way_it_goes() {
    let said = refused(|w| {
        let nodes = ["test_tone", "level", "test_follow", "macro"];
        let [a, b, c, d] = nodes.map(|is| w.node(is, &[]));
        w.chain(&[a, b, c]);
        w.cable(c, d, Goes::Setting("value", 10.0));
        w.cable(d, b, Goes::Setting("level", 1.0));
        b
    });
    let round = "Level (node 2) > Follow (node 3) > Macro (node 4) > Level (node 2)";
    assert_eq!(said, format!("the cables go round in a loop: {round}"));
}

#[test]
fn cables_only_go_where_they_fit() {
    let by = Goes::Setting;
    for (from, to, into, words) in [
        ("test_tone", "test_tone", Goes::Sound, "takes no Sound"),
        ("test_tone", "level", Goes::Trigger, "takes no Trigger"),
        ("lfo", "level", Goes::Sound, "gives no sound"),
        ("lfo", "level", by("volume", 1.0), "no setting \"volume\""),
        ("lfo", "lfo", by("shape", 1.0), "can't be moved by 1"),
        ("lfo", "lfo", by("cycle", 0.0), "can't be moved by 0"),
        (
            "lfo",
            "level",
            by("level", f32::NAN),
            "can't be moved by NaN",
        ),
        (
            "lfo",
            "lfo",
            by("cycle", f32::INFINITY),
            "can't be moved by inf",
        ),
        (
            "test_tone",
            "level",
            by("pan", 9.0),
            "a sound can't move pan",
        ),
    ] {
        let said = refused(|w| {
            let (from, to) = (w.node(from, &[]), w.node(to, &[]));
            w.cable(from, to, into);
            from
        });
        assert!(said.contains(words), "{said}");
    }
    let missing = refused(|w| {
        let a = w.node("level", &[]);
        w.cable(a, NodeId(99), Goes::Sound);
        a
    });
    assert_eq!(missing, "cable 1 is on node 99, which isn't there");
}

#[test]
fn settings_and_lists_are_checked() {
    let line = |points: &[_]| curve(points, Then::Line);
    for (id, set, words) in [
        ("cycle", Set::Still(99.0), "cycle goes from"),
        ("cycle", line(&[(0, 1.0), (9, 99.0)]), "cycle goes from"),
        ("cycle", line(&[(9, 1.0), (9, 2.0)]), "aren't in order"),
        ("cycle", line(&[]), "empty curve"),
        ("cycle", Set::Sample(None), "isn't a recording"),
        ("speed", Set::Still(1.0), "no setting \"speed\""),
    ] {
        let said = refused(|w| {
            w.node("lfo", &[(id, set)]);
            w.node("in", &[])
        });
        assert!(said.contains(words), "{said}");
    }
    // Curves that go round: from where, to where, how long, how far in, and their points.
    type Rounds<'a> = &'a [(i64, i64, i64, i64, &'a [(i64, f32)])];
    let patterns: [(Rounds, &str); 6] = [
        (&[(0, 9, 9, 0, &[])], "empty curve"),
        (&[(0, 9, 9, 0, &[(0, 99.0)])], "cycle goes from"),
        (&[(9, 9, 9, 0, &[(0, 1.0)])], "from tick 9 on that ends before it begins"),
        (&[(0, 9, 0, 0, &[(0, 1.0)])], "go round in 1 tick or more"),
        (&[(0, 9, 9, -1, &[(0, 1.0)])], "can't begin before its start"),
        (
            &[(0, 9, 9, 0, &[(0, 1.0)]), (8, 20, 9, 0, &[(0, 1.0)])],
            "goes on after the next one begins",
        ),
    ];
    for (patterns, words) in patterns {
        let points = |points: &[_]| match line(points) {
            Set::Curve(curve) => curve.points,
            _ => unreachable!(),
        };
        let round = |&(from, to, round, into, all): &(i64, i64, i64, i64, &[(i64, f32)])| {
            let [from, to, round, into] = [from, to, round, into].map(time::Ticks);
            CurvePattern {
                from,
                to: Some(to),
                round,
                into,
                points: points(all),
            }
        };
        let curve = Curve {
            points: points(&[(0, 1.0)]),
            patterns: patterns.iter().map(round).collect(),
        };
        let said = refused(|w| {
            w.node("lfo", &[("cycle", Set::Curve(curve))]);
            w.node("in", &[])
        });
        assert!(said.contains(words), "{said}");
    }
    let said = refused(|w| {
        let list = w.node("test_list", &[]);
        let values = vec![EntryValue::Number(1.0)];
        w.find(list).list.push(Entry { id: 4, values });
        list
    });
    assert_eq!(said, "List (node 1), entry 4: it has 1 values, not 3");
}

#[test]
fn what_is_heard_has_to_give_sound() {
    assert!(refused(|w| w.node("lfo", &[])).contains("gives no sound to hear"));
    assert_eq!(refused(|_| NodeId(5)), "there's no node 5 to hear");
    let twice = refused(|w| {
        let [a, b] = [w.node("lfo", &[]), w.node("in", &[])];
        w.find(b).id = a;
        a
    });
    assert_eq!(twice, "two nodes have the id 1");
}

#[test]
fn a_rate_no_device_has_is_refused() {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[]);
    assert!(Ready::new(w.plan(tempo(120.0), tone), 0).is_err());
}

#[test]
fn a_notes_box_says_what_cannot_go_in_it() {
    let said = refused(|w| {
        let notes = w.notes_box(&[]);
        w.inside(notes, "limiter", &[]);
        notes
    });
    assert_eq!(said, "Limiter (node 2) can't go inside a Notes box");
    let said = refused(|w| {
        let level = w.node("level", &[]);
        w.inside(level, "saw", &[]);
        level
    });
    assert_eq!(said, "Level (node 1) can't hold other nodes");
    let said = refused(|w| {
        let notes = w.notes_box(&[]);
        let (saw, out) = (w.inside(notes, "saw", &[]), w.node("out", &[]));
        w.chain(&[saw, out]);
        out
    });
    assert!(said.contains("can only leave through that box"), "{said}");
    let said = refused(|w| {
        let notes = w.notes_box(&[]);
        w.inside(notes, "saw", &[])
    });
    assert!(said.contains("hear the box instead"), "{said}");
    // What leaves a box can't come back into it.
    let said = refused(|w| {
        let notes = w.notes_box(&[]);
        let (saw, lfo) = (w.inside(notes, "saw", &[]), w.inside(notes, "lfo", &[]));
        let knob = w.node("macro", &[]);
        w.chain(&[saw, notes]);
        w.cable(lfo, knob, Goes::Setting("value", 10.0));
        w.cable(knob, saw, Goes::Setting("level", 1.0));
        notes
    });
    let round = "Notes box (node 1) > Macro (node 4) > Notes box (node 1)";
    assert!(said.ends_with(round), "{said}");
    let said = refused(|w| {
        let notes = w.notes_box(&[]);
        let lfo = w.inside(notes, "lfo", &[]);
        w.cable(lfo, notes, Goes::Setting("glide", 2.0));
        notes
    });
    assert!(
        said.ends_with("Notes box (node 1) > Notes box (node 1)"),
        "{said}"
    );
}
