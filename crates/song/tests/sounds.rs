//! Sounds that come with dawai: reading one from its file, and putting it on a track.
use common::all_nodes;
use common::desk::{Desk, node};
use song::saving::{Sound, SoundSort};
use song::*;

mod common;

/// A box with a tape in it that a control lifts, through a wobbler, and a row.
const HANDS: &str = r#"{"dawai":"sound","version":1,"name":"Hands","sort":"drum","short":"Two of them","about":"A \"clap\".","words":["snap","é"]}
{"id":"n1","kind":"node","in":"t1","is":"case","name":"Hands","on":true,"set":{"level":-3.0}}
{"id":"i1","kind":"entry","in":"n1","list":"rows","order":1.0,"set":{"note":39}}
{"id":"n2","kind":"node","in":"n1","is":"tape","name":"Hand","on":true,"set":{"level":-60.0}}
{"id":"n3","kind":"node","in":"n1","is":"sway","name":"Lifts","on":true}
{"id":"n4","kind":"node","in":"n1","is":"wobbler","name":"Band","on":true,"set":{"shape":"square","speed":1600.0}}
{"id":"w1","kind":"cable","from":"n3","to":"n2","into":"level","amount":58.0}
{"id":"w2","kind":"cable","from":"n2","to":"n4","into":"sound"}
{"id":"w3","kind":"cable","from":"n4","to":"n1","into":"out"}
{"id":"w4","kind":"cable","from":"n1","to":"t1"}
"#;

fn read(text: &str) -> Result<Sound, String> {
    Sound::read("hands", text, &all_nodes())
}

fn hands() -> Sound {
    read(HANDS).unwrap_or_else(|why| panic!("{why}"))
}

fn named(desk: &Desk, track: Id, name: &str) -> Id {
    let records = desk.song.records();
    let mut all = records.of(Kind::Node).map(|(id, _)| id);
    let is_it = |id: &Id| records.track_of(*id) == Some(track) && records.name(*id) == Some(name);
    all.find(is_it).unwrap_or_else(|| panic!("no {name}"))
}

/// What's in the song now that wasn't before.
fn count(desk: &Desk) -> usize {
    desk.song.records().len()
}

#[test]
fn a_file_is_read_and_written_the_same() {
    let sound = hands();
    assert_eq!((&*sound.id, &*sound.name), ("hands", "Hands"));
    assert_eq!(
        (&*sound.short, sound.sort),
        ("Two of them", SoundSort::Drum)
    );
    assert_eq!(sound.about, "A \"clap\".");
    assert_eq!(sound.words, ["snap", "é"]);
    assert_eq!(sound.written(), HANDS);
}

/// The desk sees each time that one undo brings the song back, record for record.
#[test]
fn it_goes_on_a_new_track_an_empty_one_and_one_with_an_effect() {
    let mut desk = Desk::new(all_nodes());
    let sound = hands();
    let (new, _) = desk.does(|draft| {
        let track = draft.add_track(AddTrack {
            name: "New".into(),
            ..AddTrack::default()
        })?;
        draft.put_sound(&sound, track).map(|()| track)
    });
    let empty = desk.track("Empty");
    let before = count(&desk);
    desk.does(|draft| draft.put_sound(&sound, empty));
    assert_eq!(count(&desk) - before, 9);
    let with_effect = desk.track("With an effect");
    // It has a name that's in the sound too.
    desk.adds(Place::In(with_effect), "wobbler", "Band");
    desk.does(|draft| draft.put_sound(&sound, with_effect));
    for (track, way, band) in [
        (new, "Hands > Mute", "Band"),
        (empty, "Hands > Mute", "Band"),
        (with_effect, "Hands > Band > Mute", "Band 2"),
    ] {
        let around = named(&desk, track, "Hands");
        let ways = desk.ways(around);
        assert_eq!(ways.len(), 1);
        assert!(ways[0].starts_with(way), "{ways:?}");
        let hand = named(&desk, track, "Hand");
        let band = named(&desk, track, band);
        let records = desk.song.records();
        assert_eq!(records.value(hand, "set.level"), Some((-60.0).into()));
        assert_eq!(records.value(band, "set.speed"), Some(1600.0.into()));
        assert_eq!(records.get(band).unwrap().owner(), Some(around));
        let rows = records.naming_of(around, Kind::Entry);
        let rows: Vec<_> = rows
            .filter_map(|row| records.value(row, "set.note"))
            .collect();
        assert_eq!(rows, [39i64.into()]);
        let lifts = named(&desk, track, "Lifts");
        let mut cables = desk.song.records().of(Kind::Cable);
        let from_it = |(_, cable): &(Id, &Record)| cable.get("from") == Some(&lifts.into());
        let lifts = cables.find(from_it).unwrap().1;
        assert_eq!(lifts.get("to"), Some(&hand.into()));
        assert_eq!(lifts.get("amount"), Some(&58.0.into()));
    }
}

