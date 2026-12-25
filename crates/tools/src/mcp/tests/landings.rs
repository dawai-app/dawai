//! A `look` that waits, for edits and cues of the agent's own. Bars are two seconds here.
use super::*;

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
    assert!(!is_error, "{text}");
    text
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
    assert!(first.starts_with("#1 lands at bar 3"), "{first}");
    let text = waits(&desk, || play_to(&stand, 5));
    assert!(text.contains(" s, until your #1 landed at bar 3.\n\n"), "{text}");
    // It was told, so there's nothing left to tell.
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");

    tempo(&desk, 126, "bar 5");
    let steps = json!([{"set": {"song.swing": "20 %"}}]);
    does(&desk, "edit", json!({"steps": steps, "when": "bar 5"}));
    let text = waits(&desk, || play_to(&stand, 9));
    assert!(text.contains(" s, until your #2 and #3 landed at bar 5.\n\n"), "{text}");
}

#[test]
fn an_undo_and_a_cue_that_wait_end_a_wait_too() {
    let (desk, stand) = playing();
    tempo(&desk, 124, "now");
    // What lands at once never waited.
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");

    does(&desk, "undo", json!({"when": "bar 3"}));
    let text = waits(&desk, || play_to(&stand, 5));
    assert!(text.contains("until your #2 landed at bar 3."), "{text}");

    does(&desk, "cue", json!({"do": [{"solo": "bass"}], "when": "bar 5"}));
    let text = waits(&desk, || play_to(&stand, 9));
    assert!(text.contains("until your #3 landed at bar 5."), "{text}");
}

#[test]
fn what_waits_for_play_ends_a_wait_when_play_is_pressed() {
    let (desk, stand) = playing();
    stand.lock().unwrap().stage.pause();
    does(&desk, "cue", json!({"do": [{"launch": "bass/Answer"}]}));
    let text = waits(&desk, || drop(stand.lock().unwrap().stage.play()));
    assert!(text.contains(" s, until your #1 landed at "), "{text}");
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
    assert!(text.contains("until your ramp on Energy arrived."), "{text}");
}

#[test]
fn one_that_landed_before_the_look_came_is_told_at_once_and_only_once() {
    let (desk, stand) = playing();
    tempo(&desk, 124, "bar 3");
    play_to(&stand, 5);
    let text = does(&desk, "look", json!({"wait": 50}));
    assert!(text.starts_with("Didn't wait: your #1 landed at bar 3 already.\n\n"), "{text}");
    let text = a_short_wait(&desk);
    assert!(!text.contains("#1 landed"), "{text}");

    // A look that doesn't wait has seen it too.
    tempo(&desk, 126, "bar 5");
    play_to(&stand, 9);
    does(&desk, "look", json!({}));
    let text = a_short_wait(&desk);
    assert!(!text.contains("#2 landed"), "{text}");

    tempo(&desk, 128, "bar 7");
    play_to(&stand, 13);
    renames(&desk, "Rain");
    let text = does(&desk, "look", json!({"wait": 50}));
    let begins = "Didn't wait: something had changed already, and your #3 landed at bar 7.\n\n";
    assert!(text.starts_with(begins), "{text}");
}

#[test]
fn a_persons_pause_takes_a_play_out_and_a_wait_says_so() {
    let (desk, stand) = playing();
    let text = does(&desk, "cue", json!({"do": [{"play": "5|1"}], "when": "bar 3"}));
    assert!(text.starts_with("#1 lands at bar 3"), "{text}");
    let text = waits(&desk, || drop(stand.lock().unwrap().stage.pause()));
    assert!(
        text.contains(" s, until your #1 was taken out before it landed.\n\n"),
        "{text}"
    );
}

/// The agent did it, and was told in the reply to that.
#[test]
fn what_an_agent_takes_back_itself_isnt_told_again() {
    let (desk, _) = playing();
    tempo(&desk, 124, "bar 3");
    does(&desk, "cue", json!({"do": [{"cancel": 1}]}));
    let text = a_short_wait(&desk);
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");

    tempo(&desk, 126, "bar 3");
    does(&desk, "undo", json!({}));
    let text = a_short_wait(&desk);
    assert!(!text.contains("landed"), "{text}");
}
