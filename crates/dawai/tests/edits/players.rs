//! Players as an agent has them: added, tried, started, looked at, changed and stopped, with code that's really run.
use super::*;

const LEAVES_OUT: &str = "function loop({notes, n}) { return notes.filter((x, i) => i != n) }";

fn desk() -> Desk {
    let mut desk = Desk::new();
    desk.does(help::song());
    desk
}

fn add(code: &str) -> Json {
    json!([{"add": "player", "name": "gaps", "to": "drums/Four", "code": code}])
}

impl Desk {
    #[track_caller]
    fn cue_as(&mut self, who: &str, act: Json) -> String {
        let said = self.call(who, cue, json!({"do": [act], "when": "now"}));
        no_ids(&said.unwrap_or_else(|no| panic!("{no}")))
    }

    fn looks(&mut self, at: &str) -> String {
        no_ids(&self.call("Juniper", look, json!({"at": [at]})).unwrap())
    }

    fn plays_on(&mut self, seconds: f64) {
        let samples = (seconds * 48_000.0) as usize;
        self.song.go_on(samples, |_| {}).unwrap();
    }
}

#[test]
fn adding_one_tries_it_for_two_loops_and_says_what_they_gave() {
    let mut desk = desk();
    let said = desk.does(add(LEAVES_OUT));
    let says = "Added gaps, a player on Drums/Four. It isn't running yet: {\"do\": [{\"start\": \"gaps\"}]} in `cue` starts it\n\
        Tried for two loops, and nobody heard them:\n\
        Loop 1, at bar 1: 3 notes, for 4 written: 1|1 C2 .25 v110, 1|3 C2 .25 v110, 1|4 C2 .25 v110\n\
        Loop 2, at bar 2: 3 notes, for 4 written: 1|1 C2 .25 v110, 1|2 C2 .25 v110, 1|4 C2 .25 v110";
    assert_eq!(said, says);
    let same =
        desk.does(json!([{"set": {"gaps.code": "function loop({notes}) { return notes }"}}]));
    assert!(
        same.starts_with("gaps.code is changed. It isn't running: "),
        "{same}"
    );
    let loops =
        "Loop 1, at bar 1: 4 notes, as they're written\nLoop 2, at bar 2: the same notes as loop 1";
    assert!(same.ends_with(loops), "{same}");
    let none = desk.does(json!([{"set": {"gaps.code": "function loop() { return [] }"}}]));
    assert!(
        none.contains("Loop 1, at bar 1: no notes, so Drums/Four is silent in it"),
        "{none}"
    );
}

#[test]
fn code_that_goes_wrong_never_gets_into_the_song() {
    let mut desk = desk();
    let breaks = "function loop({n, notes}) { return n < 2 ? notes : nots }";
    let no = desk.refuses(add(breaks));
    assert!(no.starts_with("The code of gaps fails in loop 2: "), "{no}");
    assert!(no.contains("nots"), "{no}");
    let no = desk.refuses(add("function loop() { while (true); }"));
    assert!(
        no.starts_with("The code of gaps used 50 ms in loop 1 without finishing. "),
        "{no}"
    );
    // They count whatever they are. Writing out so many whole notes can take a slow computer over 50 ms.
    let many = "function loop() { return Array(6200).fill(0) }";
    let no = desk.refuses(add(many));
    assert!(
        no.starts_with("The code of gaps gave 6,200 notes in loop 1, and 5,000 is the most. "),
        "{no}"
    );
    let sets = "function loop({notes}) { return {notes, set: {\"kick.level\": -6}} }";
    let no = desk.refuses(add(sets));
    assert!(no.contains("a player can't move settings yet"), "{no}");
    let on_a_track = json!([{"add": "player", "name": "gaps", "to": "drums", "code": LEAVES_OUT}]);
    let no = desk.refuses(on_a_track);
    assert!(
        no.starts_with("So far a player goes on a clip, and Drums is a track. "),
        "{no}"
    );
}

#[test]
fn its_started_looked_at_and_stopped_by_name() {
    let mut desk = desk();
    desk.does(add(LEAVES_OUT));
    assert!(
        desk.looks("gaps")
            .contains(": not running. {\"start\": \"gaps\"} in cue starts it")
    );
    let waits = desk.cue_as("Juniper", json!({"start": "gaps"}));
    assert!(
        waits.contains("Nothing is playing, so it waits for that"),
        "{waits}"
    );
    assert!(desk.looks("gaps").contains(": starts when the music plays"));
    desk.cue_as("Juniper", json!({"play": true}));
    desk.plays_on(0.5);
    let full = desk.looks("gaps");
    let says = "gaps, a player on Drums/Four, by Juniper: running, in loop 1, at bar 1\n\
        Its notes in this loop:\n1|1 C2 .25 v110\n1|3 C2 .25 v110\n1|4 C2 .25 v110\nIts code:\n";
    assert!(full.starts_with(says), "{full}");
    let outline = desk.call("Robin", look, json!({})).unwrap();
    assert!(
        outline.contains("gaps, a player on Drums/Four: running"),
        "{outline}"
    );
    let again = desk.cue_as("Juniper", json!({"start": "gaps"}));
    assert!(again.contains("gaps plays on Drums/Four from "), "{again}");
    assert!(
        again.contains("It was running, so it starts again, with n from 1."),
        "{again}"
    );
    desk.cue_as("Robin", json!({"stop": "gaps"}));
    let full = desk.looks("gaps");
    assert!(full.contains(": stopped by "), "{full}");
    let same = desk.cue_as("Robin", json!({"stop": "gaps"}));
    assert_eq!(same, "gaps isn't running, so nothing was done.");
    let told = told(&mut desk, "Juniper");
    assert!(
        told.starts_with("Your player gaps was stopped by "),
        "{told}"
    );
}

