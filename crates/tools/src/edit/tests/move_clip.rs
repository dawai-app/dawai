//! `move` for a clip.
use super::*;
use crate::test_song::quarters;

/// The edit, then one undo, which has to leave the song as it was.
fn undoes(desk: &mut Pretend, step: Json) -> String {
    let before = desk.song.made.song().records().clone();
    let says = no_ids(&desk.does(json!([step])));
    desk.call(crate::undo, json!({})).unwrap();
    assert!(before == *desk.song.made.song().records(), "{says}");
    says
}

fn has(says: &str, line: &str) {
    assert!(says.lines().any(|one| one.trim() == line), "{line}: {says}");
}

#[test]
fn a_clip_is_moved_and_is_never_in_its_own_way() {
    let mut desk = desk();
    // 8 bars from bar 1 to bar 5.
    let says = undoes(&mut desk, json!({"move": "bass/answer", "at": "5|1"}));
    has(
        &says,
        "Moved Bass/Answer to 5|1, for 8 bars. It goes round every 4 bars, and has 3 notes",
    );
    assert!(!says.contains("Cut"), "{says}");
    let says = no_ids(&desk.does(json!([{"move": "bass/answer", "at": "1|1"}])));
    has(&says, "Bass/Answer is there already");
}

#[test]
fn onto_another_track_it_keeps_its_bars_and_loses_what_has_no_place() {
    let mut desk = desk();
    desk.does(json!([
        {"add": "node", "is": "compressor", "to": "bass"},
        {"curve": "bass/compressor.amount", "in": "bass/answer", "are": "1|1 10 %\n2|1 60 %"}
    ]));
    let says = undoes(&mut desk, json!({"move": "bass/answer", "to": "pads"}));
    has(
        &says,
        "Moved Bass/Answer to Pads/Answer, at 1|1, for 8 bars. It goes round every 4 bars, and has 3 notes",
    );
    has(
        &says,
        "Its automation of Bass/Compressor.amount is gone: Pads has nothing like that. Undo brings it back",
    );
}

#[test]
fn into_the_grid_and_out_again() {
    let mut desk = desk();
    let says = undoes(&mut desk, json!({"move": "bass/answer", "row": true}));
    has(
        &says,
        "Moved Bass/Answer to Row 2, which is new. It isn't heard until it's launched",
    );
    let says = undoes(&mut desk, json!({"move": "bass/idea", "at": "17|1"}));
    has(
        &says,
        "Moved Bass/Idea to 17|1, for 1 bar. It goes round every 1 bar, and has 1 note",
    );
    // A row holds one clip of a track, also when it isn't named.
    desk.does(json!([{"copy": "bass/idea", "to": "pads", "row": "Row 1"}]));
    let no = desk.refuses(json!([{"move": "bass/idea", "to": "pads"}]));
    assert!(no.starts_with("Pads already has a clip in Row 1"), "{no}");
}

#[test]
fn what_is_in_the_way_or_missing_is_refused() {
    let mut desk = desk();
    desk.does(json!([{"copy": "bass/answer", "at": "17|1"}]));
    let place = "A move needs a place. Use \"at\": \"17|1\" for the timeline, \"row\": \"Row 1\" for the grid, or \"to\" for another track";
    for (step, says) in [
        (json!({"move": "bass/answer@1"}), place),
        (json!({"move": "bass/answer@1", "for": "4 bars"}), place),
        (
            json!({"move": "bass/answer@1", "at": "19|1"}),
            "Bass/Answer@17 is in the way",
        ),
    ] {
        let no = no_ids(&desk.refuses(json!([step])));
        assert!(
            no.starts_with(says),
            "{step}\n  wanted: {says}\n  got: {no}"
        );
    }
    let says = no_ids(&undoes(
        &mut desk,
        json!({"move": "bass/answer@1", "at": "19|1", "over": true}),
    ));
    assert!(says.contains("Moved Bass/Answer"), "{says}");
}

#[test]
fn a_move_someone_else_made_is_not_undone_unseen() {
    let mut desk = desk();
    let answer = desk.song.answer;
    // Robin moves it after the agent looked. With only "to" the step itself doesn't write where it is.
    desk.song
        .made
        .edit(vec![Step::set(answer, "at", quarters(64.0))], "Robin");
    let no = desk.refuses(json!([{"move": "bass/answer", "to": "pads"}]));
    assert!(no.contains("Robin"), "{no}");
}
