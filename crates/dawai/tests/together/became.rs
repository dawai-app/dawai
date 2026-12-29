//! What two agents are told when a change of theirs that waits is taken back, comes early, has lost its clip (#1293) or
//! comes at another bar (#1295): from what's asked to what the next reply says.
use super::agent::{Agent, number, person};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};
use std::thread;

/// At 300 beats a minute and 48,000 samples a second.
const BAR: u32 = 38_400;

struct Two {
    place: Place,
    dawai: Dawai,
    juniper: Agent,
    marlow: Agent,
}

impl Two {
    /// Two agents in a song with a clip in its grid, half a bar in.
    fn playing() -> Two {
        let mut two = Two::paused();
        two.dawai.does(r#"{"do":"play"}"#);
        two.goes_on(BAR / 2);
        two
    }

    fn paused() -> Two {
        let place = Place::new();
        let dawai = Dawai::stepped(&place, "data", 1);
        let juniper = Agent::joins(&place, &dawai);
        let steps = json!([{"set": {"song.tempo": 300, "song.end": "200|1"}}, clip("High")]);
        juniper.does("edit", json!({"steps": steps}));
        let marlow = Agent::joins(&place, &dawai);
        Two {
            place,
            dawai,
            juniper,
            marlow,
        }
    }

    fn goes_on(&mut self, samples: u32) {
        let line = json!({"do": "go on", "samples": samples}).to_string();
        self.dawai.does(&line);
    }

    /// The person's window, and the bass's filter.
    fn person(&self) -> (Window, Value) {
        let (window, song) = person(&self.dawai, &self.place);
        let all = song.as_array().expect("records");
        let filter = all.iter().find(|one| one["name"] == "filter");
        (window, filter.expect("it's there").clone())
    }
}

fn clip(name: &str) -> Value {
    json!({"add": "clip", "to": "bass", "name": name, "row": true, "loop": "1 bar", "notes": "1|1 G2 1"})
}

/// An edit of its own that waits for bar 9.
fn cutoff(agent: &Agent, hz: u32) -> u64 {
    let steps = json!([{"set": {"bass/filter.cutoff": hz}}]);
    waits(agent, steps)
}

fn waits(agent: &Agent, steps: Value) -> u64 {
    number(&agent.does("edit", json!({"steps": steps, "when": "bar 9"})))
}

fn launch(agent: &Agent, name: &str, when: &str) -> String {
    agent.does("cue", json!({"do": [{"launch": name}], "when": when}))
}

/// The filter goes off then, and more. A person who sets some of the same and undoes that can make it heard early, because they
/// also give the filter a name, and an edit is never heard in halves.
fn off(agent: &Agent, when: &str) -> u64 {
    let steps = json!([{"set": {"bass/filter.on": "off", "bass.level": "-9 dB"}}, {"set": {"bass/filter.name": "Low"}}]);
    number(&agent.does("edit", json!({"steps": steps, "when": when})))
}

/// The filter's on again, and has another name.
fn on(filter: &Value) -> Value {
    json!([{"set": filter["id"], "field": "on", "now": true}, {"set": filter["id"], "field": "name", "now": "Deep"}])
}

/// What the person's window asks for is done. Gives the number of the change it made.
fn does(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    let answer = window.until(ask).pop().expect("an answer");
    assert_ne!(answer["is"], "refused", "{answer}");
    answer["change"]["edit"].clone()
}

/// A look at one thing, which says nothing of what others changed.
fn look(agent: &Agent) -> String {
    agent.does("look", json!({"at": ["tune"]}))
}

/// This comes first in its next reply, and only in that one.
fn is_told_once(agent: &Agent, line: &str) {
    let said = look(agent);
    let name = &agent.name;
    let first = said.split_once(".\n\n").map(|(_, rest)| rest);
    let first = first.unwrap_or_else(|| panic!("{said}"));
    assert!(said.starts_with(&format!("You are {name}, as before.")));
    assert!(first.starts_with(&format!("{line}\n\n")), "{line}\n{said}");
    let again = look(agent);
    assert!(!again.contains(line), "{again}");
}

#[test]
fn an_agent_is_told_that_a_person_cancelled_its_changes() {
    let two = Two::playing();
    let before = look(&two.marlow);
    let (first, second) = (cutoff(&two.juniper, 900), cutoff(&two.juniper, 1_000));
    let (mut window, _) = two.person();
    for number in [second, first] {
        does(&mut window, json!({"is": "cancel", "number": number}));
    }
    is_told_once(
        &two.juniper,
        &format!(
            "#{second} and #{first} won't happen: the person cancelled them. Don't build on them, and ask before you do them again."
        ),
    );
    assert_eq!(look(&two.marlow), before);
}

/// Whether the wait or the person comes first, it's over at once and says the same.
#[test]
fn a_wait_ends_when_a_person_cancels_what_it_waits_for() {
    let two = Two::playing();
    let edit = cutoff(&two.juniper, 900);
    let ramp = json!({"do": [{"ramp": "tune/filter.cutoff", "to": "5 kHz", "over": "2 bars"}], "when": "bar 9"});
    let ramp = number(&two.juniper.does("cue", ramp));
    let (mut window, _) = two.person();
    for number in [edit, ramp] {
        let juniper = two.juniper.clone();
        let waits =
            thread::spawn(move || juniper.does("look", json!({"wait": 50, "at": ["tune"]})));
        does(&mut window, json!({"is": "cancel", "number": number}));
        let said = waits.join().expect("it's answered");
        let line = format!("#{number} won't happen: the person cancelled it.");
        assert!(said.contains(&line), "{said}");
        assert!(!said.contains("landed at"), "{said}");
        assert!(!said.contains(&format!("your #{number} landed")), "{said}");
        assert!(!said.contains("Nobody else changed anything"), "{said}");
    }
}

#[test]
fn both_agents_are_told_when_one_brings_the_others_change_forward() {
    let two = Two::playing();
    let steps = json!([clip("New"), {"set": {"bass/filter.cutoff": 900}}]);
    let made = waits(&two.juniper, steps);
    let said = launch(&two.marlow, "bass/New", "now");
    let line = format!("Juniper's #{made} landed early, because your #");
    let rest = said.strip_prefix(&line).unwrap_or_else(|| panic!("{said}"));
    let cue = rest.split(' ').next().expect("a number");
    assert!(
        rest.starts_with(&format!("{cue} needed it.\n\n#{cue} ")),
        "{said}"
    );
    is_told_once(
        &two.juniper,
        &format!(
            "#{made} landed early, because Marlow's #{cue} needed it. Nothing is wrong with it."
        ),
    );
}

#[test]
fn an_agent_that_brings_its_own_change_forward_reads_one_line() {
    let two = Two::playing();
    let steps = json!([clip("New"), {"set": {"bass/filter.cutoff": 900}}]);
    let made = waits(&two.juniper, steps);
    let said = launch(&two.juniper, "bass/New", "now");
    assert_eq!(said.matches("landed early").count(), 1, "{said}");
    let line = format!("#{made} landed early, because your #");
    assert!(said.starts_with(&line), "{said}");
}

/// However often the person does it, there's one line, for the last time.
#[test]
fn an_agent_is_told_that_an_undo_made_its_change_heard() {
    let two = Two::playing();
    let before = look(&two.marlow);
    // The filter has another name after this.
    let (mut window, filter) = two.person();
    let edit = off(&two.juniper, "bar 9");
    let mut turned = json!(null);
    for _ in 0..3 {
        turned = does(&mut window, json!({"is": "edit", "steps": on(&filter)}));
        does(&mut window, json!({"is": "undo", "number": turned}));
    }
    let line = format!(
        "#{edit} is heard already, at least in part, because the person undid #{turned}. It still lands as planned."
    );
    let said = look(&two.juniper);
    assert_eq!(said.matches("is heard already").count(), 1, "{said}");
    assert!(said.contains(&format!("\n\n{line}\n\n")), "{said}");
    assert!(!look(&two.juniper).contains(&line));
    assert_eq!(look(&two.marlow), before);
}

/// A person sets the same, and undoes that. Of two that they set, one also does something else.
#[test]
fn an_agent_is_told_that_a_person_set_the_same_and_that_its_change_waits_again() {
    let two = Two::playing();
    let cutoffs = cutoff(&two.juniper, 900);
    let (mut window, filter) = two.person();
    let press = |window: &mut Window, field: &str, now: Value| {
        let steps = json!([{"set": filter["id"], "field": field, "now": now}]);
        does(window, json!({"is": "edit", "steps": steps}))
    };
    let same = press(&mut window, "set.cutoff", json!(900));
    is_told_once(
        &two.juniper,
        &format!(
            "#{cutoffs} is heard already, at least in part, because the person set the same in #{same}."
        ),
    );
    does(&mut window, json!({"is": "undo", "number": same}));
    is_told_once(
        &two.juniper,
        &format!("#{cutoffs} waits to land again, because the person undid #{same}."),
    );
    let both = off(&two.juniper, "bar 9");
    let same = press(&mut window, "on", json!(false));
    is_told_once(
        &two.juniper,
        &format!(
            "#{both} is heard already, at least in part, because the person set the same in #{same}. It still lands as planned."
        ),
    );
}

#[test]
fn an_agent_is_told_that_the_clip_it_launches_is_gone_and_by_whom() {
    let mut two = Two::paused();
    let before = look(&two.juniper);
    let cue = number(&launch(&two.marlow, "bass/High", "bar"));
    let steps = json!([{"remove": "bass/High"}]);
    let gone = number(&two.juniper.does("edit", json!({"steps": steps})));
    two.dawai.does(r#"{"do":"play"}"#);
    two.goes_on(2 * BAR);
    is_told_once(
        &two.marlow,
        &format!("#{cue} didn't launch High: Juniper removed it in #{gone}."),
    );
    assert_eq!(look(&two.juniper), before);
}

/// It moves the moment of everything that waits. That the agent is told at all shows after it.
#[test]
fn a_new_tempo_tells_nobody_anything() {
    let two = Two::playing();
    let before = look(&two.juniper);
    let edit = cutoff(&two.juniper, 900);
    let (mut window, _) = two.person();
    let slower = json!({"steps": [{"set": {"song.tempo": 200}}], "when": "now"});
    two.marlow.does("edit", slower);
    assert_eq!(look(&two.juniper), before);
    does(&mut window, json!({"is": "cancel", "number": edit}));
    let line = format!(
        "#{edit} won't happen: the person cancelled it. Don't build on it, and ask before you do it again."
    );
    is_told_once(&two.juniper, &line);
}

/// In every order: the wait or the undo first, or neither until its bar has gone by. The other change shows that bar 9 came.
#[test]
fn a_change_that_a_person_undid_while_it_waited_never_landed() {
    for looks_before_its_bar in [true, false] {
        let mut two = Two::playing();
        let undone = cutoff(&two.juniper, 900);
        let lands = waits(&two.juniper, json!([{"set": {"bass.level": "-9 dB"}}]));
        let (mut window, _) = two.person();
        let line = format!(
            "#{undone} won't happen: the person cancelled it. Don't build on it, and ask before you do it again."
        );
        let out = format!("your #{undone} was taken out before it landed");
        let undo = json!({"is": "undo", "number": undone});
        let its_wait = json!({"wait": 50, "at": ["tune"]});
        if looks_before_its_bar {
            let (juniper, wait) = (two.juniper.clone(), its_wait.clone());
            let waits = thread::spawn(move || juniper.does("look", wait));
            does(&mut window, undo);
            let said = waits.join().expect("it's answered");
            assert_eq!(said.matches(&line).count(), 1, "{said}");
            assert!(!said.contains("landed at"), "{said}");
        } else {
            does(&mut window, undo);
        }
        two.goes_on(9 * BAR);
        let said = two.juniper.does("look", its_wait);
        assert!(
            said.contains(&format!("your #{lands} landed at bar 9")),
            "{said}"
        );
        let is_new = !looks_before_its_bar;
        assert_eq!(said.contains(&line), is_new, "{said}");
        assert_eq!(said.contains(&out), is_new, "{said}");
        let said = look(&two.marlow);
        assert!(!said.contains("won't happen"), "{said}");
    }
}

/// What it reads is how it is now.
#[test]
fn an_agent_whose_change_was_undone_and_brought_back_only_reads_that_it_waits_again() {
    let two = Two::playing();
    let edit = cutoff(&two.juniper, 900);
    let (mut window, _) = two.person();
    let undo = does(&mut window, json!({"is": "undo", "number": edit}));
    does(&mut window, json!({"is": "undo", "number": undo}));
    let line = format!("#{edit} waits to land again, because the person brought it back.");
    let said = look(&two.juniper);
    assert!(said.contains(&format!("\n\n{line}\n\n")), "{said}");
    assert!(!said.contains("won't happen"), "{said}");
}

/// The same once it was cancelled. Then it's what brings it back that waits.
#[test]
fn an_agent_whose_change_was_cancelled_and_brought_back_reads_its_new_number() {
    let two = Two::playing();
    let edit = off(&two.juniper, "bar 9");
    let (mut window, _) = two.person();
    let undo = does(&mut window, json!({"is": "cancel", "number": edit}));
    let back = does(&mut window, json!({"is": "undo", "number": undo}));
    let line =
        format!("#{edit} waits to land again as #{back}, because the person brought it back.");
    let said = look(&two.juniper);
    assert!(said.contains(&format!("\n\n{line}\n\n")), "{said}");
    assert!(!said.contains("won't happen"), "{said}");
}

/// It lands on the fourth bar line from here: bar 5, half a bar into the song.
fn in_four_bars(agent: &Agent) -> u64 {
    let steps = json!([{"set": {"bass/filter.cutoff": 900}}]);
    number(&agent.does("edit", json!({"steps": steps, "when": "4 bars"})))
}

/// In beats from the start of the song.
fn jump(window: &mut Window, beats: u32) {
    does(window, json!({"is": "jump", "at": beats}));
}

/// Beat 78 is in the middle of bar 20, and beat 94 in the middle of bar 24.
#[test]
fn an_agent_is_told_once_where_its_change_lands_after_jumps() {
    let two = Two::playing();
    let before = look(&two.marlow);
    let edit = in_four_bars(&two.juniper);
    let (mut window, _) = two.person();
    for beats in [78, 110, 94] {
        jump(&mut window, beats);
    }
    let said = look(&two.juniper);
    assert_eq!(said.matches("instead of").count(), 1, "{said}");
    let line = format!("#{edit} now lands at bar 28 instead of bar 5.");
    assert!(said.contains(&format!("\n\n{line}\n\n")), "{said}");
    // From here on that's the bar it knows.
    jump(&mut window, 78);
    let line = format!("#{edit} now lands at bar 24 instead of bar 28.");
    is_told_once(&two.juniper, &line);
    assert_eq!(look(&two.marlow), before);
}

/// That it's told at all shows after it.
#[test]
fn jumps_that_end_where_they_began_tell_nobody_anything() {
    let two = Two::playing();
    let before = look(&two.juniper);
    let edit = in_four_bars(&two.juniper);
    let (mut window, _) = two.person();
    jump(&mut window, 78);
    jump(&mut window, 2);
    assert_eq!(look(&two.juniper), before);
    jump(&mut window, 78);
    let line = format!("#{edit} now lands at bar 24 instead of bar 5.");
    is_told_once(&two.juniper, &line);
}

/// Beat 44 is where bar 12 begins. A `wait` says where it landed, and that's enough.
#[test]
fn an_agent_is_told_where_its_change_landed_when_a_jump_went_past_its_bar() {
    let two = Two::playing();
    let edit = cutoff(&two.juniper, 900);
    let theirs = waits(&two.marlow, json!([{"set": {"bass.level": "-9 dB"}}]));
    let (mut window, _) = two.person();
    jump(&mut window, 44);
    let line = format!("#{edit} landed at bar 12 instead of bar 9.");
    is_told_once(&two.juniper, &line);
    let said = two.marlow.does("look", json!({"wait": 50, "at": ["tune"]}));
    assert!(
        said.contains(&format!("your #{theirs} landed at bar 12")),
        "{said}"
    );
    assert!(!said.contains("instead of"), "{said}");
}

#[test]
fn an_agent_is_told_when_the_song_goes_round_and_never_gets_to_its_bar() {
    let two = Two::playing();
    let edits = [cutoff(&two.juniper, 900), cutoff(&two.juniper, 1_000)];
    let cue = json!({"do": [{"loop": "bars 1-4"}], "when": "now"});
    two.marlow.does("cue", cue);
    let line = format!(
        "#{} and #{} were to land at bar 9, but the song doesn't get there while bars 1-4 loop. They still wait.",
        edits[0], edits[1]
    );
    is_told_once(&two.juniper, &line);
    // Then they land where it asked for, so there's nothing to tell.
    let cue = json!({"do": [{"loop": "off"}], "when": "now"});
    two.marlow.does("cue", cue);
    let said = look(&two.juniper);
    assert!(!said.contains(&format!("#{}", edits[0])), "{said}");
}

/// It would end one after another while a person looks for a place in the song.
#[test]
fn a_move_alone_doesnt_end_a_wait() {
    let two = Two::playing();
    look(&two.juniper);
    let edit = in_four_bars(&two.juniper);
    let (mut window, _) = two.person();
    jump(&mut window, 78);
    let its_wait = json!({"wait": 0.1, "at": ["tune"]});
    let said = two.juniper.does("look", its_wait);
    assert!(said.contains("Nobody else changed anything."), "{said}");
    let line = format!("#{edit} now lands at bar 24 instead of bar 5.");
    assert!(said.contains(&line), "{said}");
}

#[test]
fn a_change_that_moved_and_was_then_cancelled_is_only_cancelled() {
    let two = Two::playing();
    let edit = in_four_bars(&two.juniper);
    let (mut window, _) = two.person();
    jump(&mut window, 78);
    does(&mut window, json!({"is": "cancel", "number": edit}));
    let said = look(&two.juniper);
    let line = format!("#{edit} won't happen: the person cancelled it.");
    assert!(said.contains(&line), "{said}");
    assert!(!said.contains("instead of"), "{said}");
}

/// Its own line says where it lands now. And once the agents are stopped, it's over.
#[test]
fn a_change_heard_early_isnt_planned_as_before_once_it_moved_or_ended() {
    let two = Two::playing();
    let (mut window, filter) = two.person();
    let edit = off(&two.juniper, "4 bars");
    let is_heard_early = |window: &mut Window| {
        let turned = does(window, json!({"is": "edit", "steps": on(&filter)}));
        does(window, json!({"is": "undo", "number": turned}));
    };
    is_heard_early(&mut window);
    jump(&mut window, 78);
    let said = look(&two.juniper);
    let early = format!("#{edit} is heard already");
    assert!(said.contains(&early), "{said}");
    assert!(!said.contains("as planned"), "{said}");
    let line = format!("#{edit} now lands at bar 24 instead of bar 5.");
    assert!(said.contains(&line), "{said}");
    is_heard_early(&mut window);
    // Whoever looks has the news sorted for everyone, so this one is there before the change ends.
    look(&two.marlow);
    does(&mut window, json!({"is": "stop_agents"}));
    let said = look(&two.juniper);
    assert!(said.contains(&format!("#{edit}")), "{said}");
    assert!(!said.contains(&early), "{said}");
}
