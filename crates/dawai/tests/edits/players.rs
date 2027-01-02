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
        no.starts_with(
            "The code of gaps gave 6,200 notes and points in loop 1, and 5,000 is the most. "
        ),
        "{no}"
    );
    let on_a_track = json!([{"add": "player", "name": "gaps", "to": "drums", "code": LEAVES_OUT}]);
    let no = desk.refuses(on_a_track);
    let says = "A player goes on a clip, a setting or the song, and Drums is a track. ";
    assert!(no.starts_with(says), "{no}");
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

fn on(name: &str, to: &str, code: &str) -> Json {
    json!([{"add": "player", "name": name, "to": to, "code": code}])
}

#[test]
fn one_on_the_song_is_tried_looked_at_and_named_where_its_heard() {
    let mut desk = desk();
    let turns = "function loop({n, tracks}) { return n == 1 ? {drums: []} : {drums: tracks.drums.slice(0, 2)} }";
    let said = desk.does(on("breaks", "song", turns));
    let says = "Added breaks, a player on the song. It isn't running yet: {\"do\": [{\"start\": \"breaks\"}]} in `cue` starts it\n\
        Tried for two loops, and nobody heard them:\n\
        Loop 1, at bar 1: Drums silent\n\
        Loop 2, at bar 5: Drums 2 notes\n\
        Given nothing in either loop, so it plays as without this player: Bass";
    assert_eq!(said, says);
    let both = json!({"do": [{"play": "5|1"}, {"start": "breaks"}], "when": "now"});
    let starts = desk.call("Juniper", cue, both).unwrap();
    assert!(
        starts.contains(" breaks plays on the song from 5|1."),
        "{starts}"
    );
    desk.cue_as("Juniper", json!({"play": "1|1"}));
    let starts = desk.cue_as("Juniper", json!({"start": "breaks"}));
    assert!(
        starts.contains("breaks plays on the song from "),
        "{starts}"
    );
    desk.plays_on(1.0);
    let full = desk.looks("breaks");
    let says = "breaks, a player on the song, by Juniper: running, in loop 1, at bar 1\nDrums gets silence\nIts code:\n";
    assert!(full.starts_with(says), "{full}");
    let outline = desk.call("Robin", look, json!({})).unwrap();
    assert!(outline.contains(": breaks gives its notes. "), "{outline}");
    // A clip that's launched under it.
    desk.does(json!([{"add": "row", "name": "Loops"}, {"add": "clip", "to": "drums", "name": "Fill", "row": "Loops", "loop": "1 bar", "notes": "1|1 C2 .25 v90"}]));
    let on_the_bar = json!({"do": [{"launch": "drums/Fill"}], "when": "bar"});
    let launch = desk.call("Robin", cue, on_the_bar).unwrap();
    let says = "Drums gets its notes from breaks, a player on the song, so its clip isn't heard as written.";
    assert!(launch.contains(says), "{launch}");
    desk.plays_on(8.0);
    let full = desk.looks("breaks");
    let says = "Drums gets 2 notes: 5|1 C2 .25 v90, 6|1 C2 .25 v90\n";
    assert!(full.contains(says), "{full}");
    // A clip's own player comes before one on the song.
    desk.does(on(
        "own",
        "drums/Fill",
        "function loop({notes}) { return notes }",
    ));
    desk.cue_as("Juniper", json!({"start": "own"}));
    let launch = desk.cue_as("Robin", json!({"launch": "drums/Fill"}));
    assert!(!launch.contains("gets its notes from"), "{launch}");
    desk.plays_on(1.0);
    let full = desk.looks("breaks");
    assert!(
        full.contains(". Not heard, because own gives it notes"),
        "{full}"
    );
    desk.cue_as("Juniper", json!({"stop": "own"}));
    // Another that's started later comes first, and then a stopped track is silent for both.
    desk.does(on(
        "more",
        "song",
        "function loop({tracks}) { return {drums: tracks.drums} }",
    ));
    desk.cue_as("Juniper", json!({"start": "more"}));
    desk.plays_on(1.0);
    let full = desk.looks("breaks");
    assert!(
        full.contains(". Not heard, because more gives it notes"),
        "{full}"
    );
    desk.cue_as("Juniper", json!({"stop": "drums"}));
    let full = desk.looks("more");
    assert!(
        full.contains(". Not heard, because the track is stopped"),
        "{full}"
    );
}

