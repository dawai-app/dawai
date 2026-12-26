use super::*;

/// The second part of a clip that's cut is named by its id.
fn no_new_id(text: &str) -> String {
    let words = text.split(' ').map(|word| {
        let is_id = word.parse::<Id>().is_ok();
        if is_id { "ID" } else { word }
    });
    words.collect::<Vec<_>>().join(" ")
}

fn sections(desk: &Pretend) -> Vec<(f64, String)> {
    let records = desk.song.made.song().records();
    let at = |id| crate::about::time_in(records, id, "at").unwrap().quarters();
    let mut all: Vec<(f64, String)> = records
        .of(Kind::Section)
        .map(|(id, _)| (at(id), records.name(id).unwrap_or_default().to_string()))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// Every clip of the timeline: where it starts and how long it is, in quarter notes.
fn clips(desk: &Pretend) -> Vec<(f64, f64)> {
    let records = desk.song.made.song().records();
    let time = |id, field| crate::about::time_in(records, id, field).map(|at| at.quarters());
    let mut all: Vec<(f64, f64)> = records
        .of(Kind::Clip)
        .filter_map(|(id, _)| Some((time(id, "at")?, time(id, "for")?)))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

#[test]
fn bars_are_added_in_the_middle_of_the_song_and_the_reply_says_what_is_where_now() {
    let mut desk = desk();
    assert_eq!(clips(&desk), [(0.0, 32.0)]);
    let says = no_new_id(&no_ids(
        &desk.does(json!([{"add": "bars", "at": "3|1", "for": "4 bars"}])),
    ));
    assert_eq!(
        says,
        "Added 4 empty bars at bar 3. What was at bar 3 is at bar 7 now, and everything after it is 4 bars later too\n\
         Bass/Answer is two now: it goes to 3|1, and ID goes on at 7|1"
    );
    assert_eq!(clips(&desk), [(0.0, 8.0), (24.0, 24.0)]);
    assert_eq!(sections(&desk), [(32.0, "Verse".to_string())]);
    let records = desk.song.made.song().records();
    let change = desk.song.made.song().since(0).next_back().unwrap();
    assert_eq!(change.moved_bars.len(), 1);
    assert_eq!(
        (change.moved_bars[0].bar, change.moved_bars[0].bars),
        (3, 4)
    );
    assert!(records.of(Kind::Section).next().is_some());
}

#[test]
fn bars_are_taken_out_and_what_was_after_moves_up() {
    let mut desk = desk();
    let says = no_new_id(&no_ids(
        &desk.does(json!([{"remove": "bars", "bars": "2-3"}])),
    ));
    assert_eq!(
        says,
        "Removed bars 2-3. What was at bar 4 is at bar 2 now, and everything after it is 2 bars earlier too\n\
         Bass/Answer is two now: it goes to 2|1, and ID goes on at 2|1"
    );
    assert_eq!(clips(&desk), [(0.0, 4.0), (4.0, 20.0)]);
    assert_eq!(sections(&desk), [(8.0, "Verse".to_string())]);
    let says = no_ids(&desk.does(json!([{"remove": "bars", "bars": "1-7"}])));
    assert!(
        says.starts_with("Removed bars 1-7. What was at bar 8 is at bar 1 now"),
        "{says}"
    );
    assert!(says.contains("Bass@1 is gone. Bass@2 is gone"), "{says}");
    assert_eq!(clips(&desk), []);
}

#[test]
fn a_later_step_goes_by_the_new_bar_numbers() {
    let mut desk = desk();
    desk.does(json!([
        {"add": "bars", "at": "5|1", "for": "2 bars"},
        {"add": "section", "name": "Drop", "at": "7|1"},
    ]));
    // Verse was at bar 5, and is at bar 7 by the time the second step names that: it's renamed.
    assert_eq!(sections(&desk), [(24.0, "Drop".to_string())]);
}

#[test]
fn past_the_end_there_is_nothing_to_move() {
    let mut desk = desk();
    let newest = desk.song.made.song().since(0).next_back().unwrap().number;
    for step in [
        json!({"add": "bars", "at": "90|1", "for": "1 bar"}),
        json!({"remove": "bars", "bars": "90-91"}),
    ] {
        let says = desk.does(json!([step]));
        assert_eq!(
            says,
            "Nothing is at bar 90 or later, so there was nothing to move"
        );
    }
    let now = desk.song.made.song().since(0).next_back().unwrap().number;
    assert_eq!(now, newest);
}

#[test]
fn bars_that_cannot_go_in_or_out_say_what_to_do_instead() {
    let mut desk = desk();
    for (step, says) in [
        (
            json!({"add": "bars", "at": "3|3", "for": "4 bars"}),
            "Bars can only be added at the start of a bar, and 3|3 isn't one. Use \"at\": \"3|1\"",
        ),
        (
            json!({"add": "bars", "at": "3|1", "for": "6 beats"}),
            "Only whole bars can be added, and \"6 beats\" isn't that here. Use \"for\": \"2 bars\"",
        ),
        (
            json!({"add": "bars", "at": "3|1"}),
            "This step needs \"for\". Use {\"add\": \"bars\"",
        ),
        (
            json!({"remove": "bars"}),
            "To take bars out, say which. Use {\"remove\": \"bars\", \"bars\": \"17-20\"}",
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.starts_with(says), "{no}");
    }
    // A thing called Bars is still removed by its name.
    desk.does(json!([{"add": "section", "name": "Bars", "at": "9|1"}]));
    let says = no_ids(&desk.does(json!([{"remove": "bars"}])));
    assert_eq!(says, "Removed the section Bars. No clip was changed");
}

#[test]
fn what_someone_else_changed_is_refused_only_where_it_would_be_cut_or_taken_away() {
    let mut desk = desk();
    let answer = desk.song.answer;
    let verse = {
        let records = desk.song.made.song().records();
        records.of(Kind::Section).next().unwrap().0
    };
    // It only moves.
    desk.song.made.set(verse, "at", quarters(20.0), "Fern");
    desk.does(json!([{"add": "bars", "at": "1|1", "for": "1 bar"}]));
    // It moves, though its name was never shown.
    desk.song.made.set(answer, "name", "Call", "Fern");
    desk.does(json!([{"remove": "bars", "bars": "1"}]));

    desk.song.made.set(answer, "name", "Reply", "Fern");
    let no = desk.refuses(json!([{"remove": "bars", "bars": "1-12"}]));
    assert!(
        no.starts_with("Someone else changed this, and you hadn't seen it yet"),
        "{no}"
    );
    // Told now, so it goes through.
    desk.does(json!([{"remove": "bars", "bars": "1-12"}]));
    assert_eq!(clips(&desk), []);
}

#[test]
fn bars_in_a_try_are_refused_with_the_step_and_the_try_stays_as_it_was() {
    let mut desk = desk();
    let set = json!({"set": {"bass.level": "-9 dB"}});
    let tries = |steps: Json| json!({"try": "longer", "steps": steps});
    desk.call(edit, tries(json!([set]))).unwrap();
    for bars in [
        json!({"add": "bars", "at": "3|1", "for": "1 bar"}),
        json!({"remove": "bars", "bars": "3"}),
    ] {
        let no = desk.call(edit, tries(json!([bars]))).unwrap_err();
        assert_eq!(
            no,
            "Bars can't be added or taken out in a try yet. Do it with a plain `edit`, before you begin the try or once \
             it's applied. Nothing was changed."
        );
        let no = desk.call(edit, tries(json!([set, bars]))).unwrap_err();
        assert!(no.starts_with("Step 2: Bars can't be added"), "{no}");
        // By itself it goes into the song.
        desk.does(json!([bars]));
    }
    let says = desk.call(look, json!({"try": "longer"})).unwrap();
    assert!(
        says.starts_with("Your try \"longer\" has 1 edit,"),
        "{says}"
    );
    desk.call(edit, json!({"apply": "longer"})).unwrap();
}
