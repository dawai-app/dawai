use super::*;

/// Where each clip on a track's timeline starts and how long it is, in quarter notes.
fn spans(desk: &Pretend, track: Id) -> Vec<(f64, f64)> {
    let records = desk.song.made.song().records();
    let quarter = |id, field| {
        crate::about::time_in(records, id, field)
            .unwrap()
            .quarters()
    };
    let clips = crate::about::timeline(records, track).into_iter();
    clips
        .map(|id| (quarter(id, "at"), quarter(id, "for")))
        .collect()
}

fn undoes(desk: &mut Pretend, steps: Json) -> String {
    let before = desk.song.made.song().records().clone();
    let says = desk.does(steps);
    desk.call(crate::undo, json!({})).unwrap();
    assert!(before == *desk.song.made.song().records(), "{says}");
    says
}

#[test]
fn a_clip_is_copied_and_one_undo_takes_it_back() {
    let mut desk = desk();
    let says = undoes(&mut desk, json!([{"copy": "bass/answer", "at": "17|1"}]));
    let says = no_ids(&says);
    assert_eq!(
        says,
        "Copied Bass/Answer as Bass/Answer at 17|1, for 8 bars. It goes round every 4 bars, and has 3 notes. \
         Both are called Answer, so this one is bass@17"
    );
    desk.does(json!([{"copy": "bass/answer", "at": "17|1", "name": "Again", "for": "2 bars"}]));
    assert_eq!(spans(&desk, desk.song.bass), [(0.0, 32.0), (64.0, 8.0)]);
    assert_eq!(desk.notes("bass/again"), desk.notes("bass/answer"));
}

/// Trimmed at its end, trimmed at its start and gone altogether: each would lose someone's notes without a word.
#[test]
fn a_copy_that_would_cut_a_clip_is_refused_unless_it_says_over() {
    let mut desk = desk();
    let bass = desk.song.bass;
    desk.does(json!([{"copy": "bass/answer", "at": "17|1", "name": "Later"}]));
    for (at, long) in [("23|1", "4 bars"), ("15|1", "4 bars"), ("16|1", "12 bars")] {
        let step = json!({"copy": "bass/answer", "at": at, "for": long});
        let no = desk.refuses(json!([step]));
        assert!(
            no.contains("is in the way: it goes from 17|1 to 25|1")
                && no.contains("or say \"over\": true"),
            "{at}: {no}"
        );
        let bars = json!({"copy": ["bass"], "bars": "1-8", "at": at});
        let no = desk.refuses(json!([bars]));
        // A copy with `bars` takes no `for`.
        assert!(
            no.contains("is in the way")
                && no.contains("Choose another place or fewer bars, or ")
                && !no.contains("\"for\""),
            "{at}: {no}"
        );
    }
    let says =
        desk.does(json!([{"copy": "bass/answer", "at": "23|1", "for": "4 bars", "over": true}]));
    let says = no_ids(&says);
    assert!(
        says.ends_with("\nBass/Later goes from 17|1 to 23|1 now"),
        "{says}"
    );
    assert_eq!(
        spans(&desk, bass),
        [(0.0, 32.0), (64.0, 24.0), (88.0, 16.0)]
    );
}

#[test]
fn a_new_clip_with_over_cuts_what_is_in_the_way() {
    let mut desk = desk();
    let step = json!({"add": "clip", "to": "bass", "name": "Fill", "at": "3|1", "loop": "2 bars", "over": true});
    let says = no_ids(&undoes(&mut desk, json!([step])));
    let (added, cut) = says.split_once('\n').unwrap();
    assert!(
        added.starts_with("Added Bass/Fill at 3|1, for 2 bars."),
        "{says}"
    );
    assert!(
        cut.starts_with("Bass/Answer is two now: it goes to 3|1, and c")
            && cut.ends_with(" goes on at 5|1"),
        "{says}"
    );
}

