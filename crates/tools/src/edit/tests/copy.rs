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

#[test]
fn a_section_named_like_a_track_is_not_in_the_way_of_copying_it() {
    let mut desk = desk();
    let fields = [("name", "bass".into()), ("at", quarters(64.0))];
    desk.song.made.make(Kind::Section, fields);
    desk.seen = Some(Seen::from_now(desk.song.made.song()));
    let says = no_ids(&desk.does(json!([{"copy": "bass"}])));
    assert!(says.starts_with("Copied Bass as "), "{says}");
}

const FOUR: &str = "1|1 C2 .5 v96\n1|2 C2 .5 v96\n1|3 E2 .5 v96\n1|4 G2 .5 v96";

fn four_on_the_bass(name: &str, at: &str) -> Json {
    json!({"add": "clip", "to": "bass", "name": name, "at": at, "loop": "1 bar", "for": "2 bars", "notes": FOUR})
}

/// The step a reply shows.
fn shown(says: &str) -> Json {
    let (_, step) = says.split_once("also in the same edit: ").expect(says);
    serde_json::from_str(step.lines().next().unwrap()).unwrap()
}

/// Every clip by where it is and what's in it, without ids.
fn clips(desk: &Pretend) -> Vec<String> {
    let records = desk.song.made.song().records();
    let mut all: Vec<String> = records
        .of(Kind::Clip)
        .map(|(id, record)| {
            // A new row has a new id each time it's made.
            let fields = record.fields().map(|(name, value)| {
                match value.id().filter(|id| id.kind() == Kind::Row) {
                    Some(row) => format!("{name}={:?}", records.name(row)),
                    None => format!("{name}={value:?}"),
                }
            });
            let notes = records.naming_of(id, Kind::Note);
            let mut notes: Vec<String> = notes
                .map(|note| {
                    let note = records.get(note).unwrap();
                    let fields = note.fields().filter(|(name, _)| format!("{name}") != "in");
                    fields.map(|(n, v)| format!("{n}={v:?} ")).collect()
                })
                .collect();
            notes.sort();
            format!("{} {notes:?}", fields.collect::<Vec<_>>().join(" "))
        })
        .collect();
    all.sort();
    all
}

/// Sends the adds, takes them back, and sends them again with the shown step for the last one.
fn the_step_gives_the_same(desk: &mut Pretend, steps: &[Json]) -> String {
    let says = desk.does(json!(steps));
    let added = clips(desk);
    let step = shown(&says);
    desk.call(crate::undo, json!({})).unwrap();
    let mut again = steps.to_vec();
    *again.last_mut().unwrap() = step;
    desk.does(json!(again));
    assert_eq!(clips(desk), added, "{says}");
    says
}

#[test]
fn a_new_clip_that_repeats_one_is_said_with_the_copy_step_that_makes_it() {
    let mut desk = desk();
    let row = json!({"add": "clip", "to": "bass", "name": "Kept", "row": true, "loop": "1 bar", "notes": FOUR});
    // The first of them is in the same edit.
    let first = [
        four_on_the_bass("Line", "33|1"),
        four_on_the_bass("Line back", "41|1"),
    ];
    let says = no_ids(&the_step_gives_the_same(&mut desk, &first));
    assert!(
        says.ends_with(
            "\nIt has the same notes as Bass/Line. A copy makes that in one step, also in the same edit: \
             {\"copy\": \"Bass/Line\", \"at\": \"41|1\", \"name\": \"Line back\"}"
        ),
        "{says}"
    );
    // One from the timeline for the grid, and one that's longer and cuts what's there.
    the_step_gives_the_same(&mut desk, std::slice::from_ref(&row));
    let mut over = four_on_the_bass("Over", "42|1");
    over["for"] = json!("4 bars");
    over["over"] = json!(true);
    the_step_gives_the_same(&mut desk, &[over]);
}

#[test]
fn nothing_is_said_of_a_clip_that_a_copy_would_not_have_made() {
    let mut desk = desk();
    let three = "1|1 C2 .5 v96\n1|2 C2 .5 v96\n1|3 E2 .5 v96";
    let mut add = four_on_the_bass("Line", "33|1");
    add["notes"] = json!(three);
    desk.does(json!([add]));
    add["name"] = json!("Three");
    add["at"] = json!("37|1");
    let says = desk.does(json!([add]));
    assert!(!says.contains("same notes"), "{says}");

    desk.does(json!([four_on_the_bass("Four", "41|1")]));
    let mut other = four_on_the_bass("Other", "45|1");
    other["notes"] = json!("1|1 C2 .5 v96\n1|2 C2 .5 v96\n1|3 E2 .5 v96\n1|4 A2 .5 v96");
    let says = desk.does(json!([other]));
    assert!(!says.contains("same notes"), "{says}");

    // The first with these notes has a curve of its own.
    let curve =
        json!({"curve": "bass/filter.cutoff", "in": "bass/Four", "are": "1|1 200 Hz\n2|1 900 Hz"});
    desk.does(json!([curve]));
    let says = desk.does(json!([four_on_the_bass("Again", "49|1")]));
    assert!(!says.contains("same notes"), "{says}");
}

