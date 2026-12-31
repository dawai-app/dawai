use super::*;
use crate::names::Names;
use crate::test_song::Made;
use song::{Part, Written};

const HEAD: &str = "\n\nWhat devices did, while sound went through them:";
const OFFER: &str = "Name a track in `what` to see what its devices did.";

/// What's told of these tracks, and whose numbers that needs. Nothing was measured.
fn says(made: &Made, tracks: &[Id], listed: Listed, is_named: bool) -> (String, Vec<Id>) {
    let records = made.song().records();
    let called: Vec<String> = tracks.iter().map(|&id| shown_name(records, id)).collect();
    let devices = Devices::of(&Whose {
        reading: &Reading::of(records),
        current: records,
        tracks,
        called: &called,
        listed: &listed,
        is_named,
        master: None,
    });
    let says = devices.says(&[], records.note_names());
    (says, devices.reads())
}

/// A line for each of these, as if no sound had come to any.
fn silent(made: &Made, nodes: &[Id]) -> String {
    let names = Names::new(made.song().records());
    let line = |id: &Id| {
        let name = names.name(*id);
        format!("\n{name}, turned down: no sound came to it")
    };
    nodes.iter().map(line).collect()
}

#[test]
fn they_come_in_the_order_of_the_sound_and_those_in_a_box_last() {
    let mut made = Made::new();
    let bass = made.track("Bass", 1.0);
    let [voice, saw, _] = made.bass(bass);
    let inner = made.node(voice, "compressor", "Inner");
    made.joined(saw, inner, "sound");
    made.joined(inner, voice, "out");
    let [late, early] = ["Late", "Early"].map(|name| made.node(bass, "compressor", name));
    let mute = made.own(bass, Part::Mute);
    for (from, to) in [(voice, early), (early, late), (late, mute)] {
        made.joined(from, to, "sound");
    }
    let pads = made.track("Pads", 2.0);
    let glue = made.node(pads, "compressor", "Glue");
    let both = [bass, pads];
    let (text, reads) = says(&made, &both, Listed::All, true);
    let all = [early, late, glue, inner];
    assert_eq!(text, format!("{HEAD}{}", silent(&made, &all)));
    assert_eq!(reads, all);
    // One that's off says so, and one in a box that's off too.
    made.set(glue, "on", false, "Robin");
    made.set(voice, "on", false, "Robin");
    let (text, reads) = says(&made, &both, Listed::All, true);
    assert!(text.contains("\nPads/Glue: it's off\n"), "{text}");
    assert!(text.ends_with("Inner: it's off"), "{text}");
    assert_eq!(reads, [early, late]);
}

#[test]
fn without_a_name_a_sentence_offers_them_and_of_many_twelve_are_told() {
    let mut made = Made::new();
    let bass = made.track("Bass", 1.0);
    let pads = made.track("Pads", 2.0);
    let both = [bass, pads];
    assert_eq!(says(&made, &both, Listed::All, false).0, "");
    let glue = made.node(bass, "compressor", "Glue");
    let (text, reads) = says(&made, &both, Listed::All, false);
    assert_eq!((text, reads), (format!("\n\n{OFFER}"), vec![]));
    // Whoever named another track knows how.
    let named = |id| Listed::Named(vec![id]);
    assert_eq!(says(&made, &both, named(pads), false).0, "");
    let (text, _) = says(&made, &both, named(bass), false);
    assert_eq!(text, format!("{HEAD}{}", silent(&made, &[glue])));

    for n in 0..14 {
        made.node(pads, "compressor", &format!("Extra {n}"));
    }
    let (text, reads) = says(&made, &both, Listed::All, true);
    assert_eq!(reads.len(), 12);
    let left = "\n3 more don't fit here. Name fewer tracks in `what` to see them.";
    assert!(text.ends_with(left), "{text}");
    let (text, _) = says(&made, &[pads], Listed::All, true);
    assert!(text.ends_with("\n2 more don't fit here."), "{text}");
}

#[test]
fn a_number_is_written_as_finely_as_its_range_asks_for() {
    let made = Made::new();
    let records = made.song().records();
    let down = &records.nodes().get("compressor").unwrap().shows[0];
    let shut = Setting {
        holds: Hold::Number {
            low: 0.0,
            high: 100.0,
        },
        written: Written::new(|x| format!("{x} %")),
        ..down.clone()
    };
    let says = |number: &Setting, [usual, least, most]: [f32; 3]| {
        let did = Ranged { usual, least, most };
        in_words(number, did, records.note_names())
    };
    let moves = says(down, [3.24, 0.0, 7.13]);
    assert_eq!(moves, "usually 3.2 dB, from 0 to 7.1 dB");
    assert_eq!(says(down, [3.0, 2.9, 3.1]), "3 dB throughout");
    assert_eq!(says(down, [-0.0, -0.001, 0.0]), "0 dB throughout");
    let gate = says(&shut, [99.6, 0.2, 100.0]);
    assert_eq!(gate, "usually 100 %, from 0 to 100 %");
}
