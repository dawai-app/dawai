//! Racks that are saved for other songs: the file, what's left behind, and putting one in a song. How one sounds is in
//! crates/translator/tests/saved_racks.rs. "A saved rack" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::nodes_with_a_macro;
use song::saving::SavedRack;
use song::saving::text::NotRead;
use song::*;

mod common;

const GROWL: &str = r#"{"dawai":"rack","version":1,"name":"Growl","by":"Moss","records":8}
{"id":"k1","kind":"rack","in":"t1"}
{"id":"n1","kind":"node","in":"t1","is":"wobbler","name":"One","on":true,"rack":"k1","set":{"speed":440.0}}
{"id":"n2","kind":"node","in":"t1","is":"wobbler","name":"Two","on":false,"rack":"k1"}
{"id":"n3","kind":"node","in":"t1","is":"hand","name":"Dirt","on":true,"rack":"k1"}
{"id":"w1","kind":"cable","from":"n1","to":"n2","into":"sound"}
{"id":"w2","kind":"cable","from":"n3","to":"n2","into":"speed","amount":5.0}
{"id":"w3","kind":"cable","from":"t1","to":"n1"}
{"id":"w4","kind":"cable","from":"n2","to":"t1"}
"#;

fn read(text: &str) -> Result<SavedRack, NotRead> {
    SavedRack::read(text, &nodes_with_a_macro())
}

fn right(text: &str) -> SavedRack {
    read(text).unwrap_or_else(|why| panic!("{why:?}\n{text}"))
}

fn save(desk: &Desk, rack: Id, by: Option<&str>) -> (SavedRack, Vec<String>) {
    let (saved, stayed) = SavedRack::of(desk.song.records(), rack, by).unwrap();
    let stayed = stayed.iter();
    let stayed = stayed.map(|one| format!("{} {}", one.is.word(), one.name));
    (saved, stayed.collect())
}

fn cable(draft: &mut SongDraft, from: Id, to: Id, into: &'static str) -> Result<(), Refusal> {
    let mut fields = vec![
        ("from", from.into()),
        ("to", to.into()),
        ("into", into.into()),
    ];
    if from.kind() == Kind::Track {
        fields.push(("tap", "raw".into()));
    }
    if !["sound", "trigger"].contains(&into) {
        fields.push(("amount", 5.0.into()));
    }
    let id = draft.new_id(Kind::Cable);
    draft.step(Step::make(id, fields))
}

fn inside(desk: &Desk, rack: Id) -> Vec<Id> {
    desk.song.records().naming_of(rack, Kind::Node).collect()
}

/// Everything that can't come along is there: a trigger from another track, controls from outside and to it, pins, places,
/// automation, and the rack is off.
#[test]
fn a_rack_is_saved_by_itself_and_says_what_stayed_behind() {
    let mut desk = Desk::new(nodes_with_a_macro());
    let (kick, bass) = (desk.track("Kick"), desk.track("Bass"));
    desk.adds(Place::In(bass), "tape", "Tape");
    let [one, two, three] = ["One", "Two", "Three"].map(|name| {
        let place = Place::In(bass);
        desk.adds(place, "wobbler", name)
    });
    let energy = desk.adds(Place::In(Id::SONG), "hand", "Energy");
    let rack = desk.does(|draft| draft.group(&[one, two], "Growl")).0;
    desk.does(|draft| {
        let dirt = draft.add_macro(rack, "Dirt")?;
        cable(draft, dirt, two, "speed")?;
        cable(draft, energy, one, "speed")?;
        cable(draft, energy, two, "depth")?;
        cable(draft, kick, one, "trigger")?;
        // Of this the rack lacks nothing.
        cable(draft, two, three, "trigger")?;
        draft.step(Step::set(dirt, "pinned", true))?;
        draft.step(Step::set(one, "x", 10.0))?;
        draft.step(Step::set(one, "set.speed", 440.0))?;
        draft.step(Step::set(two, "on", false))?;
        draft.switch_rack(rack, false)
    });
    let curve = desk.song.new_id(Kind::Curve);
    desk.does(|draft| {
        let of = [("node", one.into()), ("setting", "speed".into())];
        draft.step(Step::make(curve, of))?;
        let point = draft.new_id(Kind::Point);
        let at = [("in", curve.into()), ("at", time::Ticks(0).into())];
        let value = [("value", 100.0.into()), ("then", "hold".into())];
        draft.step(Step::make(point, at.into_iter().chain(value)))
    });
    let (saved, stayed) = save(&desk, rack, Some("Moss"));
    assert_eq!(saved.written(), GROWL);
    assert_eq!(right(GROWL), saved);
    assert_eq!(stayed, ["sidechain Kick", "control Energy"]);

    // The other way round, an LFO in the rack that moves something outside.
    desk.does(|draft| {
        let sway = draft.add_node(common::desk::node(Place::In(rack), "sway", "Sway"))?;
        cable(draft, sway.node, three, "depth")
    });
    let stayed = save(&desk, rack, None).1;
    assert_eq!(
        stayed,
        ["sidechain Kick", "control Three", "control Energy"]
    );

    // And it goes in the sound of another song, as a copy does.
    let mut other = Desk::new(nodes_with_a_macro());
    let pads = other.track("Pads");
    let pad = other.adds(Place::In(pads), "tape", "Pad");
    let last = other.adds(Place::In(pads), "wobbler", "Last");
    let put = |draft: &mut SongDraft| draft.put_rack(&saved, Place::After(pad), "Growl 2");
    let new = other.does(put).0;
    let records = other.song.records();
    assert_eq!(records.name(new), Some("Growl 2"));
    let ways = other.ways(pad);
    assert!(ways[0].starts_with("Pad > One > Two > Last > "), "{ways:?}");
    assert_eq!((ways.len(), other.ways(last).len()), (1, 1));
    let again = save(&other, new, Some("Moss"));
    assert_eq!(again.0.records(), saved.records());
    assert!(again.1.is_empty());
}

