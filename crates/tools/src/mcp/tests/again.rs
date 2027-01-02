//! A refused edit is kept, and `again` sends only what was wrong with it.
use super::*;

/// Sections don't need a sound, so an edit of many of them goes into an empty song.
fn section(of: &str, n: usize) -> Value {
    json!({"add": "section", "name": format!("{of} {n:02}"), "at": format!("{n}|1")})
}

fn sections(of: &str, count: usize) -> Vec<Value> {
    (1..=count).map(|n| section(of, n)).collect()
}

fn wrong() -> Value {
    json!({"set": {"song.tempo": "fast"}})
}

/// These steps, with a wrong one in place of those with these numbers.
fn with_wrong(of: &str, count: usize, at: &[usize]) -> Vec<Value> {
    let mut steps = sections(of, count);
    for n in at {
        steps[n - 1] = wrong();
    }
    steps
}

fn there(stand: &Mutex<Stand>) -> Vec<String> {
    let stand = stand.lock().unwrap();
    let records = stand.stage.song().records();
    let all = records.of(Kind::Section);
    let mut names: Vec<String> = all
        .filter_map(|(id, _)| Some(records.name(id)?.into()))
        .collect();
    names.sort();
    names
}

fn names(of: &str, numbers: impl IntoIterator<Item = usize>) -> Vec<String> {
    let numbers = numbers.into_iter();
    numbers.map(|n| format!("{of} {n:02}")).collect()
}

fn juniper() -> (Desk, Arc<Mutex<Stand>>) {
    let (desk, stand) = desk();
    look(&desk, json!({}));
    (desk, stand)
}

fn edits(desk: &Desk, more: Value) -> (String, bool) {
    let mut fields = json!({"me": "Juniper"});
    let all = fields.as_object_mut().unwrap();
    all.extend(more.as_object().unwrap().clone());
    call(desk, "edit", fields)
}

fn steps(desk: &Desk, steps: Vec<Value>) -> (String, bool) {
    edits(desk, json!({"steps": steps}))
}

fn again(desk: &Desk, number: u64, with: Value) -> (String, bool) {
    steps(desk, vec![json!({"again": number, "with": with})])
}

#[track_caller]
fn refused(says: (String, bool), with: &str) -> String {
    assert!(says.1 && says.0.contains(with), "{says:?}");
    says.0
}

#[track_caller]
fn done(says: (String, bool)) -> String {
    assert!(!says.1, "{says:?}");
    says.0
}

#[test]
fn only_the_wrong_step_is_sent_and_all_of_them_happen_together() {
    let (desk, stand) = juniper();
    let says = refused(steps(&desk, with_wrong("Part", 30, &[12])), "Step 12: ");
    let offer = "Nothing was changed. All 30 steps are kept. To send only what's wrong: edit {\"me\": \"Juniper\", \
                 \"steps\": [{\"again\": 1, \"with\": {\"<step>\": {…}}}]}. Without `with` it's sent as it was.";
    assert!(says.ends_with(offer), "{says}");
    assert_eq!(there(&stand), [""; 0]);
    done(again(&desk, 1, json!({"12": section("Part", 12)})));
    assert_eq!(there(&stand), names("Part", 1..=30));
    // The same call once more does nothing.
    let changes = || stand.lock().unwrap().stage.song().since(0).count();
    let before = changes();
    refused(
        again(&desk, 1, json!({"12": section("Other", 40)})),
        "Edit 1 isn't kept any more. Send the whole edit.",
    );
    assert_eq!(changes(), before);
}

#[test]
fn a_step_is_left_out_or_split_and_what_is_refused_again_has_a_new_number() {
    let (desk, stand) = juniper();
    refused(
        steps(&desk, with_wrong("Part", 30, &[3, 12])),
        "\"again\": 1,",
    );
    // Without the third step, the twelfth is the eleventh.
    let says = refused(again(&desk, 1, json!({"3": []})), "Step 11: ");
    assert!(says.contains("All 29 steps are kept"), "{says}");
    assert!(says.contains("\"again\": 2,"), "{says}");
    refused(again(&desk, 1, json!({})), "Edit 1 isn't kept any more");
    let two = [section("Part", 12), section("Part", 31)];
    done(again(&desk, 2, json!({"11": two})));
    let all = (1..=31).filter(|n| *n != 3);
    assert_eq!(there(&stand), names("Part", all));
}

