//! `shape`: a note tool on the notes of a clip. `Bass/Answer` has C2 and G#2 in its first bar, and G2 in its third.
use super::*;
use stage::{Found, note_tools};

/// The pitches in a clip, by when they start.
fn pitches(desk: &Pretend, clip: Id) -> Vec<i64> {
    let records = desk.song.made.song().records();
    let read = |id| {
        let at = records.value(id, "at").unwrap().time().unwrap();
        (at, records.value(id, "pitch").unwrap().whole().unwrap())
    };
    let mut notes: Vec<_> = records.naming_of(clip, Kind::Note).map(read).collect();
    notes.sort();
    notes.into_iter().map(|(_, pitch)| pitch).collect()
}

#[test]
fn a_whole_clip_or_only_some_bars_go_up_and_one_undo_takes_it_back() {
    let mut desk = desk();
    let clip = desk.song.answer;
    let says =
        desk.does(json!([{"shape": "bass/answer", "with": "transpose", "amount": "+12 st"}]));
    assert_eq!(says, "Bass/Answer: Transpose +12 st changed 3 notes");
    assert_eq!(pitches(&desk, clip), [48, 56, 55]);
    let undone = desk.call(crate::undo::undo, json!({}));
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(pitches(&desk, clip), [36, 44, 43]);

    let says = desk.does(json!([{"shape": "bass/answer", "with": "Octave up", "bars": "3"}]));
    assert_eq!(says, "Bass/Answer: Octave up changed 1 note");
    assert_eq!(pitches(&desk, clip), [36, 44, 55]);
}

#[test]
fn a_setting_is_read_from_amount_or_from_set_and_else_is_where_it_starts() {
    let mut desk = desk();
    let clip = desk.song.answer;
    for (more, says, first) in [
        (json!({"amount": 2}), "+2 st changed 3 notes", 38),
        (
            json!({"set": {"semitones": "-1 st"}}),
            "-1 st changed 3 notes",
            37,
        ),
        (json!({}), "0 st changed nothing", 37),
        (
            json!({"amount": null, "set": null}),
            "0 st changed nothing",
            37,
        ),
    ] {
        let mut step = json!({"shape": "bass/answer", "with": "transpose"});
        step.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        assert_eq!(
            desk.does(json!([step])),
            format!("Bass/Answer: Transpose {says}")
        );
        assert_eq!(pitches(&desk, clip)[0], first);
    }
}

#[test]
fn a_clip_is_made_and_shaped_twice_in_one_edit() {
    let mut desk = desk();
    let says = desk.does(json!([
        {"add": "clip", "to": "bass", "name": "High", "at": "17|1", "for": "2 bars", "notes": "1|1 C2 1\n2|1 D2 1"},
        {"shape": "bass/high", "with": "octave up"},
        {"shape": "bass/high", "with": "transpose", "amount": "+3 st", "bars": "2"},
    ]));
    let lines: Vec<&str> = says.lines().skip(1).collect();
    let expected = [
        "Bass/High: Octave up changed 2 notes",
        "Bass/High: Transpose +3 st changed 1 note",
    ];
    assert_eq!(lines, expected, "{says}");
    let records = desk.song.made.song().records();
    let mut clips = records.of(Kind::Clip).map(|(id, _)| id);
    let clip = clips.find(|id| records.name(*id) == Some("High")).unwrap();
    assert_eq!(pitches(&desk, clip), [48, 53]);
}

#[test]
fn a_note_that_lands_on_another_takes_it_out_and_the_reply_says_so() {
    let mut desk = desk();
    let clip = desk.song.answer;
    // One is an octave above the other, and both move.
    desk.does(json!([{"notes": "bass/answer", "are": "1|1 C2 1\n1|1 C3 1\n2|1 D2 1"}]));
    let says = desk.does(json!([{"shape": "bass/answer", "with": "octave up"}]));
    assert_eq!(says, "Bass/Answer: Octave up changed 3 notes");
    assert_eq!(pitches(&desk, clip), [48, 60, 50]);
    // An earlier step in the same edit puts two notes on one place, and the tool settles it: the longer one stays.
    let notes: Vec<Id> = {
        let records = desk.song.made.song().records();
        let at = |id: &Id| records.value(*id, "at").unwrap().time().unwrap() == time::Ticks(0);
        records.naming_of(clip, Kind::Note).filter(at).collect()
    };
    let one = notes[0];
    let says = desk.does(json!([
        {"set": {format!("{one}.pitch"): "C4", format!("{one}.len"): "2 beats"}},
        {"shape": "bass/answer", "with": "octave down", "bars": "1"},
    ]));
    let line = "Bass/Answer: Octave down changed 1 note. 1 landed on another and was taken out";
    assert!(says.ends_with(line), "{says}");
    assert_eq!(pitches(&desk, clip), [48, 50]);
}