#[test]
fn a_reply_shows_two_such_steps_and_counts_the_rest() {
    let mut desk = desk();
    let steps: Vec<Json> = (0..5)
        .map(|n| four_on_the_bass(&format!("Line {n}"), &format!("{}|1", 33 + 4 * n)))
        .collect();
    let says = desk.does(json!(steps));
    assert_eq!(
        says.matches("It has the same notes as").count(),
        2,
        "{says}"
    );
    assert!(
        says.ends_with("\n2 more new clips have the same notes as ones that are there"),
        "{says}"
    );
}

const CUTOFF: &str = "bass/filter.cutoff";

fn curve(of: &str, are: &str) -> Json {
    json!({"curve": of, "are": are})
}

fn with_automation(what: Json, bars: &str, at: &str) -> Json {
    json!({"copy": what, "bars": bars, "at": at, "automation": true})
}

/// The points of the song's own curve for a setting, as quarter notes and what's there.
fn points(desk: &Pretend, setting: &str) -> Vec<(f64, Value)> {
    let records = desk.song.made.song().records();
    let mut all = vec![];
    for (curve, record) in records.of(Kind::Curve) {
        if record.owner().is_some()
            || record.get("setting").and_then(|setting| setting.text()) != Some(setting)
        {
            continue;
        }
        for point in records.naming_of(curve, Kind::Point) {
            let at = crate::about::time_in(records, point, "at").unwrap();
            all.push((at.quarters(), records.value(point, "value").unwrap()));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

#[test]
fn bars_bring_their_automation_only_when_the_copy_says_so() {
    let mut desk = desk();
    desk.does(json!([curve(CUTOFF, "1|1 400 Hz\n4|1 2000 Hz")]));
    let before = points(&desk, "cutoff");

    let says = no_ids(&undoes(
        &mut desk,
        json!([{"copy": ["bass"], "bars": "1-4", "at": "17|1"}]),
    ));
    assert_eq!(
        says,
        "Copied bars 1-4 of Bass to bar 17: Bass@17\nThe automation of Bass/Filter.cutoff in those bars isn't copied. \
         To have it too, undo this and copy again with \"automation\": true"
    );
    // Said to be false, it's as if it weren't there.
    let step = json!({"copy": ["bass"], "bars": "1-4", "at": "17|1", "automation": false});
    assert_eq!(no_ids(&undoes(&mut desk, json!([step]))), says);

    let says = no_ids(&undoes(
        &mut desk,
        json!([with_automation(json!(["bass"]), "1-4", "17|1")]),
    ));
    assert_eq!(
        says,
        "Copied bars 1-4 of Bass to bar 17: Bass@17\nThe automation of Bass/Filter.cutoff in those bars is copied too"
    );
    assert_eq!(points(&desk, "cutoff"), before);
    desk.does(json!([with_automation(json!(["bass"]), "1-4", "17|1")]));
    let copied: Vec<(f64, Value)> = points(&desk, "cutoff")
        .into_iter()
        .filter(|(at, _)| (64.0..80.0).contains(at))
        .collect();
    assert_eq!(copied.first(), Some(&(64.0, 400.0.into())));
    assert!(copied.contains(&(76.0, 2000.0.into())), "{copied:?}");
}

#[test]
fn bars_with_no_clip_are_copied_for_their_automation() {
    let mut desk = desk();
    desk.does(json!([curve(
        "pads/filter.cutoff",
        "17|1 400 Hz\n18|1 2000 Hz"
    )]));
    let step = json!({"copy": ["pads"], "bars": "17-18", "at": "25|1"});
    let no = desk.refuses(json!([step]));
    assert!(
        no.starts_with(
            "There's no clip in bars 17-18 of Pads. To copy only the automation there, add \"automation\": true"
        ),
        "{no}"
    );
    let says = undoes(
        &mut desk,
        json!([with_automation(json!(["pads"]), "17-18", "25|1")]),
    );
    assert_eq!(
        says,
        "Copied bars 17-18 of Pads to bar 25\nThe automation of Pads/Filter.cutoff in those bars is copied too"
    );
    let no = desk.refuses(json!([with_automation(json!(["bass"]), "17-18", "25|1")]));
    assert!(
        no.starts_with(
            "There's no clip and no automation in bars 17-18 of Bass. Look at those tracks"
        ),
        "{no}"
    );
}

#[test]
fn a_copy_with_automation_says_when_there_is_none() {
    let mut desk = desk();
    let says = no_ids(&desk.does(json!([with_automation(json!(["bass"]), "1-4", "17|1")])));
    assert_eq!(
        says,
        "Copied bars 1-4 of Bass to bar 17: Bass@17\nThere's no automation in those bars"
    );
}

#[test]
fn points_in_the_way_of_automation_take_over() {
    let mut desk = desk();
    desk.does(json!([curve(
        CUTOFF,
        "1|1 400 Hz\n3|1 2000 Hz\n10|1 900 Hz\n11|1 300 Hz"
    )]));
    let step = with_automation(json!(["bass"]), "1-4", "9|1");
    // The clips are in the way of this one too, and are said first.
    let no = desk.refuses(json!([step.clone()]));
    assert!(no.contains("Bass/Answer is in the way"), "{no}");
    desk.does(json!([{"clear": ["bass"], "bars": "9-12"}]));
    let no = desk.refuses(json!([with_automation(json!(["bass"]), "1-2", "9|1")]));
    assert!(
        no.starts_with(
            "There's automation of Bass/Filter.cutoff in the way, in bars 9-10. Choose another place, or say \
             \"over\": true to replace it"
        ),
        "{no}"
    );
    let mut step = with_automation(json!(["bass"]), "1-4", "9|1");
    step["over"] = json!(true);
    let says = no_ids(&undoes(&mut desk, json!([step])));
    assert!(
        says.ends_with(
            "\nThe automation of Bass/Filter.cutoff in those bars is copied too\n\
             What was there before is replaced: the automation of Bass/Filter.cutoff"
        ),
        "{says}"
    );
}

#[test]
fn every_track_brings_the_automation_of_macros_and_the_final_mix() {
    let mut desk = desk();
    desk.does(json!([
        curve("energy", "1|1 0 %\n3|1 100 %"),
        curve("main.level", "1|1 -6 dB\n3|1 0 dB")
    ]));
    let says = desk.does(json!([with_automation(json!(["bass"]), "1-2", "17|1")]));
    assert!(
        says.ends_with("There's no automation in those bars"),
        "{says}"
    );
    let says = desk.does(json!([with_automation(json!(true), "1-2", "25|1")]));
    let line = says
        .lines()
        .find(|line| line.ends_with("is copied too"))
        .unwrap();
    assert!(
        line.contains("Energy") && line.contains("Main.level"),
        "{says}"
    );
}

/// What someone else made of the new place isn't lost without the agent seeing it, with a point there or only across it.
#[test]
fn automation_that_someone_else_changed_is_not_copied_over_unseen() {
    for (there, over) in [("10|1", true), ("14|1", false), ("14|1", true)] {
        let mut desk = desk();
        desk.does(json!([curve(
            CUTOFF,
            &format!("1|1 400 Hz\n3|1 2000 Hz\n{there} 900 Hz")
        )]));
        desk.does(json!([{"clear": ["bass"], "bars": "9-12"}]));
        let records = desk.song.made.song().records();
        let last = records
            .of(Kind::Point)
            .map(|(id, _)| id)
            .max_by_key(|id| crate::about::time_in(records, *id, "at"))
            .unwrap();
        desk.song
            .made
            .edit(vec![Step::set(last, "value", 5000.0)], "Robin");
        let mut step = with_automation(json!(["bass"]), "1-4", "9|1");
        step["over"] = json!(over);
        let no = desk.refuses(json!([step.clone()]));
        assert!(no.contains("Someone else changed this"), "{there}: {no}");
        // Now it's been told.
        desk.does(json!([step]));
    }
}

#[test]
fn a_try_with_such_a_copy_is_not_applied_over_what_came_since() {
    let mut desk = desk();
    desk.does(json!([curve(
        CUTOFF,
        "1|1 400 Hz\n3|1 2000 Hz\n14|1 900 Hz"
    )]));
    desk.does(json!([{"clear": ["bass"], "bars": "9-12"}]));
    let step = with_automation(json!(["bass"]), "1-4", "9|1");
    desk.call(edit, json!({"try": "again", "steps": [step]}))
        .unwrap();
    let records = desk.song.made.song().records();
    let last = records
        .of(Kind::Point)
        .map(|(id, _)| id)
        .max_by_key(|id| crate::about::time_in(records, *id, "at"))
        .unwrap();
    desk.song
        .made
        .edit(vec![Step::set(last, "value", 5000.0)], "Robin");
    let no = desk.call(edit, json!({"apply": "again"})).unwrap_err();
    assert!(no.contains("Someone else changed this"), "{no}");
}

#[test]
fn the_word_is_only_for_bars() {
    let mut desk = desk();
    for step in [
        json!({"copy": "bass/answer", "at": "17|1", "automation": true}),
        json!({"copy": "bass", "automation": true}),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(
            no.starts_with(
                "\"automation\" is for copying bars. Leave it out: a clip and a track take their own automation along"
            ),
            "{no}"
        );
    }
    desk.does(json!([{"copy": "bass/answer", "at": "17|1", "automation": false}]));
    let no =
        desk.refuses(json!([{"copy": ["bass"], "bars": "1", "at": "25|1", "automation": "yes"}]));
    assert!(no.starts_with("\"automation\" is true or false"), "{no}");
}