#[test]
fn a_clip_from_the_grid_takes_its_notes_and_automation_into_the_song() {
    let mut desk = desk();
    let curve =
        json!({"curve": "bass/filter.cutoff", "in": "bass/idea", "are": "1|1 400 Hz\n2|1 2000 Hz"});
    desk.does(json!([curve]));
    let says = desk.does(json!([{"copy": "bass/idea", "at": "17|1", "name": "Lead"}]));
    assert!(says.contains("at 17|1, for 1 bar."), "{says}");
    // The same notes and points, under its own name.
    let as_the_first = |line: &String| line.split(" (v").next().unwrap().replace("Lead", "Idea");
    let copied: Vec<String> = desk.notes("bass/lead").iter().map(as_the_first).collect();
    let first: Vec<String> = desk.notes("bass/idea").iter().map(as_the_first).collect();
    assert_eq!(copied, first);
    let records = desk.song.made.song().records();
    let copy = crate::about::timeline(records, desk.song.bass)[1];
    assert_eq!(records.naming_of(copy, Kind::Curve).count(), 1);
    // Where a track has no such setting it stays, and the reply says so.
    let says = desk.does(json!([{"copy": "bass/lead", "to": "reverb", "at": "1|1"}]));
    let line =
        "\nIts automation of Bass/Filter.cutoff stays with the first: Reverb has nothing like that";
    assert!(says.ends_with(line), "{says}");
}

#[test]
fn a_clip_goes_into_a_row() {
    let mut desk = desk();
    let says = no_ids(&desk.does(json!([{"copy": "bass/answer", "row": true}])));
    assert_eq!(
        says,
        "Copied Bass/Answer as Bass/Answer in Row 2, which is new. It goes round every 4 bars, and has 3 notes. \
         It isn't heard until it's launched. Both are called Answer: bass/answer is this one, and the first is bass@1"
    );
    for (step, wrong) in [
        (
            json!({"copy": "bass/answer", "row": "Row 1"}),
            "already has a clip",
        ),
        (
            json!({"copy": "bass/answer", "row": true, "over": true}),
            "\"over\" is for the timeline",
        ),
        (
            json!({"copy": "bass/answer", "row": true, "for": "1 bar"}),
            "either on the timeline or in the grid",
        ),
        (json!({"copy": "bass/answer"}), "A copy needs a place"),
        (
            json!({"copy": "bass/filter", "at": "17|1"}),
            "dawai can't copy a node yet. Add another one like it",
        ),
        (json!({"copy": "main"}), "The final mix can't be copied"),
        (
            json!({"copy": "bass", "at": "17|1"}),
            "A \"copy\" step has no \"at\"",
        ),
        (
            json!({"copy": ["pads"], "bars": "1-8", "at": "17|1"}),
            "There's no clip in bars 1-8 of Pads",
        ),
        (json!({"clear": ["bass"]}), "This step needs \"bars\""),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.contains(wrong), "{wrong}: {no}");
    }
}

#[test]
fn some_bars_are_copied_with_only_the_part_inside() {
    let mut desk = desk();
    let step = json!({"copy": ["bass", "pads"], "bars": "3-4", "at": "17|1"});
    let says = no_ids(&undoes(&mut desk, json!([step.clone()])));
    assert_eq!(
        says,
        "Copied bars 3-4 of Bass to bar 17: Bass@17\nPads has nothing in those bars"
    );
    desk.does(json!([step]));
    assert_eq!(spans(&desk, desk.song.bass), [(0.0, 32.0), (64.0, 8.0)]);
    let says = desk.does(json!([{"copy": true, "bars": "17", "at": "21|1"}]));
    assert!(
        says.contains("Pads and Reverb have nothing in those bars"),
        "{says}"
    );
}