#[test]
fn two_tracks_with_one_name_are_left_out_and_its_said() {
    let mut desk = desk();
    let last = desk.id(Kind::Track, "Drums");
    // Only a person can give a name that another track has.
    let steps = vec![Step::set(last, "name", "bass")];
    desk.song
        .edit(steps, Ask::person(By::new(&Who::new("p1"), 0, 1)))
        .unwrap();
    let said = desk.does(on("breaks", "song", "function loop() { return {} }"));
    let ends = "Left out: two tracks are called Bass. Rename one to use them";
    assert!(said.ends_with(ends), "{said}");
}

#[test]
fn one_on_a_setting_is_tried_and_says_who_has_it() {
    let mut desk = desk();
    let opens = "function loop({n}) { return n < 3 ? [{at: 0, value: 400, then: 'line'}, {at: 8, value: '2 kHz'}] : 99000 }";
    let high = desk.does(on(
        "high",
        "bass/filter.cutoff",
        "function loop() { return 99000 }",
    ));
    let ends = "Loop 1, at bar 1: 20 kHz. Bass/Filter.cutoff can't be 99000, so it's 20 kHz\nLoop 2, at bar 5: the same as loop 1";
    assert!(high.ends_with(ends), "{high}");
    let said = desk.does(on("opens", "bass/filter.cutoff", opens));
    assert!(
        said.starts_with("Added opens, a player on Bass/Filter.cutoff. "),
        "{said}"
    );
    let ends = "Loop 1, at bar 1: 1|1 400 Hz line, 3|1 2 kHz\nLoop 2, at bar 5: the same as loop 1";
    assert!(said.ends_with(ends), "{said}");
    desk.cue_as("Juniper", json!({"play": true}));
    let starts = desk.cue_as("Juniper", json!({"start": "opens"}));
    assert!(
        starts.contains("opens plays on Bass/Filter.cutoff from "),
        "{starts}"
    );
    desk.plays_on(5.0);
    let full = desk.looks("opens");
    assert!(
        full.contains("\nIt moves Bass/Filter.cutoff: 2 kHz now\n"),
        "{full}"
    );
    let bass = desk.looks("bass/filter");
    assert!(
        bass.contains("opens, a player of Juniper (you), moves it"),
        "{bass}"
    );
    desk.plays_on(12.0);
    let full = desk.looks("opens");
    assert!(
        full.contains("Bass/Filter.cutoff can't be 99000, so it's 20 kHz"),
        "{full}"
    );
    // A ramp has it now, and a start doesn't take it back.
    let ramp = json!({"ramp": "bass/filter.cutoff", "to": "1 kHz", "over": "1 bar"});
    desk.cue_as("Robin", ramp);
    desk.plays_on(0.5);
    let full = desk.looks("opens");
    assert!(
        full.contains("It isn't heard on Bass/Filter.cutoff, because "),
        "{full}"
    );
    let starts = desk.cue_as("Juniper", json!({"start": "opens"}));
    let says = " moved Bass/Filter.cutoff live, so opens isn't heard on it. If they agree, give it back with {\"back\": \"bass/filter.cutoff\"}, and start opens after that.";
    assert!(starts.contains(says), "{starts}");
}

