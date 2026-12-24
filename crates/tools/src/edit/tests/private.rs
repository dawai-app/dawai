//! Private tries: what one agent builds and nobody else sees until it applies it.
use super::*;
use crate::undo::undo;

fn voice() -> Json {
    json!([{"add": "node", "is": "notes", "name": "Upper", "to": "bass", "inside": [{"is": "saw"}]}])
}

impl Pretend {
    /// Whatever is done in a try, the song, what waits and the log are as they were.
    #[track_caller]
    fn privately(&mut self, tool: Tool, fields: Json) -> Result<String, String> {
        let like = |desk: &Pretend| {
            let stage = &desk.song.made.stage;
            let log: Vec<u64> = stage.song().since(0).map(|change| change.number).collect();
            (stage.song().records().clone(), stage.sound().clone(), log)
        };
        let before = like(self);
        let said = self.call(tool, fields);
        assert!(like(self) == before, "{said:?}");
        said
    }

    #[track_caller]
    fn tries(&mut self, name: &str, steps: Json) -> String {
        self.privately(edit, json!({"try": name, "steps": steps}))
            .unwrap()
    }

    fn has(&self, name: &str) -> bool {
        let records = self.song.made.song().records();
        records.iter().any(|(id, _)| records.name(id) == Some(name))
    }
}

#[test]
fn a_try_is_built_over_several_calls_and_goes_in_as_one_change() {
    let mut desk = desk();
    let said = desk.tries("Swirl", voice());
    let first = "In your try \"Swirl\", which nobody else sees or hears.\n\
        To put it in the song: edit {\"apply\":\"Swirl\",\"me\":\"Juniper\"}\n";
    assert!(said.starts_with(first), "{said}");
    assert!(said.contains("Added Bass/Upper"), "{said}");
    // The next one is about what the first made.
    let said = desk.tries("swirl", json!([{"set": {"bass/upper.release": "200 ms"}}]));
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], "In your try \"Swirl\", now 2 edits.");
    assert_eq!(lines[1], "Bass/Upper.release is 200 ms. It was 20 ms");
    let outline = desk.privately(look, json!({})).unwrap();
    assert!(
        outline.contains("\n\nYour tries: Swirl (2 edits)\n"),
        "{outline}"
    );
    assert!(!outline.contains("Upper"), "{outline}");

    let before = desk.song.made.song().records().clone();
    let count = desk.song.made.song().since(0).count();
    let said = desk.call(edit, json!({"apply": "swirl"})).unwrap();
    assert!(said.starts_with('#'), "{said}");
    let gone = "\nYour try \"Swirl\" is in the song, and gone as a try.";
    assert!(said.contains(gone), "{said}");
    assert!(desk.has("Upper"));
    let song = desk.song.made.song();
    assert_eq!(song.since(0).count(), count + 1);
    // Nothing was said of it, so the log has what it's called.
    let last = song.since(0).next_back().unwrap();
    assert_eq!(last.by.title.as_deref(), Some("Swirl"));
    desk.call(undo, json!({})).unwrap();
    assert!(before == *desk.song.made.song().records());
    let no = desk.call(edit, json!({"apply": "swirl"})).unwrap_err();
    assert_eq!(
        no,
        "You have no try called \"swirl\". `try` in `edit` makes one."
    );
}

#[test]
fn undo_takes_back_the_last_edit_of_a_try_and_drop_all_of_it() {
    let mut desk = desk();
    desk.tries("a", voice());
    desk.tries("a", json!([{"set": {"bass.level": "-6 dB"}}]));
    let said = desk.privately(undo, json!({"try": "a"})).unwrap();
    assert_eq!(
        said,
        "Took back edit 2 of your try \"a\". It has 1 edit now."
    );
    let gone = "Your try \"a\" is gone. The song is as it was.";
    assert_eq!(desk.privately(undo, json!({"try": "a"})).unwrap(), gone);
    desk.tries("a", voice());
    assert_eq!(desk.privately(edit, json!({"drop": "a"})).unwrap(), gone);
    let outline = desk.privately(look, json!({})).unwrap();
    assert!(!outline.contains("Your tries"), "{outline}");
}

#[test]
fn two_agents_can_use_the_same_name() {
    let mut desk = desk();
    desk.tries("a", voice());
    let fields = json!({"try": "a", "steps": [{"set": {"pads.level": "-6 dB"}}]});
    let said = desk.call_as("Fern", edit, fields).unwrap();
    assert!(said.contains("which nobody else sees or hears"), "{said}");
    desk.call(edit, json!({"apply": "a"})).unwrap();
    assert!(desk.has("Upper"));
    assert!(desk.look("pads").contains("level 0 dB"));
    let said = desk.call_as("Fern", undo, json!({"try": "a"})).unwrap();
    assert!(said.contains("is gone"), "{said}");
}

