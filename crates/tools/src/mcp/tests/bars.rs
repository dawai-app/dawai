//! Another agent puts bars in or takes them out, and what one that goes by bar numbers reads and may do.
use super::*;

const AGAIN: &str =
    "Send it again with the numbers you mean. The same again goes by the numbers as they are now.";

fn edit(desk: &Desk, me: &str, step: Value) -> (String, bool) {
    call(desk, "edit", json!({"me": me, "steps": [step]}))
}

fn does(desk: &Desk, me: &str, step: Value) -> String {
    let (says, is_refused) = edit(desk, me, step);
    assert!(!is_refused, "{says}");
    says
}

fn cue(desk: &Desk, me: &str, does: Value) -> (String, bool) {
    call(desk, "cue", json!({"me": me, "do": [does]}))
}

/// Ann and Ben have both looked at a song with a section at bar 9.
fn two() -> (Desk, Arc<Mutex<Stand>>) {
    let (desk, stand) = desk();
    look(&desk, json!({"me": "Ann"}));
    look(&desk, json!({"me": "Ben"}));
    does(
        &desk,
        "Ann",
        json!({"add": "section", "name": "Drop", "at": "9|1"}),
    );
    look(&desk, json!({"me": "Ben"}));
    (desk, stand)
}

fn longer(desk: &Desk) {
    does(
        desk,
        "Ann",
        json!({"add": "bars", "at": "5|1", "for": "4 bars"}),
    );
}

fn section(at: &str) -> Value {
    json!({"add": "section", "name": "Back", "at": at})
}

#[test]
fn an_edit_with_a_place_is_refused_once_after_bars_went_in() {
    let (desk, stand) = two();
    longer(&desk);
    let newest = || {
        stand
            .lock()
            .unwrap()
            .stage
            .song()
            .since(0)
            .next_back()
            .unwrap()
            .number
    };
    let number = newest();
    let (no, is_refused) = edit(&desk, "Ben", section("13|1"));
    assert!(is_refused);
    assert_eq!(
        no,
        format!(
            "Bar numbers have changed. Ann's #{number} put in 4 bars at bar 5: what was at bar 5 is at bar 9 now, and \
             everything after it is 4 bars later too. {AGAIN}"
        )
    );
    assert_eq!(newest(), number, "nothing was done");
    let says = does(&desk, "Ben", section("13|1"));
    assert!(!says.contains("Bar numbers"), "{says}");
    // Ann did it, so Ann is never told.
    let says = does(&desk, "Ann", section("21|1"));
    assert!(!says.contains("Bar numbers"), "{says}");
}

#[test]
fn an_undo_by_someone_else_is_told_too_and_a_stop_is_never_held_up() {
    let (desk, _) = two();
    longer(&desk);
    let (says, is_refused) = cue(&desk, "Ben", json!({"stop": true}));
    assert!(!is_refused, "{says}");
    assert!(
        says.starts_with("Bar numbers have changed. Ann's #"),
        "{says}"
    );
    let (says, _) = cue(&desk, "Ben", json!({"stop": true}));
    assert!(!says.contains("Bar numbers"), "{says}");
    does(&desk, "Ben", section("13|1"));

    let (says, is_refused) = call(&desk, "undo", json!({"me": "Ann"}));
    assert!(!is_refused, "{says}");
    let (no, is_refused) = cue(&desk, "Ben", json!({"play": "13|1"}));
    assert!(is_refused, "{no}");
    assert!(
        no.contains("took out bars 5-8: what was at bar 9 is at bar 5 now, and everything after it is 4 bars earlier too"),
        "{no}"
    );
    let (says, is_refused) = cue(&desk, "Ben", json!({"play": "9|1"}));
    assert!(!is_refused, "{says}");
}

#[test]
fn what_goes_by_no_bar_numbers_is_done_with_the_line_before_the_reply() {
    let (desk, _) = two();
    longer(&desk);
    let says = does(&desk, "Ben", json!({"set": {"song.name": "Night"}}));
    assert!(says.starts_with("Bar numbers have changed."), "{says}");

    does(&desk, "Ann", json!({"remove": "bars", "bars": "2"}));
    let (says, _) = call(&desk, "find", json!({"me": "Ben", "for": ["bars"]}));
    assert!(
        says.starts_with("Bar numbers have changed. Ann's #")
            && says.contains("took out bar 2: what was at bar 3"),
        "{says}"
    );
}

#[test]
fn hear_with_bars_a_cue_at_a_bar_and_an_older_try_are_refused_once() {
    let (desk, _) = two();
    for (tool, fields) in [
        ("hear", json!({"bars": "1-2"})),
        ("cue", json!({"do": [{"loop": "bars 1-2"}]})),
        ("cue", json!({"do": [{"back": "bass"}], "when": "bar 33"})),
        (
            "edit",
            json!({"steps": [{"set": {"section@9.name": "Up"}}]}),
        ),
    ] {
        let mut fields = fields;
        fields["me"] = "Ben".into();
        does(
            &desk,
            "Ann",
            json!({"add": "bars", "at": "1|1", "for": "1 bar"}),
        );
        let (no, is_refused) = call(&desk, tool, fields.clone());
        assert!(is_refused && no.ends_with(AGAIN), "{tool} {fields}: {no}");
        let (says, _) = call(&desk, tool, fields.clone());
        assert!(!says.contains("Bar numbers"), "{tool} {fields}: {says}");
    }
    let step = json!({"add": "section", "name": "Outro", "at": "41|1"});
    let (says, is_refused) = call(
        &desk,
        "edit",
        json!({"me": "Ben", "try": "end", "steps": [step]}),
    );
    assert!(!is_refused, "{says}");
    longer(&desk);
    let (no, is_refused) = call(&desk, "edit", json!({"me": "Ben", "apply": "end"}));
    assert!(is_refused, "{no}");
    assert!(
        no.contains(" Your private tries still go by the old places. "),
        "{no}"
    );
    let (says, is_refused) = call(&desk, "edit", json!({"me": "Ben", "apply": "end"}));
    assert!(!is_refused, "{says}");
}

#[test]
fn one_edit_at_two_places_says_both_and_many_are_cut_short() {
    let (desk, _) = two();
    let steps = json!([
        {"add": "bars", "at": "7|1", "for": "2 bars"},
        {"add": "bars", "at": "3|1", "for": "1 bar"},
    ]);
    let (says, is_refused) = call(&desk, "edit", json!({"me": "Ann", "steps": steps}));
    assert!(!is_refused, "{says}");
    let (says, _) = look(&desk, json!({"me": "Ben"}));
    assert!(
        says.contains("put in 2 bars at bar 7: what was at bar 7 is at bar 9 now")
            && says
                .contains("too. Then it put in 1 bar at bar 3: what was at bar 3 is at bar 4 now"),
        "{says}"
    );
    for _ in 0..7 {
        does(
            &desk,
            "Ann",
            json!({"add": "bars", "at": "1|1", "for": "1 bar"}),
        );
    }
    let (says, _) = look(&desk, json!({"me": "Ben"}));
    assert_eq!(says.matches("put in 1 bar at bar 1:").count(), 5, "{says}");
    assert!(
        says.contains(" And 2 more like that: look at the song before you go by bar numbers."),
        "{says}"
    );
}
