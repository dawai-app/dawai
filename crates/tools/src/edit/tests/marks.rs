//! Tempos and signatures added, moved and removed.
use super::*;

/// Every tempo and signature in order, as `look` would name it: kind, quarter note and what it is.
fn marks(desk: &Pretend) -> Vec<(Kind, f64, String)> {
    let records = desk.song.made.song().records();
    let mut all: Vec<(Kind, f64, String)> = [Kind::Tempo, Kind::Signature]
        .into_iter()
        .flat_map(|kind| records.of(kind).map(move |(id, _)| (kind, id)))
        .map(|(kind, id)| {
            let at = crate::about::time_in(records, id, "at").unwrap().quarters();
            let shown = |name| {
                let value = records.value(id, name)?;
                Some(
                    value
                        .text()
                        .map_or_else(|| value.to_string(), str::to_string),
                )
            };
            let what = match kind {
                Kind::Tempo => format!("{} {}", shown("bpm").unwrap(), shown("then").unwrap()),
                _ => format!("{}/{}", shown("top").unwrap(), shown("bottom").unwrap()),
            };
            (kind, at, what)
        })
        .collect();
    all.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
    all
}

fn says(desk: &mut Pretend, steps: Json) -> String {
    no_ids(&desk.does(steps))
}

#[test]
fn a_tempo_is_added_replaced_moved_and_removed() {
    let mut desk = desk();
    let was = marks(&desk);
    let said = says(
        &mut desk,
        json!([{"add": "tempo", "at": "9|1", "bpm": 128}]),
    );
    assert_eq!(
        said,
        "Added a tempo of 128 bpm at 9|1. It was 120 bpm there"
    );
    let said = says(
        &mut desk,
        json!([{"add": "tempo", "at": "9|1", "bpm": 126}]),
    );
    assert_eq!(said, "The tempo from 9|1 is 126 bpm now. It was 128 bpm");
    // One that's there keeps what isn't said.
    desk.does(json!([{"set": {"tempo@9.then": "line"}}]));
    desk.does(json!([{"add": "tempo", "at": "9|1", "bpm": 130}]));
    assert_eq!(marks(&desk)[1], (Kind::Tempo, 32.0, "130 line".into()));
    let said = says(
        &mut desk,
        json!([{"set": {"tempo@9.bpm": 132, "tempo@9.then": "hold"}}]),
    );
    assert!(
        said.contains("tempo@9.bpm is 132 bpm. It was 130 bpm"),
        "{said}"
    );
    let said = says(&mut desk, json!([{"set": {"tempo@9.at": "13|1"}}]));
    assert!(
        said.starts_with("tempo@13.at is 13|1. It was 9|1"),
        "{said}"
    );
    let said = says(&mut desk, json!([{"remove": "tempo@13"}]));
    assert_eq!(
        said,
        "Removed the tempo of 132 bpm at 13|1. It's 120 bpm there now"
    );
    assert_eq!(marks(&desk), was);
}

#[test]
fn a_glide_is_told_and_one_undo_takes_it_back() {
    let mut desk = desk();
    let was = marks(&desk);
    let said = says(
        &mut desk,
        json!([
            {"add": "tempo", "at": "9|1", "bpm": 132, "then": "line"},
            {"add": "tempo", "at": "13|1", "bpm": 100},
        ]),
    );
    assert_eq!(
        said,
        "Added a tempo of 132 bpm at 9|1, gliding to 100 bpm at 13|1. It was 120 bpm there\n\
         Added a tempo of 100 bpm at 13|1. It was 132 bpm there\n\
         The tempo from 9|1 glides to it"
    );
    let looked = desk.look("song");
    for one in ["132 bpm gliding to the next", "100 bpm"] {
        assert!(looked.contains(one), "{one}: {looked}");
    }
    desk.call(crate::undo, json!({})).unwrap();
    assert_eq!(marks(&desk), was);

    let said = says(
        &mut desk,
        json!([{"add": "tempo", "at": "9|1", "bpm": 90, "then": "line"}]),
    );
    assert_eq!(
        said,
        "Added a tempo of 90 bpm at 9|1. It was 120 bpm there\n\
         It has no later tempo to glide to, so it stays at 90 bpm until you add one"
    );
}

#[test]
fn a_signature_names_what_it_takes_off_the_bar_lines() {
    let mut desk = desk();
    // The song has Answer at 1|1 and the section Verse at 5|1.
    let said = says(
        &mut desk,
        json!([{"add": "signature", "at": "3|1", "is": "7/8"}]),
    );
    assert_eq!(
        said,
        "Added the signature 7/8 at 3|1. It was 4/4 there\n\
         A section doesn't begin on a bar line any more: Verse at 5|3"
    );
    let said = says(&mut desk, json!([{"remove": "signature@3"}]));
    assert_eq!(said, "Removed the signature 7/8 at 3|1. It's 4/4 there now");

    // Taking one away does it too.
    desk.does(json!([
        {"add": "signature", "at": "3|1", "is": "7/8"},
        {"add": "clip", "to": "pads", "name": "Late", "at": "5|1", "for": "1 bar"},
    ]));
    let said = says(&mut desk, json!([{"remove": "signature@3"}]));
    assert!(
        said.ends_with("\nA clip doesn't begin on a bar line any more: Pads@4|4"),
        "{said}"
    );
}