#[test]
fn two_of_one_sound_have_nothing_to_do_with_each_other() {
    let mut desk = Desk::new(all_nodes());
    let sound = hands();
    let [one, other] = ["One", "Other"].map(|name| {
        let track = desk.track(name);
        desk.does(|draft| draft.put_sound(&sound, track));
        named(&desk, track, "Hand")
    });
    desk.does(|draft| draft.step(Step::set(one, "set.level", -20.0)));
    let level = |id| desk.song.records().value(id, "set.level");
    assert_eq!(level(one), Some((-20.0).into()));
    assert_eq!(level(other), Some((-60.0).into()));
    // And the sound itself is as it was.
    assert_eq!(sound, hands());
}

#[test]
fn it_goes_beside_another_source_and_not_on_a_track_that_isnt_there() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Layers");
    desk.does(|draft| draft.add_node(node(Place::In(track), "tape", "Hand")));
    desk.does(|draft| draft.put_sound(&hands(), track));
    named(&desk, track, "Hand 2");
    let no = desk.refuses(|draft| draft.put_sound(&hands(), Id::new(Kind::Track, 999)));
    assert_eq!(no.why, Why::NotThere);
    let no = desk.refuses(|draft| draft.put_sound(&hands(), Id::MAIN));
    assert_eq!((no.why, no.id), (Why::NotAllowed, Some(Id::MAIN)));
    assert_eq!(no.wrong, "the final mix plays what the tracks send to it");
}

/// Each with what's changed in the file, the line that's wrong and some of what it says.
#[test]
fn a_file_that_isnt_right_says_which_line() {
    for (was, now, says) in [
        // No node has it, and this one hasn't.
        (
            "\"speed\":1600.0",
            "\"sped\":1600.0",
            "line 6: it has a setting",
        ),
        ("\"speed\":1600.0", "\"trim\":1600.0", "line 6: set.trim"),
        ("\"is\":\"sway\"", "\"is\":\"swing\"", "line 5: "),
        ("\"to\":\"n2\"", "\"to\":\"n9\"", "line 7: its to names n9"),
        (
            "\"in\":\"n1\",\"is\":\"tape\"",
            "\"in\":\"t2\",\"is\":\"tape\"",
            "line 4: its in names t2",
        ),
        (
            "\"from\":\"n4\"",
            "\"from\":\"t1\"",
            "line 9: its from names t1",
        ),
        (
            "\"to\":\"t1\"",
            "\"to\":\"t1\",\"into\":\"sound\"",
            "line 10: the way out",
        ),
        ("\"id\":\"n3\"", "\"id\":\"n2\"", "line 5: it's there twice"),
        (
            "\"in\":\"t1\"",
            "\"in\":\"n2\"",
            "line 2: it's inside itself",
        ),
        (
            "\"kind\":\"node\",\"in\":\"t1\"",
            "\"in\":\"t1\"",
            "line 2: ",
        ),
        (
            "\"sort\":\"drum\"",
            "\"sort\":\"effect\"",
            "line 1: \"sort\"",
        ),
        ("\"words\"", "\"tags\"", "line 1: there's no \"words\""),
        (
            "\"dawai\":\"sound\"",
            "\"dawai\":\"song\"",
            "line 1: it isn't a sound",
        ),
        ("\"version\":1", "\"version\":2", "line 1: "),
    ] {
        assert_eq!(HANDS.matches(was).count(), 1, "{was}");
        let why = read(&HANDS.replace(was, now)).expect_err(now);
        assert!(why.starts_with(says), "{now}: {why}");
    }
    let track = format!(
        "{HANDS}{}\n",
        r#"{"id":"t1","kind":"track","name":"T","colour":1,"order":1.0}"#
    );
    let why = read(&track).unwrap_err();
    assert!(
        why.starts_with("line 11: a sound can't have a track"),
        "{why}"
    );
    assert_eq!(read("\n").unwrap_err(), "there's nothing in it");
}