#[test]
fn a_track_is_copied_with_what_is_on_it() {
    let mut desk = desk();
    let says = no_ids(&undoes(&mut desk, json!([{"copy": "bass"}])));
    assert!(says.starts_with("Copied Bass as Bass 2, with "), "{says}");
    assert!(
        says.contains(" and 2 clips. Both play the same now, so together they're louder"),
        "{says}"
    );
    desk.does(json!([{"copy": "bass", "name": "Low"}]));
    assert_eq!(desk.notes("low/answer"), desk.notes("bass/answer"));
}

#[test]
fn bars_are_cleared_and_the_automation_stays() {
    let mut desk = desk();
    let curve = json!({"curve": "bass/filter.cutoff", "are": "1|1 400 Hz\n9|1 2000 Hz"});
    desk.does(json!([curve]));
    let says = no_ids(&undoes(
        &mut desk,
        json!([{"clear": ["bass"], "bars": "3-4"}]),
    ));
    assert!(
        says.starts_with("Cleared bars 3-4 of Bass. Bass/Answer is two now: it goes to 3|1, and c"),
        "{says}"
    );
    assert!(
        says.ends_with(" goes on at 5|1. The automation of Bass/Filter.cutoff in those bars stays"),
        "{says}"
    );
    let says = no_ids(&desk.does(json!([{"clear": true, "bars": "1-8"}])));
    assert!(
        says.starts_with("Cleared bars 1-8 of every track. Bass/Answer is gone"),
        "{says}"
    );
    let says = desk.does(json!([{"clear": "pads", "bars": "20"}]));
    assert_eq!(says, "Bar 20 of Pads was empty already");
}

#[test]
fn over_and_clear_are_refused_when_someone_else_changed_what_they_take() {
    for step in [
        json!({"clear": ["bass"], "bars": "1-8"}),
        json!({"copy": "bass/idea", "at": "1|1", "for": "8 bars", "over": true}),
    ] {
        let mut desk = desk();
        let answer = desk.song.answer;
        desk.song.made.note(answer, 4.0, 60);
        let no = desk.refuses(json!([step]));
        assert!(no.contains("Someone else changed this"), "{no}");
        desk.does(json!([step]));
    }
}

#[test]
fn a_clip_that_is_cut_twice_has_every_part_named() {
    let mut desk = desk();
    for at in ["17|1", "19|1"] {
        desk.does(json!([{"copy": "bass/idea", "at": at}]));
    }
    let says =
        no_ids(&desk.does(json!([{"copy": ["bass"], "bars": "17-19", "at": "3|1", "over": true}])));
    let line = "Bass/Answer is 3 parts now: it goes from 1|1 to 3|1, c";
    assert!(
        says.contains(line) && says.contains(" goes from 4|1 to 5|1, and c"),
        "{says}"
    );
    assert!(says.ends_with(" goes from 6|1 to 9|1"), "{says}");
}

#[test]
fn each_clip_that_was_cut_has_a_sentence_of_its_own() {
    let mut desk = desk();
    desk.does(json!([{"add": "clip", "to": "pads", "name": "Long", "at": "1|1", "for": "8 bars"}]));
    let says = no_ids(&desk.does(json!([{"clear": ["bass", "pads"], "bars": "3-4"}])));
    assert!(
        says.contains(" goes on at 5|1. Pads/Long is two now: it goes to 3|1, and c"),
        "{says}"
    );
}

#[test]
fn only_the_copy_that_lost_automation_says_so() {
    let mut desk = desk();
    let curve = json!({"curve": "bass/filter.cutoff", "in": "bass/answer", "are": "1|1 400 Hz"});
    desk.does(json!([curve]));
    let says = desk.does(json!([
        {"copy": "bass/answer", "at": "17|1", "name": "Again"},
        {"copy": "bass/answer", "to": "reverb", "at": "17|1"}
    ]));
    assert_eq!(says.matches("Its automation").count(), 1, "{says}");
    assert!(says.ends_with("Reverb has nothing like that"), "{says}");
}