#[test]
fn it_says_why_it_cant_and_what_can_be_done() {
    let mut desk = desk();
    let all: Vec<String> = note_tools().iter().map(|tool| tool.called()).collect();
    let all = all.join(", ");
    for (step, says) in [
        (json!({"with": "strum"}), format!("There's no note tool called \"strum\". There are: {all}")),
        (json!({}), "This step needs \"with\". Use {\"shape\": \"bass/Line\", \"with\": \"octave up\"}".into()),
        (
            json!({"with": "transpose", "set": {"grid": "1/16"}}),
            "Transpose has no \"grid\". \"set\" can have semitones".into(),
        ),
        (
            json!({"with": "octave up", "set": {"grid": 1}}),
            "Octave up has no \"grid\". It has no settings, so leave \"set\" out".into(),
        ),
        (
            json!({"with": "transpose", "amount": 1, "set": {"semitones": 2}}),
            "This sets semitones of Transpose twice. It's what \"amount\" is, so use one of the two".into(),
        ),
        (
            json!({"with": "octave up", "amount": 1}),
            "Octave up takes no \"amount\". Leave it out".into(),
        ),
        (
            json!({"with": "transpose", "amount": "60 st"}),
            "\"60 st\" can't be semitones of Transpose. It can be from -48 st to +48 st in whole numbers".into(),
        ),
        (
            json!({"with": "transpose", "amount": [1]}),
            "semitones of Transpose takes one value. Use text or a number, such as \"400 Hz\" or -6".into(),
        ),
        (
            json!({"with": "transpose", "set": 12}),
            "\"set\" takes names and values. \"set\" can have semitones".into(),
        ),
        (
            json!({"with": "octave up", "bars": "4"}),
            "Bass/Answer has no notes in bars 4. Bars count from the clip's start. Change `bars`, or leave it out for the whole clip".into(),
        ),
        (
            json!({"with": "octave up", "by": 2}),
            "A \"shape\" step has no \"by\". It has shape, with, amount, bars and set".into(),
        ),
        (
            json!({"shape": "bass", "with": "octave up"}),
            "Bass is a track. Use the name of a clip, such as bass/Answer or bass@17".into(),
        ),
    ] {
        let mut whole = json!({"shape": "bass/answer"});
        whole.as_object_mut().unwrap().extend(step.as_object().unwrap().clone());
        assert_eq!(desk.refuses(json!([whole])), format!("{says}. Nothing was changed."));
    }
    let says = desk.refuses(json!([
        {"notes": "bass/answer", "are": ""},
        {"shape": "bass/answer", "with": "octave up"},
    ]));
    assert!(
        says.starts_with("Step 2: Bass/Answer has no notes. Write some first: "),
        "{says}"
    );
}

#[test]
fn a_note_cant_leave_the_range() {
    let mut desk = desk();
    desk.does(json!([{"notes": "bass/answer", "are": "1|1 F9 1\n1|2 G9 1\n1|3 C-1 1"}]));
    for (step, says) in [
        (
            json!({"with": "transpose", "amount": 1}),
            "1 note would go above G9. Use a smaller \"amount\", or other bars",
        ),
        (
            json!({"with": "transpose", "amount": "+3 st"}),
            "2 notes would go above G9. Use a smaller \"amount\", or other bars",
        ),
        (
            json!({"with": "transpose", "amount": -1}),
            "1 note would go below C-1. Use a smaller \"amount\", or other bars",
        ),
        (
            json!({"with": "octave down"}),
            "1 note would go below C-1. Use other bars",
        ),
    ] {
        let mut whole = json!({"shape": "bass/answer"});
        whole
            .as_object_mut()
            .unwrap()
            .extend(step.as_object().unwrap().clone());
        assert_eq!(
            desk.refuses(json!([whole])),
            format!("{says}. Nothing was changed.")
        );
    }
}