#[test]
fn each_refused_edit_is_mended_by_its_own_number() {
    let (desk, stand) = juniper();
    for of in ["A", "B", "C", "D", "E"] {
        refused(steps(&desk, with_wrong(of, 20, &[20])), "are kept");
    }
    // The newest four are kept.
    refused(again(&desk, 1, json!({})), "Edit 1 isn't kept any more");
    done(again(&desk, 2, json!({"20": []})));
    assert_eq!(there(&stand), names("B", 1..=19));
}

#[test]
fn an_again_that_is_wrong_itself_leaves_the_edit_kept() {
    let (desk, stand) = juniper();
    refused(steps(&desk, with_wrong("Part", 20, &[5])), "are kept");
    let one = json!({"again": 1});
    refused(
        steps(&desk, vec![one.clone(), section("Part", 21)]),
        "`again` has to be the only step",
    );
    let part = section("Part", 5);
    for (with, says) in [
        (json!({"21": part}), "There's no step \"21\" to change"),
        (json!({"0": part}), "There's no step \"0\" to change"),
        (json!({"5-4": []}), "There's no step \"5-4\" to change"),
        (json!({"5": "no"}), "`with` can't put that at \"5\""),
        (json!({"5-6": part}), "`with` can't put that at \"5-6\""),
        (json!({"4-6": [], "5": part}), "Step 5 is in `with` twice"),
        (json!({"1-20": []}), "`with` leaves no steps"),
        (json!(5), "`with` isn't an object"),
    ] {
        let says = refused(again(&desk, 1, with), says);
        assert!(says.ends_with("edit 1 is still kept."), "{says}");
    }
    let beside = json!({"steps": [one], "drop": "idea"});
    refused(edits(&desk, beside), "can't go with `apply` or `drop`");
    refused(
        steps(&desk, vec![json!({"again": 1, "wiht": {}})]),
        "`again` takes only `with`",
    );
    assert_eq!(there(&stand), [""; 0]);
    done(again(&desk, 1, json!({"5": part})));
    assert_eq!(there(&stand), names("Part", 1..=20));
}

#[test]
fn a_short_edit_isnt_kept() {
    let (desk, _) = juniper();
    let says = refused(steps(&desk, vec![wrong()]), "Nothing was changed.");
    assert!(says.ends_with("Nothing was changed."), "{says}");
    refused(again(&desk, 1, json!({})), "Edit 1 isn't kept any more");
}

#[test]
fn an_edit_is_never_mended_into_another_song() {
    let (desk, stand) = juniper();
    refused(steps(&desk, with_wrong("Part", 20, &[5])), "are kept");
    stand.lock().unwrap().opens_another();
    let mend = || again(&desk, 1, json!({"5": section("Part", 5)}));
    refused(mend(), "has opened another song");
    refused(mend(), "Edit 1 was for another song");
    assert_eq!(there(&stand), [""; 0]);
}

#[test]
fn a_try_stays_a_try() {
    let (desk, stand) = juniper();
    let changes = || stand.lock().unwrap().stage.song().since(0).count();
    let tried = json!({"try": "idea", "steps": with_wrong("Part", 20, &[5])});
    refused(edits(&desk, tried), "are kept");
    let says = done(again(&desk, 1, json!({"5": section("Part", 5)})));
    assert!(says.contains("idea"), "{says}");
    assert_eq!(changes(), 0);
    // A `when` is kept too, and a try has none: passing `try` drops it.
    let landing = json!({"when": "4 bars", "steps": with_wrong("Other", 20, &[5])});
    refused(edits(&desk, landing), "\"again\": 3,");
    let mend = json!([{"again": 3, "with": {"5": section("Other", 5)}}]);
    let says = done(edits(&desk, json!({"try": "other", "steps": mend})));
    assert!(says.contains("other"), "{says}");
    assert_eq!(changes(), 0);
}

#[test]
fn after_someone_elses_change_it_is_sent_as_it_was() {
    let (desk, stand) = juniper();
    look(&desk, json!({"me": "Marlow"}));
    let tempo = json!({"set": {"song.tempo": 100}});
    done(call(
        &desk,
        "edit",
        json!({"me": "Marlow", "steps": [tempo]}),
    ));
    let mut mine = sections("Part", 20);
    mine.push(json!({"set": {"song.tempo": 124}}));
    refused(steps(&desk, mine), "Marlow");
    done(steps(&desk, vec![json!({"again": 1})]));
    assert_eq!(there(&stand), names("Part", 1..=20));
}