#[test]
fn one_on_a_clip_can_move_settings_and_leaves_alone_whats_given_back() {
    let mut desk = desk();
    let both = "function loop({n, notes}) { return {notes, set: {'bass/filter.cutoff': 500 + n}} }";
    let said = desk.does(on("both", "drums/Four", both));
    let says = "Loop 1, at bar 1: 4 notes, as they're written. Bass/Filter.cutoff: 501 Hz\n\
        Loop 2, at bar 2: the same notes as loop 1. Bass/Filter.cutoff: 502 Hz";
    assert!(said.ends_with(says), "{said}");
    let only = "function loop() { return {set: {'bass/filter.cutoff': 500}} }";
    let said = desk.does(json!([{"set": {"both.code": only}}]));
    let says = "Loop 1, at bar 1: only settings, so what's written plays. Bass/Filter.cutoff: 500 Hz\n\
        Loop 2, at bar 2: only settings, so what's written plays. The same settings as loop 1";
    assert!(said.ends_with(says), "{said}");
    desk.cue_as("Juniper", json!({"play": true}));
    desk.cue_as("Juniper", json!({"start": "both"}));
    desk.plays_on(1.0);
    desk.cue_as("Robin", json!({"back": "bass/filter.cutoff"}));
    desk.plays_on(3.0);
    let full = desk.looks("both");
    assert!(
        full.contains("It leaves Bass/Filter.cutoff alone, because "),
        "{full}"
    );
}

#[test]
fn a_setting_that_isnt_there_or_a_value_it_cant_have_refuses_the_edit() {
    let mut desk = desk();
    let sets = |set: &str| {
        let code = format!(
            "function loop({{n, notes}}) {{ return n < 2 ? notes : {{notes, set: {set}}} }}"
        );
        on("gaps", "drums/Four", &code)
    };
    for (set, why) in [
        ("{'bass/filter.cutof': 5}", "Bass/Filter has no \"cutof\""),
        (
            "{'bass/filter.cutoff': 'high'}",
            "\"bass/filter.cutoff\" can't be \"high\"",
        ),
        (
            "{'bass/filter.cutoff': 500, 'Bass/Filter.cutoff': 600}",
            "are the same setting",
        ),
    ] {
        let no = desk.refuses(sets(set));
        assert!(no.starts_with("The code of gaps fails in loop 2: "), "{no}");
        assert!(no.contains(why), "{no}");
    }
    assert_eq!(desk.records().of(Kind::Player).count(), 0);
    let no = desk.refuses(on(
        "gaps",
        "drums/Four.loop",
        "function loop() { return 1 }",
    ));
    assert!(
        no.starts_with("\"drums/Four.loop\" can't be moved while it plays. "),
        "{no}"
    );
}

#[test]
fn a_cue_that_gives_a_setting_back_and_starts_its_player_needs_no_advice() {
    let mut desk = desk();
    desk.does(on(
        "opens",
        "bass/filter.cutoff",
        "function loop() { return '2 kHz' }",
    ));
    desk.cue_as("Juniper", json!({"play": true}));
    let ramp = json!({"ramp": "bass/filter.cutoff", "to": "1 kHz", "over": "1 bar"});
    desk.cue_as("Robin", ramp);
    desk.plays_on(0.5);
    let (back, start) = (
        json!({"back": "bass/filter.cutoff"}),
        json!({"start": "opens"}),
    );
    // The player would be stopped by what comes after its start.
    let wrong_way = json!({"do": [start, back], "when": "bar 9"});
    let said = desk.call("Juniper", cue, wrong_way).unwrap();
    assert!(said.contains(" so opens isn't heard on it. "), "{said}");
    let both = json!({"do": [back, start], "when": "bar"});
    let said = desk.call("Juniper", cue, both).unwrap();
    assert!(said.contains(" lands at bar "), "{said}");
    assert!(!said.contains("isn't heard on it"), "{said}");
    desk.plays_on(2.5);
    let full = desk.looks("opens");
    assert!(
        full.contains("It moves Bass/Filter.cutoff: 2 kHz now"),
        "{full}"
    );
}

#[test]
fn one_that_only_sets_leaves_its_clips_notes_to_one_on_the_song() {
    let mut desk = desk();
    let sets = "function loop() { return {set: {'bass/filter.cutoff': 500}} }";
    desk.does(on(
        "breaks",
        "song",
        "function loop() { return {drums: []} }",
    ));
    desk.does(json!([{"add": "row", "name": "Loops"}, {"add": "clip", "to": "drums", "name": "Fill", "row": "Loops", "loop": "1 bar", "notes": "1|1 C2 .25 v90"}]));
    desk.does(on("own", "drums/Fill", sets));
    desk.cue_as("Juniper", json!({"play": true}));
    for name in ["breaks", "own"] {
        desk.cue_as("Juniper", json!({"start": name}));
    }
    desk.cue_as("Robin", json!({"launch": "drums/Fill"}));
    desk.plays_on(1.0);
    let again = desk.cue_as("Robin", json!({"launch": "drums/Fill"}));
    let says = "Drums gets its notes from breaks, a player on the song, so its clip isn't heard as written.";
    assert!(again.contains(says), "{again}");
}

