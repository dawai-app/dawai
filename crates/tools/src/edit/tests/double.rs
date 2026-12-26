use super::*;

fn undoes(desk: &mut Pretend, steps: Json) -> String {
    let before = desk.song.made.song().records().clone();
    let says = desk.does(steps);
    desk.call(crate::undo, json!({})).unwrap();
    assert!(before == *desk.song.made.song().records(), "{says}");
    says
}

#[test]
fn a_clip_is_doubled_its_second_half_changed_and_one_undo_takes_both_back() {
    let mut desk = desk();
    let clip = json!({"add": "clip", "to": "bass", "name": "Round", "row": true, "loop": "1 bar", "notes": "1|1 C2 1\n1|3 G1 1"});
    desk.does(json!([clip]));
    let steps =
        json!([{"double": "bass/Round"}, {"notes": "bass/Round", "bars": "2", "are": "2|1 D2 1"}]);
    let says = undoes(&mut desk, steps.clone());
    assert!(
        says.starts_with("Round's loop is 2 bars now. Bar 2 is a copy of bar 1. It's in "),
        "{says}"
    );
    assert!(
        !says.contains("removed") && !says.contains("second half"),
        "{says}"
    );
    desk.does(steps);
    let notes = desk.notes("bass/Round");
    let starts: Vec<&str> = notes
        .iter()
        .filter_map(|line| line.split(' ').next())
        .collect();
    assert_eq!(starts, ["1|1", "1|3", "2|1"], "{notes:?}");
}

#[test]
fn the_reply_says_when_the_clip_in_the_song_ends_before_the_second_half_and_what_was_removed() {
    let mut desk = desk();
    let once = json!({"add": "clip", "to": "bass", "name": "Once", "at": "17|1", "loop": "2 bars", "notes": "1|1 C2 1\n3|1 G1 1"});
    let late =
        json!({"curve": "bass/filter.cutoff", "in": "bass/Once", "are": "1|1 400 Hz\n3|1 900 Hz"});
    desk.does(json!([once, late]));
    let says = desk.does(json!([{"double": "bass/Once"}]));
    assert_eq!(
        says,
        "Once's loop is 4 bars now. Bars 3-4 are a copy of bars 1-2\n\
         1 note and 1 point of automation past its old end were removed\n\
         It ends before the second half: {\"set\":{\"Bass/Once.for\":\"4 bars\"}} makes it longer"
    );
    desk.does(json!([{"set": {"Bass/Once.for": "3 bars"}}]));
    let says = desk.does(json!([{"double": "bass/Once"}]));
    assert!(says.contains("It ends before the second half"), "{says}");
    let longer = json!({"set": {"Bass/Once.for": "16 bars"}});
    let says = desk.does(json!([{"double": "bass/Once"}, longer]));
    assert!(!says.contains("second half"), "{says}");
}
