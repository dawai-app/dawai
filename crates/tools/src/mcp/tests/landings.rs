//! A `look` that waits, for edits and cues of the agent's own. Bars are two seconds here.
use super::*;
use stage::Press;

const SECOND: i64 = 48_000;

/// The song plays, half a second in, and Juniper has looked.
fn playing() -> (Desk, Arc<Mutex<Stand>>) {
    let (desk, stand) = desk();
    stand.lock().unwrap().stage = small().made.stage;
    look(&desk, json!({}));
    let mut held = stand.lock().unwrap();
    held.stage.play();
    held.stage.play_to(SECOND / 2);
    drop(held);
    (desk, stand)
}

fn does(desk: &Desk, tool: &str, mut fields: Value) -> String {
    fields["me"] = "Juniper".into();
    let (text, is_error) = call(desk, tool, fields);
    assert!(!is_error, "{tool} {text}");
    text
}

/// `#41`, from a reply that starts with it.
fn number(reply: &str) -> String {
    reply.split_whitespace().next().unwrap().into()
}

fn tempo(desk: &Desk, to: i64, when: &str) -> String {
    let steps = json!([{"set": {"song.tempo": to}}]);
    does(desk, "edit", json!({"steps": steps, "when": when}))
}

fn play_to(stand: &Mutex<Stand>, seconds: i64) {
    stand.lock().unwrap().stage.play_to(seconds * SECOND);
}

/// Juniper waits, and this happens meanwhile.
fn waits(desk: &Desk, happens: impl FnOnce()) -> String {
    let began = Instant::now();
    let text = thread::scope(|scope| {
        let waits = scope.spawn(|| does(desk, "look", json!({"wait": 50})));
        a_moment();
        happens();
        waits.join().unwrap()
    });
    assert!(began.elapsed() < Duration::from_secs(25), "{text}");
    text
}

/// Juniper asks to wait a little while, and this is what it reads.
fn a_short_wait(desk: &Desk) -> String {
    does(desk, "look", json!({"wait": 0.3}))
}

#[test]
fn a_wait_ends_when_its_own_edits_land_and_names_them_all() {
    let (desk, stand) = playing();
    let first = tempo(&desk, 124, "bar 3");
    let one = number(&first);
    assert!(first.contains(" lands at bar 3"), "{first}");
    let text = waits(&desk, || play_to(&stand, 5));
    assert!(
        text.contains(&format!(" s, until your {one} landed at bar 3.\n\n")),
        "{text}"
    );
    // It was told, so there's nothing left to tell.
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");

    let two = number(&tempo(&desk, 126, "bar 5"));
    let steps = json!([{"set": {"bass.level": "-3 dB"}}]);
    let three = number(&does(
        &desk,
        "edit",
        json!({"steps": steps, "when": "bar 5"}),
    ));
    let text = waits(&desk, || play_to(&stand, 9));
    assert!(
        text.contains(&format!(
            " s, until your {two} and {three} landed at bar 5.\n\n"
        )),
        "{text}"
    );
}

#[test]
fn an_undo_and_a_cue_that_wait_end_a_wait_too() {
    let (desk, stand) = playing();
    tempo(&desk, 124, "now");
    // What lands at once never waited.
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");

    let undo = number(&does(&desk, "undo", json!({"when": "bar 3"})));
    let text = waits(&desk, || play_to(&stand, 5));
    assert!(
        text.contains(&format!("until your {undo} landed at bar 3.")),
        "{text}"
    );

    let solo = json!({"do": [{"solo": "bass"}], "when": "bar 5"});
    let solo = number(&does(&desk, "cue", solo));
    let text = waits(&desk, || play_to(&stand, 9));
    assert!(
        text.contains(&format!("until your {solo} landed at bar 5.")),
        "{text}"
    );
}

#[test]
fn what_waits_for_play_ends_a_wait_when_play_is_pressed() {
    let (desk, stand) = playing();
    stand.lock().unwrap().stage.pause();
    let launch = number(&does(
        &desk,
        "cue",
        json!({"do": [{"launch": "bass/Idea"}]}),
    ));
    // As dawai does it: what's due where the song is lands before anything is played.
    let text = waits(&desk, || {
        let mut held = stand.lock().unwrap();
        held.stage.play();
        while held.stage.land_whats_due_here().is_some() {}
        held.stage.play_to(5 * SECOND);
    });
    assert!(
        text.contains(&format!(" s, until your {launch} landed at ")),
        "{text}"
    );
}