/// The song's own way of telling: what's set or taken out, and nothing else.
#[test]
fn someone_elses_pitch_is_seen_first_and_a_velocity_isnt_in_the_way() {
    let mut desk = desk();
    let clip = desk.song.answer;
    let steps = json!([{"shape": "bass/answer", "with": "octave up"}]);
    let records = desk.song.made.song().records();
    let note = records.naming_of(clip, Kind::Note).next().unwrap();
    desk.song.made.set(note, "vel", 50i64, "Fern");
    desk.does(steps.clone());
    desk.song.made.set(note, "pitch", 40i64, "Fern");
    let no = desk.refuses(steps.clone());
    assert!(
        no.contains("Someone else changed this") && no.contains("Fern: "),
        "{no}"
    );
    assert!(desk.does(steps).ends_with("Octave up changed 3 notes"));
}

#[test]
fn a_velocity_is_in_the_way_of_a_note_that_would_be_taken_out() {
    let mut desk = desk();
    let clip = desk.song.answer;
    desk.does(json!([{"notes": "bass/answer", "are": "1|1 C2 .5\n1|1.1 C2 .25"}]));
    let records = desk.song.made.song().records();
    let shorter = records
        .naming_of(clip, Kind::Note)
        .find(|note| records.value(*note, "at").and_then(|at| at.time()) != Some(Ticks(0)))
        .unwrap();
    desk.song.made.set(shorter, "vel", 50i64, "Fern");
    let no = desk.refuses(json!([{"shape": "bass/answer", "with": "snap", "amount": "1/4"}]));
    assert!(
        no.contains("Someone else changed this") && no.contains("Fern: "),
        "{no}"
    );
}

#[test]
fn note_tools_are_given_5000_notes_at_most_in_one_edit() {
    let mut desk = desk();
    // 999 notes in the first bars and one in bar 70, so that it can be shaped by itself.
    let lines: String = (0..999)
        .map(|n| format!("{}|{} C2 .25\n", n / 16 + 1, 1.0 + (n % 16) as f64 / 4.0))
        .collect();
    let are = format!("{lines}70|1 C2 .25");
    desk.does(json!([{"notes": "bass/answer", "are": are}]));
    let all = json!({"shape": "bass/answer", "with": "transpose", "amount": 1});
    let steps = vec![all; 5];
    let mut more = steps.clone();
    more.push(json!({"shape": "bass/answer", "with": "transpose", "amount": 1, "bars": "70"}));
    let no = desk.refuses(json!(more));
    assert!(
        no.contains("That's 5001 notes for note tools in one edit. Shape 5000 at most: fewer bars, or the rest in another edit"),
        "{no}"
    );
    let says = desk.does(json!(steps));
    assert!(says.contains("changed 1000 notes"), "{says}");
}

#[test]
fn what_find_shows_of_every_tool_is_an_edit_that_works() {
    for tool in Found::every_tool() {
        let fields = json!({"for": [tool.name]});
        let mut desk = desk();
        let text = crate::find::find(
            desk.song.made.song().records(),
            &[],
            fields.as_object().unwrap(),
        )
        .unwrap();
        let example = text
            .split_once("Use it in an edit: ")
            .expect("an example")
            .1;
        let example = example.lines().next().unwrap();
        let step: Json = serde_json::from_str(example).expect("it's JSON");
        desk.does(json!([{"set": {"bass/answer.name": "Line"}}]));
        // Notes that every tool changes.
        desk.does(
            json!([{"notes": "bass/line", "are": "1|1.26 C2 .25\n1|2.26 D2 .25\n1|3.26 E2 .25"}]),
        );
        let says = desk.does(json!([step]));
        assert!(says.contains(" changed 3 notes"), "{example}: {says}");
    }
}