#[test]
fn every_clip_on_a_line_gets_no_line_and_five_are_counted() {
    let mut desk = desk();
    let clips: Vec<Json> = [5, 6, 7, 8, 9, 10, 11, 12]
        .map(|bar| json!({"add": "clip", "to": "pads", "at": format!("{bar}|1"), "for": "1 bar"}))
        .into();
    desk.does(Json::from(clips));
    // Two bars of 2/4 are one of 4/4, so all of them stay on lines.
    let said = says(
        &mut desk,
        json!([{"add": "signature", "at": "3|1", "is": "2/4"}]),
    );
    assert_eq!(said, "Added the signature 2/4 at 3|1. It was 4/4 there");
    let said = says(
        &mut desk,
        json!([{"set": {"signature@3.signature": "3/4"}}]),
    );
    let last = said.lines().last().unwrap();
    assert!(
        last.starts_with("5 clips and a section don't begin on a bar line any more: "),
        "{said}"
    );
    assert!(last.ends_with(" and 2 more"), "{said}");
    let said = says(&mut desk, json!([{"set": {"song.signature": "3/4"}}]));
    assert!(!said.contains("bar line"), "{said}");
}

#[test]
fn a_later_step_counts_the_new_bars_and_a_short_bar_is_told() {
    let mut desk = empty();
    let said = says(
        &mut desk,
        json!([
            {"add": "signature", "at": "2|1", "is": "2/4"},
            {"add": "tempo", "at": "4|1", "bpm": 100},
        ]),
    );
    assert!(said.contains("Added a tempo of 100 bpm at 4|1"), "{said}");
    assert_eq!(marks(&desk).last().unwrap().0, Kind::Signature);
    let tempo = &marks(&desk)[1];
    assert_eq!(tempo.1, 8.0);
    let said = says(
        &mut desk,
        json!([{"add": "signature", "at": "3|2", "is": "4/4"}]),
    );
    assert_eq!(
        said,
        "Added the signature 4/4 at 4|1. It was 2/4 there\n\
         It begins a new bar, so the bar before it is short\n\
         A section doesn't begin on a bar line any more: Verse at 6|2"
    );
}

#[test]
fn two_change_places_and_one_takes_anothers() {
    let mut desk = desk();
    desk.does(json!([
        {"add": "tempo", "at": "9|1", "bpm": 100},
        {"add": "tempo", "at": "13|1", "bpm": 140},
    ]));
    let said = says(
        &mut desk,
        json!([{"set": {"tempo@9.at": "13|1", "tempo@13.at": "9|1"}}]),
    );
    assert!(!said.contains("took the place"), "{said}");
    assert_eq!(marks(&desk)[1].2, "140 hold");
    let said = says(&mut desk, json!([{"set": {"tempo@9.at": "13|1"}}]));
    assert!(
        said.contains("It took the place of the tempo of 100 bpm"),
        "{said}"
    );
    assert_eq!(marks(&desk).len(), 3);
}

#[test]
fn the_ones_at_the_start_stay_and_each_refusal_says_what_to_do() {
    let mut desk = desk();
    desk.does(json!([
        {"add": "tempo", "at": "9|1", "bpm": 100},
        {"add": "signature", "at": "9|1", "is": "3/4"},
    ]));
    for (step, starts) in [
        (
            json!({"add": "tempo", "at": "1|1", "bpm": 128}),
            "The song has a tempo at its start already. Use {\"set\": {\"song.tempo\": 128}}",
        ),
        (
            json!({"add": "signature", "at": "1|1", "is": "7/8"}),
            "The song has a signature at its start already. Use {\"set\": {\"song.signature\": \"7/8\"}}",
        ),
        (
            json!({"set": {"tempo@9.at": "1|1"}}),
            "The song has a tempo at its start already. Use {\"set\": {\"song.tempo\": 100}}",
        ),
        (
            json!({"remove": "tempo@1"}),
            "The song always has a tempo at its start. Set it instead: {\"set\": {\"song.tempo\": 120}}",
        ),
        (
            json!({"remove": "signature@1"}),
            "The song always has a signature at its start. Set it instead: {\"set\": {\"song.signature\": \"4/4\"}}",
        ),
        (
            json!({"set": {"tempo@1.at": "5|1"}}),
            "The tempo at the start can't be moved. Add another one where you want the change",
        ),
        (
            json!({"set": {"signature@1.at": "5|1"}}),
            "The signature at the start can't be moved. Add another one where you want the change",
        ),
        (
            json!({"add": "tempo", "bpm": 128}),
            "A tempo needs a place. Use {\"add\": \"tempo\", \"at\": \"33|1\", \"bpm\": 128}",
        ),
        (
            json!({"add": "tempo", "at": "5|1"}),
            "A tempo needs \"bpm\". Use {\"add\"",
        ),
        (
            json!({"add": "signature", "is": "7/8"}),
            "A signature needs a place. Use {\"add\": \"signature\"",
        ),
        (
            json!({"add": "signature", "at": "5|1"}),
            "A signature needs \"is\". Use {\"add\"",
        ),
        (
            json!({"add": "tempo", "at": "5|1", "bpm": 1000}),
            "\"1000\" can't be \"bpm\". It can be from 20 to 400",
        ),
        (
            json!({"add": "tempo", "at": "5|1", "bpm": 90, "then": "up"}),
            "\"up\" can't be \"then\". It can be hold or line",
        ),
        (
            json!({"add": "signature", "at": "5|1", "is": "7/9"}),
            "\"7/9\" isn't a signature",
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.starts_with(starts), "{no}");
    }
}