/// `#12 is waiting: ...` is 12.
fn number_in(said: &str) -> u64 {
    let digits = said.trim_start_matches('#').split(' ').next();
    digits.unwrap().parse().unwrap()
}

#[test]
fn a_stop_names_the_starts_that_still_wait() {
    let mut desk = desk();
    desk.does(add(LEAVES_OUT));
    let start = json!({"do": [{"start": "gaps"}]});
    let said = desk.call("Juniper", cue, start).unwrap();
    let number = number_in(&said);
    let own = desk.cue_as("Juniper", json!({"stop": "gaps"}));
    let says = format!(
        "gaps isn't running, so nothing was done. But #{number} still waits, and will start gaps when it lands. \
        {{\"cancel\": {number}}} takes back all of #{number}."
    );
    assert_eq!(own, says);
    let others = desk.cue_as("Robin", json!({"stop": "gaps"}));
    let begins = format!("gaps isn't running, so nothing was done. But #{number} by ");
    assert!(others.starts_with(&begins), "{others}");
    let ends = " still waits, and will start gaps when it lands. If it shouldn't, ask them to take it back.";
    assert!(others.ends_with(ends), "{others}");
    let cancel = json!({"do": [{"cancel": number}]});
    desk.call("Juniper", cue, cancel).unwrap();
    desk.cue_as("Juniper", json!({"play": true}));
    desk.plays_on(2.5);
    let full = desk.looks("gaps");
    assert!(full.contains(": not running. "), "{full}");
}

#[test]
fn a_stop_says_nothing_of_a_start_that_comes_before_it() {
    let mut desk = desk();
    desk.does(add(LEAVES_OUT));
    desk.cue_as("Juniper", json!({"play": true}));
    let at = |act: Json, bar: &str| json!({"do": [act], "when": bar});
    let start = at(json!({"start": "gaps"}), "bar 5");
    desk.call("Juniper", cue, start).unwrap();
    let later = at(json!({"stop": "gaps"}), "bar 7");
    let said = desk.call("Juniper", cue, later).unwrap();
    assert!(!said.contains("still waits"), "{said}");
    let before = at(json!({"stop": "gaps"}), "bar 3");
    let said = desk.call("Juniper", cue, before).unwrap();
    assert!(
        said.contains(" still waits, and will start gaps when it lands."),
        "{said}"
    );
}

#[test]
fn the_same_code_for_two_is_tried_for_each() {
    let mut desk = desk();
    let same = "function loop({notes}) { return notes }";
    let both = json!([
        {"add": "player", "name": "gaps", "to": "drums/Four", "code": same},
        {"add": "player", "name": "turns", "to": "bass/Answer", "code": same},
    ]);
    desk.does(both);
    let set = |code: &str| json!([{"set": {"gaps.code": code, "turns.code": code}}]);
    // The two clips have four notes each, and only one of them has a G.
    let breaks = "function loop({notes}) { return notes.some(x => x.pitch == 31) ? nots : notes }";
    let no = desk.refuses(set(breaks));
    assert!(
        no.starts_with("The code of turns fails in loop 1: "),
        "{no}"
    );
    let said = desk.does(set("function loop() { return [] }"));
    for name in ["gaps", "turns"] {
        let says = format!("{name} was tried for two loops, and nobody heard them:");
        assert!(said.contains(&says), "{said}");
    }
}

/// What stands before this agent's next reply.
fn told(desk: &mut Desk, name: &str) -> String {
    let who = Who::new(name);
    let fields = json!({});
    tools::news(&mut Call {
        by: &who,
        name,
        is_new: false,
        fields: fields.as_object().unwrap(),
        here: &[],
        dawai: &mut desk.song,
    })
}

#[test]
fn whoever_started_one_is_told_when_it_fails() {
    let mut desk = desk();
    let later = "function loop({n, notes}) { return n < 3 ? notes : nots }";
    desk.does(add(later));
    desk.cue_as("Juniper", json!({"play": true}));
    desk.cue_as("Juniper", json!({"start": "gaps"}));
    desk.plays_on(6.0);
    let full = desk.looks("gaps");
    assert!(
        full.contains(": failed at bar ") && full.contains(", in loop 3: "),
        "{full}"
    );
    let told = told(&mut desk, "Juniper");
    assert!(
        told.starts_with("Your player gaps failed at bar "),
        "{told}"
    );
}