/// Every second kick.
const HALF: &str = "function loop({notes}) { return notes.filter((x, i) => i % 2 == 0) }";

impl Desk {
    fn tries_to_measure(&mut self, fields: Json) -> Result<String, String> {
        let hears = |call: &mut Call| tools::hear(call)?(&|| Ok(()));
        self.call("Juniper", hears, fields)
    }

    #[track_caller]
    fn measures(&mut self, fields: Json) -> String {
        let said = self.tries_to_measure(fields);
        said.unwrap_or_else(|no| panic!("{no}"))
    }
}

/// All but the first line, which has the number of the last change.
fn numbers(said: &str) -> &str {
    said.split_once('\n').unwrap().1
}

#[test]
fn what_one_gives_is_measured_before_anybody_hears_it() {
    let mut desk = desk();
    desk.does(add(HALF));
    let said = desk.measures(json!({"what": ["gaps"]}));
    let first = format!(
        "gaps, loops 1-4 on Drums/Four, from silence: 4 bars, after #{}. Only this track plays.\n",
        desk.newest()
    );
    assert!(said.starts_with(&first), "{said}");
    assert!(said.contains(", 8 notes C2"), "{said}");
    assert!(!said.contains("\nBass: "), "{said}");
    let bars = json!({"bars": "1-4", "what": ["drums"]});
    let written = desk.measures(bars.clone());
    assert!(written.contains(", 16 notes C2"), "{written}");
    assert!(!written.contains("is running"), "{written}");

    // While it runs, and further on, it's the same. What else is measured says that it isn't in it.
    desk.cue_as("Juniper", json!({"play": true}));
    desk.cue_as("Juniper", json!({"start": "gaps"}));
    desk.plays_on(5.0);
    assert!(desk.looks("gaps").contains("running, in loop 3"));
    let again = desk.measures(json!({"what": ["gaps"]}));
    assert_eq!(numbers(&again), numbers(&said));
    let line = "\ngaps is running on Drums/Four, and this has the written notes. To measure what it gives: \"what\": [\"gaps\"].\n";
    let while_it_runs = desk.measures(bars);
    assert!(while_it_runs.contains(line), "{while_it_runs}");
    let bass = desk.measures(json!({"bars": "1", "what": ["bass"]}));
    assert!(!bass.contains("gaps"), "{bass}");
}

#[test]
fn code_that_is_only_tried_is_measured_and_the_song_stays_as_it_is() {
    let mut desk = desk();
    let new = "function loop({notes, n, random}) { random(); return n == 2 ? [] : notes }";
    let before = (desk.records().clone(), desk.newest());
    let said = desk.measures(json!({"what": ["gaps"], "steps": add(new)}));
    assert!(said.contains(", 12 notes C2"), "{said}");
    let chances = "\nrandom() gives other numbers once gaps is in the song.\n";
    assert!(said.contains(chances), "{said}");
    assert!(before == (desk.records().clone(), desk.newest()));

    desk.does(add(HALF));
    let before = (desk.records().clone(), desk.newest());
    let with = |code: &str| json!({"what": ["gaps"], "steps": [{"set": {"gaps.code": code}}]});
    let said = desk.measures(with(
        "function loop({notes, n}) { return n == 1 ? {set: {'drums.level': -6}} : [] }",
    ));
    for line in [
        "\nIt moves Drums.level too, and that's in this.\n",
        "\nIt gives no list of notes in loop 1: what's written plays.\n",
        ", 4 notes C2",
    ] {
        assert!(said.contains(line), "{said}");
    }
    let silent = desk.measures(with("function loop() { return [] }"));
    let says = "\nDrums: silent. gaps gives no notes in these loops\n";
    assert!(silent.contains(says), "{silent}");
    let no = desk.tries_to_measure(with("function loop({n}) { return n < 3 ? [] : nots }"));
    let no = no.unwrap_err();
    assert!(no.starts_with("The code of gaps fails in loop 3: "), "{no}");
    assert!(no.ends_with(". Correct it in `steps`."), "{no}");
    let no = desk.tries_to_measure(with("function loop() { return {set: {nothing: 1}} }"));
    let no = no.unwrap_err();
    assert!(no.starts_with("The code of gaps fails in loop 1: "), "{no}");
    assert!(before == (desk.records().clone(), desk.newest()));

    // Two loops and a half fit, so it's two.
    let short = json!([{"set": {"drums/Four.for": "2.5 bars"}}]);
    let said = desk.measures(json!({"what": ["gaps"], "steps": short}));
    assert!(
        said.starts_with("gaps, loops 1-2 on Drums/Four, from silence: 2 bars, "),
        "{said}"
    );
}