#[test]
fn more_steps_than_one_edit_takes_are_sent_as_two() {
    let (desk, stand) = juniper();
    let says = refused(steps(&desk, sections("Part", 56)), "That's 56 steps");
    let offer = "All 56 steps are kept. To send the first 50: edit {\"me\": \"Juniper\", \"steps\": [{\"again\": 1, \
                 \"with\": {\"51-56\": []}}]}. Then the last 6 in another edit.";
    assert!(says.ends_with(offer), "{says}");
    done(again(&desk, 1, json!({"51-56": []})));
    assert_eq!(there(&stand), names("Part", 1..=50));
}

/// One that hasn't looked is told so first, whatever is wrong with its steps, and its edit is still kept.
#[test]
fn an_edit_from_before_a_look_is_kept_and_sent_again_after_it() {
    let (desk, stand) = juniper();
    stand.lock().unwrap().seen.clear();
    let says = refused(steps(&desk, with_wrong("Part", 20, &[5])), "are kept");
    let first = "dawai doesn't know what you've seen of this song. ";
    assert!(says.starts_with(first), "{says}");
    look(&desk, json!({"me": "Juniper"}));
    // Now the wrong step is read.
    let says = refused(again(&desk, 1, json!({})), "Step 5: ");
    assert!(!says.starts_with(first), "{says}");
}

/// The call that a refusal gives, sent as it stands.
#[track_caller]
fn sent_as_given(desk: &Desk, says: &str) -> (String, bool) {
    let at = says.find("edit {\"me\"").expect("a call");
    let given = says[at..]
        .strip_prefix("edit ")
        .unwrap()
        .strip_suffix('.')
        .unwrap();
    call(desk, "edit", serde_json::from_str(given).unwrap())
}

#[test]
fn a_try_names_all_it_cant_have_and_gives_the_call_that_sends_the_rest() {
    let (desk, stand) = juniper();
    // The bars are recorded on another thread, as in dawai.
    let (tell, slow) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
    stand.lock().unwrap().slow = Some(tell);
    thread::spawn(move || slow.into_iter().for_each(|job| job()));
    let record = |name: &str| json!({"add": "sample", "name": name, "render": "main", "bars": "1"});
    let recorded: Vec<Value> = ["Kick", "Snare", "Hat"].map(record).into();
    // They aren't all in a row.
    let mut all = recorded[..2].to_vec();
    all.extend(sections("Part", 12));
    all.push(recorded[2].clone());
    let samples = || {
        let stand = stand.lock().unwrap();
        stand.stage.song().records().of(Kind::Sample).count()
    };
    let tried = || edits(&desk, json!({"try": "a", "steps": all.clone()}));
    let says = refused(tried(), "Steps 1-2, 15 can't be in a try yet");
    let offer = "Nothing was changed. All 15 steps are kept, and the try with them. After that `edit`, send the \
                 others in the try: edit {\"me\": \"Juniper\", \"steps\": [{\"again\": 1, \"with\": {\"1-2\": [], \
                 \"15\": []}}]}.";
    assert!(says.ends_with(offer), "{says}");
    // Sent again without `try` it's still for the try, and nothing goes into the song.
    let says = refused(steps(&desk, vec![json!({"again": 1})]), "Steps 1-2, 15 ");
    assert_eq!((samples(), there(&stand).len()), (0, 0));

    for one in recorded {
        done(steps(&desk, vec![one]));
    }
    done(sent_as_given(&desk, &says));
    assert_eq!((samples(), there(&stand).len()), (3, 0));
    done(edits(&desk, json!({"apply": "a"})));
    assert_eq!(there(&stand), names("Part", 1..=12));
}

#[test]
fn a_players_code_is_left_for_after_the_try_is_applied() {
    let (desk, stand) = desk();
    stand.lock().unwrap().stage = small().made.stage;
    look(&desk, json!({}));
    let level = json!({"set": {"bass.level": "-6 dB"}});
    let mut all = vec![level; 20];
    all.push(json!({"add": "player", "name": "gaps", "to": "bass/answer", "code": "1"}));
    let says = refused(
        edits(&desk, json!({"try": "a", "steps": all})),
        "Step 21: The code of a player",
    );
    assert!(
        says.contains("once the try is applied. Nothing was changed"),
        "{says}"
    );
    assert!(
        says.contains("To send the others in the try now: "),
        "{says}"
    );
    let said = done(sent_as_given(&desk, &says));
    assert!(said.starts_with("Your try \"a\" has 1 edit now."), "{said}");
}