#[test]
fn what_no_longer_fits_is_left_out_and_said_and_nothing_is_applied() {
    let mut desk = desk();
    desk.tries("a", json!([{"set": {"pads.level": "-6 dB"}}]));
    desk.tries("a", voice());
    desk.tries("a", json!([{"set": {"bass/upper.release": "200 ms"}}]));
    let bass = desk.song.bass;
    desk.song.made.edit(vec![Step::Remove(bass)], "Robin");
    let number = desk.song.made.song().since(0).next_back().unwrap().number;

    let said = desk.tries("a", json!([{"set": {"pads.pan": 10}}]));
    let line = format!(
        "Edits 2 and 3 of your try \"a\" are left out. Edit 2 doesn't fit the song any more: Robin took Bass away in \
         #{number}. Edit 3 needs what edit 2 makes."
    );
    assert_eq!(said.lines().nth(1), Some(&*line), "{said}");
    let no = desk.privately(edit, json!({"apply": "a"})).unwrap_err();
    let says = format!(
        "Edit 2 of your try \"a\" doesn't fit the song any more: Robin took Bass away in #{number}. Edit 3 needs what \
         edit 2 makes. Your try is kept. {{\"me\":\"Juniper\",\"try\":\"a\"}} in undo takes back its last edit, and \
         \"drop\" in edit throws all of it away."
    );
    assert_eq!(no, says);
    for _ in 0..3 {
        desk.privately(undo, json!({"try": "a"})).unwrap();
    }
    desk.call(edit, json!({"apply": "a"})).unwrap();
    assert!(!desk.has("Bass"));
}

/// What a try says is about the song with the try in it, so the agent hasn't seen what others did.
#[test]
fn applying_over_someone_elses_work_is_refused_once() {
    let mut desk = desk();
    let filter = desk.song.filter;
    desk.song.made.set(filter, "set.cutoff", 700.0, "Fern");
    desk.tries("a", json!([{"set": {"bass/filter.cutoff": "400 Hz"}}]));
    let no = desk.privately(edit, json!({"apply": "a"})).unwrap_err();
    assert!(no.contains("you hadn't seen it yet"), "{no}");
    let ends = "Fit your try to that. Applying it as it is replaces Fern's work. Your try is kept.";
    assert!(no.ends_with(ends), "{no}");
    desk.call(edit, json!({"apply": "a"})).unwrap();
    let records = desk.song.made.song().records();
    assert_eq!(records.value(filter, "set.cutoff"), Some(400.0.into()));
}

#[test]
fn an_edit_that_doesnt_go_with_the_rest_is_refused_when_its_added() {
    let mut desk = desk();
    let clip = |name: &str| json!([{"add": "clip", "to": "pads", "name": name, "at": "17|1", "for": "4 bars", "notes": "1|1 C4 1"}]);
    desk.tries("a", clip("One"));
    let fields = json!({"try": "a", "steps": clip("Two")});
    let no = desk.privately(edit, fields).unwrap_err();
    let starts = "This doesn't go together with the rest of your try \"a\": There's no room, because of Pads/One";
    assert!(no.starts_with(starts), "{no}");
    assert!(no.ends_with("Your try \"a\" is as it was."), "{no}");
    let said = desk.tries("a", json!([{"set": {"pads/one.at": "21|1"}}]));
    assert!(
        said.starts_with("In your try \"a\", now 2 edits."),
        "{said}"
    );
}

#[test]
fn what_a_try_cant_do_is_refused_with_what_to_do() {
    let mut desk = desk();
    let kick = json!([{"add": "sample", "name": "Chop", "render": ["bass"], "bars": "1-2"}]);
    let level = json!([{"set": {"bass.level": "-6 dB"}}]);
    for (fields, says) in [
        (
            json!({"try": "a", "steps": kick}),
            "Step 1 records a sound, and a try can't do that yet. Do that step in the song first, without \"try\", and \
             then use the sample in your try. Nothing was changed.",
        ),
        (
            json!({"try": "a", "steps": level, "when": "now"}),
            "Nothing in a try lands, so it has no \"when\". Leave it out, and give it with \"apply\". Nothing was changed.",
        ),
        (
            json!({"apply": "a", "steps": level}),
            "That's more than one thing at once. Give \"steps\" with \"try\", or \"apply\" alone. Nothing was changed.",
        ),
        (
            json!({"try": " ", "steps": level}),
            "A try can't be called \"\". Give it a name of a word or two, 40 characters at most. Nothing was changed.",
        ),
        (
            json!({"drop": "a"}),
            "You have no try called \"a\". `try` in `edit` makes one.",
        ),
    ] {
        assert_eq!(desk.privately(edit, fields).unwrap_err(), says);
    }
    let same = desk.tries("a", json!([{"set": {"bass.level": "0 dB"}}]));
    assert_eq!(
        same,
        "It was all like that already, so this isn't in your try \"a\"."
    );
    for n in 0..8 {
        desk.tries(&format!("t{n}"), level.clone());
    }
    let no = desk.privately(edit, json!({"try": "more", "steps": level}));
    assert_eq!(
        no.unwrap_err(),
        "You have 8 tries, the most there can be. Apply or drop one. Nothing was changed."
    );
}