/// The kick in every other loop, and the filter by the real bar.
const RESTLESS: &str = "function loop({n, bar}) { return {...(n % 2 ? {} : {drums: []}), set: {'bass/filter.cutoff': [{at: 0, value: 200 + 100 * bar, then: 'line'}, {at: 16, value: 2000}]}} }";

#[test]
fn one_on_the_song_is_measured_in_the_bars_that_are_asked_for() {
    let mut desk = desk();
    desk.does(on(
        "same",
        "song",
        "function loop({tracks}) { return {bass: tracks.bass, drums: tracks.drums} }",
    ));
    let asks = |name: &str, bars: &str| json!({"what": [name], "bars": bars});
    let written = desk.measures(json!({"bars": "3-8"}));
    let said = desk.measures(asks("same", "3-8"));
    let first = format!(
        "same, loops 1-2 on the song, bars 3-8, after #{}. Everything else plays as written.\n",
        desk.newest()
    );
    assert!(said.starts_with(&first), "{said}");
    assert_eq!(numbers(&said), numbers(&written));

    let before = (desk.records().clone(), desk.newest());
    let steps = on("restless", "song", RESTLESS);
    let with = |bars: &str| json!({"what": ["restless"], "bars": bars, "steps": steps});
    let said = desk.measures(with("1-8"));
    let line = "\nIt moves Bass/Filter.cutoff too, and that's in this.\n";
    assert!(said.contains(line), "{said}");
    // It leaves out four of the eight bars.
    assert!(said.contains(", 16 notes C2"), "{said}");
    let silent = "function loop() { return {drums: []} }";
    let steps = on("quiet", "song", silent);
    let said = desk.measures(json!({"what": ["quiet"], "bars": "1-4", "steps": steps}));
    let line = "\nDrums: silent. quiet gives it no notes in these bars\n";
    assert!(said.contains(line), "{said}");
    let wrong = "function loop({n}) { return n < 2 ? {} : nots }";
    let steps = on("quiet", "song", wrong);
    let no = desk.tries_to_measure(json!({"what": ["quiet"], "bars": "1-8", "steps": steps}));
    let no = no.unwrap_err();
    assert!(
        no.starts_with("The code of quiet fails in loop 2: "),
        "{no}"
    );
    assert!(before == (desk.records().clone(), desk.newest()));

    // Another that runs on a clip there isn't in it.
    desk.does(add(HALF));
    desk.cue_as("Juniper", json!({"play": true}));
    desk.cue_as("Juniper", json!({"start": "gaps"}));
    desk.plays_on(1.0);
    let said = desk.measures(asks("same", "3-8"));
    let line = "\ngaps is running on Drums/Four, and it isn't in this. To measure what it gives: \"what\": [\"gaps\"].\n";
    assert!(said.contains(line), "{said}");
    let all = numbers(&said).replace(line.trim_start(), "");
    assert_eq!(all, numbers(&written));
}