#[test]
fn a_cue_with_a_ramp_ends_a_wait_when_the_ramp_arrives_and_not_before() {
    let (desk, stand) = playing();
    let ramp = json!([{"ramp": "energy", "to": "90 %", "over": "2 bars"}]);
    does(&desk, "cue", json!({"do": ramp, "when": "bar"}));
    // It has begun, and isn't there yet.
    play_to(&stand, 3);
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");
    let text = waits(&desk, || play_to(&stand, 7));
    assert!(
        text.contains("until your ramp on Energy arrived."),
        "{text}"
    );
}

#[test]
fn a_ramp_on_the_tempo_ends_a_wait_too() {
    let (desk, stand) = playing();
    let ramp = json!([{"ramp": "song.tempo", "to": 60, "over": "2 bars"}]);
    does(&desk, "cue", json!({"do": ramp, "when": "bar"}));
    play_to(&stand, 3);
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");
    let text = waits(&desk, || play_to(&stand, 9));
    assert!(
        text.contains("until your ramp on the tempo arrived."),
        "{text}"
    );
    does(&desk, "cue", json!({"do": ramp, "when": "now"}));
    let text = waits(&desk, || {
        let robin = crate::test_song::who("Robin");
        stand.lock().unwrap().stage.turns_the_tempo(100.0, &robin);
    });
    assert!(
        text.contains("Your ramp on the tempo (#") && text.contains("has ended at 60"),
        "{text}"
    );
}

#[test]
fn one_that_landed_before_the_look_came_is_told_at_once_and_only_once() {
    let (desk, stand) = playing();
    let one = number(&tempo(&desk, 124, "bar 3"));
    play_to(&stand, 5);
    let text = does(&desk, "look", json!({"wait": 50}));
    assert!(
        text.contains(&format!(
            "Didn't wait: your {one} landed at bar 3 already.\n\n"
        )),
        "{text}"
    );
    let text = a_short_wait(&desk);
    assert!(!text.contains("landed"), "{text}");

    // A look that doesn't wait has seen it too.
    tempo(&desk, 126, "bar 5");
    play_to(&stand, 9);
    does(&desk, "look", json!({}));
    let text = a_short_wait(&desk);
    assert!(!text.contains("landed"), "{text}");

    let three = number(&tempo(&desk, 128, "bar 7"));
    play_to(&stand, 13);
    renames(&desk, "Rain");
    let text = does(&desk, "look", json!({"wait": 50}));
    let said = format!(
        "Didn't wait: something had changed already, and your {three} landed at bar 7.\n\n"
    );
    assert!(text.contains(&said), "{text}");
}

#[test]
fn a_persons_pause_takes_a_play_out_and_a_wait_says_so() {
    let (desk, stand) = playing();
    let text = does(
        &desk,
        "cue",
        json!({"do": [{"play": "5|1"}], "when": "bar 3"}),
    );
    let play = number(&text);
    assert!(text.contains(" lands at bar 3"), "{text}");
    // As dawai does it.
    let text = waits(&desk, || {
        let by = By::new(&crate::test_song::who("Robin"), 0, 1);
        let mut held = stand.lock().unwrap();
        held.stage.is_pressed(by, Press::Pause);
        held.stage.a_person_went_first();
        held.stage.pause();
        held.stage.press_is_over();
    });
    assert!(
        text.contains(&format!(
            " s, until your {play} was taken out before it landed.\n\n"
        )),
        "{text}"
    );
}

/// The agent did it, and was told in the reply to that.
#[test]
fn what_an_agent_takes_back_itself_isnt_told_again() {
    let (desk, _) = playing();
    let edit = number(&tempo(&desk, 124, "bar 3"));
    let edit: u64 = edit.trim_start_matches('#').parse().unwrap();
    does(&desk, "cue", json!({"do": [{"cancel": edit}]}));
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");

    tempo(&desk, 126, "bar 3");
    does(&desk, "undo", json!({}));
    let text = a_short_wait(&desk);
    assert!(!text.contains("landed"), "{text}");
}
