//! Writing a whole clip or curve after someone took a note or a point away, without having seen that.
use super::*;

const NOTES: &str = "1|1 C2 .5\n2|1 E2 .5\n3|1 G2 .5";
const POINTS: &str = "1|1 400 Hz\n2|1 900 Hz\n3|1 2000 Hz";

/// Takes away the one of a kind with this in a field.
fn takes(desk: &mut Pretend, kind: Kind, field: &str, is: Value, by: &str) -> u64 {
    let records = desk.song.made.song().records();
    let is_it = |(id, record): (Id, &song::Record)| (record.get(field) == Some(&is)).then_some(id);
    let id = records.of(kind).find_map(is_it).expect("there's one");
    desk.song.made.edit(vec![Step::Remove(id)], by).number
}

#[track_caller]
fn refused_once(desk: &mut Pretend, steps: &Json, parts: &[&str]) -> String {
    let no = desk.refuses(steps.clone());
    let first = "Someone else changed this, and you hadn't seen it yet:\n";
    for part in [first].iter().chain(parts) {
        assert!(no.contains(part), "{part}: {no}");
    }
    desk.does(steps.clone())
}

#[test]
fn a_note_that_someone_took_away_is_not_brought_back_unasked() {
    let mut desk = desk();
    let steps = json!([{"notes": "bass/answer", "are": NOTES}]);
    desk.does(steps.clone());
    let number = takes(&mut desk, Kind::Note, "pitch", 40i64.into(), "Fern");
    let who = format!("#{number} Fern: ");
    let parts = [
        who.as_str(),
        "How it is now:\nBass/Answer",
        "replaces Fern's work",
    ];
    let says = refused_once(&mut desk, &steps, &parts);
    assert!(says.contains("2 notes → 3, with 1 added"), "{says}");
}

#[test]
fn a_point_that_someone_took_away_is_not_brought_back_unasked() {
    let mut desk = desk();
    let steps = json!([{"curve": "bass/filter.cutoff", "are": POINTS}]);
    desk.does(steps.clone());
    let number = takes(&mut desk, Kind::Point, "value", 900.0.into(), "Fern");
    let who = format!("#{number} Fern: ");
    let parts = [
        who.as_str(),
        "\n    Points of Bass/Filter.cutoff in the song: gone 2|1 900 Hz\n",
        "is automated in the song",
        "replaces Fern's work",
    ];
    let says = refused_once(&mut desk, &steps, &parts);
    assert!(says.contains("2 points → 3, with 1 added"), "{says}");
}

/// The points go with the curve, and writing them makes a new one.
#[test]
fn nor_a_whole_curve_of_a_clip() {
    let mut desk = desk();
    let steps = json!([{"curve": "bass/filter.cutoff", "in": "bass/answer", "are": POINTS}]);
    desk.does(steps.clone());
    let number = takes(&mut desk, Kind::Curve, "setting", "cutoff".into(), "Fern");
    let who = format!("#{number} Fern: ");
    refused_once(&mut desk, &steps, &[who.as_str()]);
}

#[test]
fn it_goes_through_if_it_was_seen_or_is_somewhere_else() {
    let mut desk = desk();
    desk.does(json!([{"notes": "bass/answer", "are": NOTES}]));
    takes(&mut desk, Kind::Note, "pitch", 40i64.into(), "Fern");
    // Another place brings nothing back.
    desk.does(json!([{"notes": "bass/answer", "also": "4|1 A2 .5"}]));
    // It has looked at the clip as it is without the note.
    desk.look("bass/answer");
    desk.does(json!([{"notes": "bass/answer", "also": "2|1 E2 .5"}]));
}