#[test]
fn one_on_a_setting_is_measured_in_the_bars_that_are_asked_for() {
    let mut desk = desk();
    let sounds_as = |desk: &mut Desk, cutoff: &str| {
        let steps = json!([{"set": {"bass/filter.cutoff": cutoff}}]);
        // Named, so that both have their lines, as the player's reply does.
        let what = ["main", "bass", "drums"];
        desk.measures(json!({"bars": "1-8", "what": what, "steps": steps}))
    };
    let still = sounds_as(&mut desk, "900 Hz");
    let code = "function loop() { return 900 }";
    desk.does(on("drift", "bass/filter.cutoff", code));
    let asks = json!({"what": ["drift"], "bars": "1-8"});
    let said = desk.measures(asks);
    let first = "drift, loops 1-2 on Bass/Filter.cutoff, bars 1-8, after #";
    assert!(said.starts_with(first), "{said}");
    assert_eq!(numbers(&said), numbers(&still));
    let no = desk.tries_to_measure(json!({"what": ["drift"]}));
    let says = r#"drift is on Bass/Filter.cutoff, so say which bars. Use "bars": "17-24"."#;
    assert_eq!(no.unwrap_err(), says);
}

/// The code on the pages of ready-made players, which the app's menu adds too.
#[test]
fn the_ready_made_ones_vary_a_clip_and_are_never_louder_than_its_written() {
    use ::players::{Ask, Note, Runner, To};
    let runner = Runner::new(helper(), std::time::Duration::from_secs(60));
    let note = |at, pitch, length, velocity| Note {
        at,
        pitch,
        length,
        velocity,
    };
    let written = vec![
        note(0.0, 36.0, 0.25, 110.0),
        // Two at once, and one that begins while the same pitch still sounds.
        note(1.0, 36.0, 1.5, 90.0),
        note(1.0, 60.0, 1.0, 127.0),
        note(2.0, 36.0, 0.25, 40.0),
        // This one goes on past the end.
        note(3.5, 60.0, 2.0, 1.0),
    ];
    for name in ["vary the notes", "repeat some notes"] {
        let page = tools::pages().find(|page| page.name == name).unwrap();
        let adds = |line: &&str| line.starts_with("{\"add\": \"player\", ");
        let lines: Vec<&str> = page.text.lines().filter(adds).collect();
        let [line] = lines[..] else {
            panic!("{name}: {lines:?}");
        };
        let step: Json = serde_json::from_str(line).unwrap();
        let plays = |notes: &[Note], n| {
            let ask = Ask {
                to: To::Clip(notes.to_vec()),
                code: step["code"].as_str().unwrap().into(),
                seed: 1,
                n,
                bar: n as i64,
                beats: 4.0,
                key: "C major".into(),
                tracks: Default::default(),
            };
            runner.play(n, ask);
            let answer = runner.wait(std::time::Duration::from_secs(60)).unwrap();
            let gave = answer.went.unwrap_or_else(|no| panic!("{name}: {no}"));
            assert!(gave.changed.is_empty(), "{name}: {:?}", gave.changed);
            gave.notes.unwrap()
        };
        assert!(plays(&[], 1).is_empty(), "{name}");
        let loops: Vec<Vec<Note>> = (1..=8).map(|n| plays(&written, n)).collect();
        assert!(loops.iter().any(|notes| *notes != loops[0]), "{name}");
        for notes in &loops {
            for (i, x) in notes.iter().enumerate() {
                // It's a written note or a part of one, and no louder.
                let is_in = |own: &Note| {
                    let ends = own.at + own.length + 1e-9;
                    own.pitch == x.pitch && own.at <= x.at && x.at + x.length <= ends
                };
                let mut own = written.iter().filter(|own| is_in(own));
                assert!(own.any(|own| x.velocity <= own.velocity), "{name}: {x:?}");
                let at_once = |other: &Note| other.at == x.at && other.pitch == x.pitch;
                assert!(!notes[..i].iter().any(at_once), "{name}: {x:?} twice");
            }
        }
        let sorted = |notes: &[Note]| {
            let mut notes = notes.to_vec();
            notes.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.total_cmp(&b.pitch)));
            notes
        };
        let is_changed = |notes: &Vec<Note>| sorted(notes) != sorted(&written);
        assert!(loops.iter().any(is_changed), "{name}");
    }
}