/// An instrument in a box, with a sample that's cut.
#[test]
fn its_samples_come_along_and_are_not_added_twice() {
    let mut desk = Desk::new(nodes_with_a_macro());
    let track = desk.track("Drums");
    let add = AddSample {
        name: "Break".into(),
        of: Recording {
            file: "break.wav".into(),
            source: Some("My break.wav".into()),
            rate: 48_000,
            frames: 1_000,
            channels: 2,
        },
        root: Some(61.0),
        beats: Some(4.0),
        loops: Some((10, 900)),
    };
    let sample = desk.does(|draft| draft.add_sample(add.clone())).0;
    let cuts = desk.song.cut(sample, &[0, 250, 500]);
    desk.does(|draft| cuts.into_iter().try_for_each(|step| draft.step(step)));
    let slices: Vec<Id> = { desk.song.records().naming_of(sample, Kind::Entry) }.collect();
    let around = desk.adds(Place::In(track), "case", "Kit");
    let tape = desk.adds(Place::In(around), "tape", "Tape");
    let line = desk.song.new_id(Kind::Entry);
    let rack = desk.does(|draft| {
        draft.step(Step::set(tape, "set.reel", sample))?;
        let of = [("in", tape.into()), ("list", "reels".into())];
        let set = [("order", 1.0.into()), ("set.reel", slices[1].into())];
        draft.step(Step::make(line, of.into_iter().chain(set)))?;
        draft.group(&[around], "Kit")
    });
    let (saved, stayed) = save(&desk, rack.0, None);
    assert!(stayed.is_empty());
    let text = saved.written();
    assert_eq!(right(&text), saved);
    let its = r#"{"id":"a1","kind":"sample","name":"Break","file":"break.wav","source":"My break.wav","rate":48000,"frames":1000,"channels":2,"root":61.0,"beats":4.0,"loop_from":10,"loop_to":900}"#;
    assert!(text.contains(its), "{text}");
    assert_eq!(text.matches(r#""list":"slices""#).count(), 3);
    assert!(
        !text.contains(r#""from":"t1""#),
        "nothing comes into it: {text}"
    );

    // In a song without it, then twice more, then after it was renamed there, and after it was changed.
    let mut other = Desk::new(nodes_with_a_macro());
    let track = other.track("Drums");
    let samples = |desk: &Desk| -> Vec<Id> {
        let all = desk.song.records().of(Kind::Sample);
        all.map(|(id, _)| id).collect()
    };
    let puts = |desk: &mut Desk| {
        let new = desk
            .does(|draft| draft.put_rack(&saved, Place::In(track), "Kit"))
            .0;
        let records = desk.song.records();
        let tape = records.naming_of(inside(desk, new)[0], Kind::Node).next();
        let its = records
            .value(tape.unwrap(), "set.reel")
            .and_then(|its| its.id());
        let line = records.naming_of(tape.unwrap(), Kind::Entry).next();
        let slice = records
            .value(line.unwrap(), "set.reel")
            .and_then(|its| its.id());
        assert_eq!(records.value(slice.unwrap(), "in"), its.map(Value::Id));
        assert_eq!(records.value(slice.unwrap(), "set.at"), Some(250i64.into()));
        its.unwrap()
    };
    let first = puts(&mut other);
    assert_eq!(puts(&mut other), first);
    other.does(|draft| draft.step(Step::set(first, "name", "Amen")));
    assert_eq!(puts(&mut other), first);
    assert_eq!(samples(&other), [first]);
    // Each time the newest one is changed, so none there is the same.
    let mut all = vec![first];
    for cuts in [&[0, 250, 501][..], &[0, 250, 500, 750], &[]] {
        let newest = all[all.len() - 1];
        let steps = match cuts {
            [] => vec![Step::set(newest, "root", 62.0)],
            cuts => other.song.cut(newest, cuts),
        };
        other.does(|draft| steps.into_iter().try_for_each(|step| draft.step(step)));
        all.push(puts(&mut other));
        assert_eq!(samples(&other), all, "{cuts:?}");
    }
    assert_eq!(other.song.records().name(first), Some("Amen"));

    let onto_master = |draft: &mut SongDraft| draft.put_rack(&saved, Place::In(Id::MAIN), "Kit");
    let no = other.refuses(onto_master);
    assert!(no.wrong.contains("the final mix"), "{no}");
}

/// Sound for one device in the rack and not for the other would come at both anywhere else.
#[test]
fn what_cant_be_copied_cant_be_saved() {
    let mut desk = Desk::new(nodes_with_a_macro());
    let track = desk.track("Bass");
    desk.adds(Place::In(track), "tape", "Tape");
    let one = desk.adds(Place::In(track), "wobbler", "One");
    let other = desk.adds(Place::After(one), "tape", "Other");
    let its = desk.adds(Place::After(other), "wobbler", "Its");
    let rack = desk.does(|draft| draft.group(&[one, its], "Growl")).0;
    let (name, place) = ("Growl 2".to_string(), Place::After(rack));
    let copy = desk.refuses(|draft| draft.copy_rack(CopyRack { rack, place, name }));
    let no = SavedRack::of(desk.song.records(), rack, None).unwrap_err();
    assert_eq!(no, copy);
    let gone = SavedRack::of(desk.song.records(), Id::new(Kind::Rack, 999), None);
    assert_eq!(gone.unwrap_err().why, Why::NotThere);
}

/// Each with what's changed in the file, and the line that's wrong with some of what it says.
#[test]
fn a_file_that_isnt_right_says_which_line() {
    let sound = r#""from":"t1","to":"n1""#;
    for (was, now, says) in [
        (
            r#""dawai":"rack""#,
            r#""dawai":"sound""#,
            "line 1: it isn't a rack",
        ),
        (r#""name":"Growl","#, "", "line 1: there's no \"name\""),
        (r#""name":"Growl""#, r#""name":"Gr\nowl""#, "line 1: name: "),
        (r#""by":"Moss""#, r#""by":7"#, "line 1: 7 isn't text"),
        (
            r#""records":8"#,
            r#""records":9"#,
            "line 1: it should have 9 records, and has 8",
        ),
        (
            r#""kind":"rack","in":"t1""#,
            r#""kind":"rack","in":"t1","name":"G""#,
            "line 2: a saved rack never has \"name\"",
        ),
        (
            r#""kind":"rack","in":"t1""#,
            r#""kind":"rack","in":"t1","on":false"#,
            "line 2: a saved rack never has \"on\"",
        ),
        (
            r#""kind":"rack","in":"t1""#,
            r#""kind":"rack","in":"t2""#,
            "line 2: its in names t2",
        ),
        (r#""speed":440.0"#, r#""speed":-440.0"#, "line 3: set.speed"),
        (
            r#""name":"One""#,
            r#""name":"One","x":1.0"#,
            "line 3: a saved rack never has \"x\"",
        ),
        (
            r#""on":false,"rack":"k1""#,
            r#""on":false"#,
            "line 4: it's on the track, but not in",
        ),
        (
            r#""on":false,"rack":"k1""#,
            r#""on":false,"rack":"k2""#,
            "line 4: its rack names k2",
        ),
        (r#""id":"n3""#, r#""id":"n2""#, "line 5: it's there twice"),
        (
            r#""name":"Dirt""#,
            r#""name":"Dirt","pinned":true"#,
            "line 5: a saved rack never has \"pinned\"",
        ),
        (
            r#""from":"n1","to":"n2""#,
            r#""from":"n1","to":"n9""#,
            "line 6: its to names n9",
        ),
        (r#""amount":5.0"#, r#""amount":500.0"#, "line 7: amount: "),
        (
            sound,
            r#""from":"t1","to":"n1","into":"sound""#,
            "line 8: the way into a rack only has",
        ),
        (
            sound,
            r#""from":"t1","to":"n3""#,
            "line 8: sound can only come in at an effect",
        ),
        (
            r#""from":"n2","to":"t1""#,
            r#""from":"n3","to":"t1""#,
            "line 9: only what gives sound",
        ),
        (r#""from":"n2","to":"t1"}"#, r#""from":"n2","#, "line 9: "),
    ] {
        assert_eq!(GROWL.matches(was).count(), 1, "{was}");
        match read(&GROWL.replace(was, now)) {
            Err(NotRead::Damaged(why)) => assert!(why.starts_with(says), "{now}: {why}"),
            read => panic!("{now}: {read:?}"),
        }
    }
    let more = |line: &str| format!("{}{line}\n", GROWL.replace(":8}", ":9}"));
    for (line, says) in [
        (
            r#"{"id":"k2","kind":"rack","in":"t1"}"#,
            "line 10: this is a second rack",
        ),
        (
            r#"{"id":"t1","kind":"track","name":"T","colour":1,"order":1.0}"#,
            "line 10: a saved rack can't have a track",
        ),
        (
            r#"{"id":"n4","kind":"node","in":"t1","is":"tape","name":"T","on":true,"rack":"k1"}"#,
            "line 8: a rack with an instrument",
        ),
    ] {
        match read(&more(line)) {
            Err(NotRead::Damaged(why)) => assert!(why.starts_with(says), "{line}: {why}"),
            read => panic!("{line}: {read:?}"),
        }
    }
    // It could still be right without its last lines, only silent.
    let lines: Vec<&str> = GROWL.lines().collect();
    for count in 0..lines.len() {
        assert!(read(&lines[..count].join("\n")).is_err(), "{count} lines");
    }
}

/// So a list can say that it needs a newer dawai, and not that it's broken.
#[test]
fn a_file_from_a_newer_dawai_says_so() {
    for (was, now, says) in [
        (
            r#""version":1"#,
            r#""version":2,"colour":3"#,
            "line 1: it was saved by a newer dawai",
        ),
        (r#""by":"Moss""#, r#""by":"Moss","colour":3"#, "line 1: "),
        (r#""is":"hand""#, r#""is":"foot""#, "line 5: "),
        (r#""speed":440.0"#, r#""spin":440.0"#, "line 3: "),
        (r#""name":"Two""#, r#""name":"Two","colour":3"#, "line 4: "),
    ] {
        assert_eq!(GROWL.matches(was).count(), 1, "{was}");
        match read(&GROWL.replace(was, now)) {
            Err(NotRead::Newer(why)) => assert!(why.starts_with(says), "{now}: {why}"),
            read => panic!("{now}: {read:?}"),
        }
    }
}

/// By what it is and what's in it, in the order of the sound, whatever their numbers are.
#[test]
fn a_saved_rack_says_what_it_is() {
    let nodes = nodes_with_a_macro();
    let about = |text: &str| {
        let rack = right(text);
        let (sort, holds) = rack.about(&nodes);
        (sort, holds.join(", "))
    };
    // A macro is only listed if there's nothing else.
    assert_eq!(about(GROWL), (RackSort::Effect, "One, Two".into()));
    let turned = GROWL
        .replace(
            r#""from":"n1","to":"n2","into":"sound""#,
            r#""from":"n2","to":"n1","into":"sound""#,
        )
        .replace(r#""from":"t1","to":"n1""#, r#""from":"t1","to":"n2""#)
        .replace(r#""from":"n2","to":"t1""#, r#""from":"n1","to":"t1""#);
    assert_eq!(about(&turned), (RackSort::Effect, "Two, One".into()));
    let macros = r#"{"dawai":"rack","version":1,"name":"Turns","records":2}
{"id":"k1","kind":"rack","in":"t1"}
{"id":"n1","kind":"node","in":"t1","is":"hand","name":"Dirt","on":true,"rack":"k1"}
"#;
    assert_eq!(about(macros), (RackSort::Control, "Dirt".into()));
}
