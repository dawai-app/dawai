use super::step::{WORDS, with_article};
use super::*;
use crate::look::look;
use crate::names::Names;
use crate::test_song::{Made, Small, by, quarters, ready, small, who};
use crate::{Dawai, Playback, Seen, Someone};
use serde_json::{Map, json};
use song::{Kind, Part, Value, Who};
use stage::{Ask, Asked, Stage, When};
use time::Ticks;

mod about;
mod bars;
mod copy;
mod double;
mod end;
mod feeds_back;
mod files;
mod grid;
mod held;
mod listens;
mod marks;
mod move_clip;
mod node;
mod racks;
mod saved;
mod sections;
mod shape;
mod taken_out;
mod tempo;

/// Robin made the song, `me` is an agent called Juniper that has looked at it, and Fern is another.
struct Pretend {
    song: Small,
    seen: Option<Seen>,
    tries: crate::Tries,
    /// Without one no file can come in.
    reads: Option<files::Reads>,
    racks: crate::SavedRacks,
    /// The numbers of those that were asked for.
    brought: Vec<u64>,
}

impl Dawai for Pretend {
    fn stage(&self) -> &Stage {
        &self.song.made.stage
    }

    fn playback(&self) -> Playback {
        Playback {
            is_playing: self.stage().is_playing(),
            at: self.stage().now().song,
        }
    }

    fn people(&self) -> Vec<Someone> {
        let is = |id: &str| Someone {
            who: who(id),
            name: id.into(),
            before: vec![],
            is_person: id == "Robin",
        };
        vec![is("Robin"), is("Fern")]
    }

    fn joins(&mut self, _: &Who, _: &str) {}

    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.song.made.stage.make_steps(make)
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.song.made.stage.edit(steps, ask)
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.song.made.stage.undo(number, ask)
    }

    fn is_loaded(&self, _: song::Id) -> bool {
        true
    }

    fn recording(&self, _: &str) -> Result<crate::Recording, crate::NotHere> {
        Err(crate::NotHere::Missing)
    }

    /// At once, so it's there when the edit looks for it.
    fn works(&mut self, job: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        job();
        Ok(())
    }

    fn importer(&mut self) -> Option<Box<dyn crate::Importer>> {
        Some(Box::new(self.reads.clone()?))
    }

    fn saved_racks(&self) -> crate::SavedRacks {
        self.racks.clone()
    }

    fn brings_rack(
        &mut self,
        number: u64,
        instead: Option<crate::InPlaceOf>,
    ) -> Result<crate::BringsRack, Refusal> {
        self.brought.push(number);
        saved::brings(&self.racks, number, instead)
    }

    fn render(
        &mut self,
        _: song::Records,
        _: crate::ToHear,
        _: crate::Listens,
    ) -> Result<(), String> {
        Err("nothing is rendered here".into())
    }

    fn take_seen(&mut self, _: &Who) -> Option<Seen> {
        self.seen.take()
    }

    fn keep_seen(&mut self, _: &Who, seen: Seen) {
        self.seen = Some(seen);
    }

    fn take_tries(&mut self, _: &Who) -> crate::Tries {
        std::mem::take(&mut self.tries)
    }

    fn keep_tries(&mut self, _: &Who, tries: crate::Tries) {
        self.tries = tries;
    }
}

fn desk() -> Pretend {
    let song = small();
    let seen = Some(Seen::from_now(song.made.song()));
    Pretend {
        song,
        seen,
        tries: crate::Tries::default(),
        reads: None,
        racks: crate::SavedRacks::Nowhere,
        brought: vec![],
    }
}

/// A song with nothing in it but the final mix.
fn empty() -> Pretend {
    let mut desk = desk();
    let records = desk.song.made.song().records();
    let all = [Kind::Track, Kind::Row].map(|kind| records.of(kind).map(|(id, _)| id).collect());
    let all = all.into_iter().flat_map(|all: Vec<Id>| all);
    let all = all.filter(|id| *id != Id::MAIN).map(Step::Remove).collect();
    desk.song.made.edit(all, "Robin");
    desk.seen = Some(Seen::from_now(desk.song.made.song()));
    desk
}

/// Without the ids in brackets.
fn no_ids(text: &str) -> String {
    let mut parts = text.split(" (");
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |all, part| match part.split_once(')') {
        Some((id, rest)) if id.parse::<Id>().is_ok() => all + rest,
        _ => all + " (" + part,
    })
}

type Tool = fn(&mut Call) -> Result<String, Refusal>;

impl Pretend {
    fn call(&mut self, tool: Tool, fields: Json) -> Result<String, String> {
        let fields: Map<String, Json> = fields.as_object().unwrap().clone();
        let mut call = Call {
            by: &who("me"),
            name: "Juniper",
            is_new: true,
            fields: &fields,
            here: &[],
            dawai: self,
        };
        tool(&mut call).map_err(|no| no.to_string())
    }

    /// The reply without its first line, which says when it's heard.
    fn does(&mut self, steps: Json) -> String {
        let reply = self.call(edit, json!({"steps": steps})).unwrap();
        let (first, rest) = reply.split_once('\n').unwrap_or((&reply, ""));
        assert!(
            first.starts_with('#') || first.contains("already"),
            "{first}"
        );
        assert!(!reply.contains('\u{a0}'), "{reply}");
        rest.into()
    }

    fn refuses(&mut self, steps: Json) -> String {
        let before = self.song.made.song().records().clone();
        let no = self.call(edit, json!({"steps": steps})).unwrap_err();
        assert!(no.ends_with(". Nothing was changed."), "{no}");
        assert!(!no.contains('\u{a0}'), "{no}");
        assert!(before == *self.song.made.song().records(), "{no}");
        no
    }

    fn look(&mut self, at: &str) -> String {
        self.call(look, json!({"at": [at]})).unwrap()
    }

    fn notes(&mut self, clip: &str) -> Vec<String> {
        let text = self.look(clip);
        text.lines().skip(1).map(str::to_string).collect()
    }
}

#[test]
fn a_setting_is_set_and_the_reply_says_what_it_was() {
    let mut desk = desk();
    let says = desk.does(json!([{"set": {"bass/filter.cutoff": "400 Hz"}}]));
    let line = "Bass/Filter.cutoff is 400 Hz. It was 1000 Hz. Energy moves it, +12 st at full";
    assert_eq!(says, line);
    let says = desk.does(json!([{"set": {"bass.level": -6, "bass.mute": true, "energy": "35 %"}}]));
    for line in [
        "Bass.level is -6 dB. It was 0 dB",
        "Bass.mute is on. It was off",
        "Energy is 35 %. It was 0 %",
    ] {
        assert!(says.lines().any(|one| one == line), "{line}: {says}");
    }
    let same = desk.does(json!([{"set": {"bass.level": "-6 dB"}}]));
    assert_eq!(same, "Bass.level was -6 dB already");
}

#[test]
fn what_is_not_a_node_can_be_set_too() {
    let mut desk = desk();
    for (name, to, says) in [
        (
            "song.tempo",
            json!(124),
            "song.tempo is 124 bpm. It was 120 bpm",
        ),
        (
            "song.key",
            json!("f minor"),
            "song.key is F minor. It was none",
        ),
        (
            "song.key",
            json!("none"),
            "song.key is none. It was F minor",
        ),
        (
            "song.aim",
            json!("-9 LUFS"),
            "song.aim is -9 LUFS. It was none",
        ),
        ("song.end", json!("65|1"), "song.end is 65|1. It was none"),
        ("song.end", json!("73|3"), "song.end is 73|3. It was 65|1"),
        ("song.end", json!("none"), "song.end is none. It was 73|3"),
        (
            "bass/answer.for",
            json!("400 bars"),
            "Bass/Answer.for is 400 bars. It was 8 bars",
        ),
        (
            "bass/answer.loop",
            json!("2 bars"),
            "Bass/Answer.loop is 2 bars. It was 4 bars",
        ),
        (
            "bass/answer.at",
            json!("3|1"),
            "Bass/Answer.at is 3|1. It was 1|1",
        ),
        (
            "bass/filter.on",
            json!("off"),
            "Bass/Filter.on is off. It was on",
        ),
        (
            "song.signature",
            json!("7/8"),
            "song.signature is 7/8. It was 4/4",
        ),
    ] {
        let reply = desk.does(json!([{"set": {name: to}}]));
        // A signature also names what it takes off the bar lines.
        let off = match name {
            "song.signature" => {
                "\nA clip and a section don't begin on a bar line any more: Bass@3|3 and Verse at 5|5"
            }
            _ => "",
        };
        assert_eq!(reply, format!("{says}{off}"));
    }
    let says = desk.does(json!([{"set": {"bass/answer.name": "Hook"}}]));
    let id = desk.song.answer;
    assert_eq!(says, format!("Answer is called Hook now ({id})"));
}

#[test]
fn notes_are_replaced_added_and_taken_out() {
    let mut desk = desk();
    let kept = desk.song.made.song().records();
    let kept = kept.naming_of(desk.song.answer, Kind::Note).next().unwrap();
    let says = desk.does(
        json!([{"notes": "bass/answer", "are": "1|1 C2 .5 v96\n1|3.5 Ab2 1 v96\n4|1 Eb2 1/3"}]),
    );
    let line = "Bass/Answer: 3 notes → 3, with 1 added, 1 taken out and 1 changed";
    assert_eq!(says, line);
    // The same start and pitch is the same note.
    assert!(desk.song.made.song().records().get(kept).is_some());
    let notes = desk.notes("bass/answer");
    assert_eq!(notes[..2], ["1|1 C2 .5 v96", "1|3.5 G#2 1 v96"]);
    assert!(notes[2].starts_with("4|1 D#2 "), "{notes:?}");

    desk.does(json!([{"notes": "bass/answer", "also": "2|1 G2 1 v50"}]));
    desk.does(json!([{"notes": "bass/answer", "without": "1|3.5 Ab2\n4|1 D#2"}]));
    assert_eq!(desk.notes("bass/answer"), ["1|1 C2 .5 v96", "2|1 G2 1 v50"]);
    // Only in those bars.
    desk.does(json!([{"notes": "bass/answer", "bars": "2-3", "are": "3|1 C3 1"}]));
    assert_eq!(desk.notes("bass/answer"), ["1|1 C2 .5 v96", "3|1 C3 1 v96"]);
    let says = desk.does(json!([{"notes": "bass/answer", "are": "1|1 C2 .5\n3|1 C3 1"}]));
    assert_eq!(says, "Bass/Answer had just those notes already");
    let says = desk.does(json!([{"notes": "bass/answer", "are": ""}]));
    assert_eq!(says, "Bass/Answer: 2 notes → 0, with 2 taken out");
}

#[test]
fn a_new_clip_can_be_used_by_its_name_in_a_later_step() {
    let mut desk = desk();
    let says = desk.does(json!([
        {"add": "clip", "to": "pads", "name": "Swell", "at": "17|1", "loop": "4 bars", "for": "16 bars",
         "notes": "1|1 C4 4\n1|1 E4 4"},
        {"notes": "pads/swell", "also": "3|1 G4 4"},
        {"set": {"pads/swell.for": "8 bars"}},
    ]));
    let lines: Vec<&str> = says.lines().collect();
    assert!(
        lines[0].starts_with("Added Pads/Swell (c")
            && lines[0]
                .ends_with(") at 17|1, for 8 bars. It goes round every 4 bars, and has 3 notes"),
        "{says}"
    );
    let more = [
        "Pads/Swell: 2 notes → 3, with 1 added",
        "Pads/Swell.for is 8 bars. It was 16 bars",
    ];
    assert_eq!(lines[1..], more);
    // It's one change, so one undo.
    let song = desk.song.made.song();
    let last = song.since(0).next_back().unwrap();
    assert_eq!(last.by.who, who("me"));
    let clip = desk.look("pads/swell");
    assert!(clip.contains("3|1 G4 4 v96"), "{clip}");
}

/// The first song an agent would jam in: it has nothing yet.
#[test]
fn a_row_with_a_clip_for_each_track_is_one_edit() {
    let mut desk = empty();
    let says = desk.does(json!([
        {"add": "row"},
        {"add": "row", "name": "Verse"},
        {"add": "track", "name": "Low"},
        {"add": "node", "is": "notes", "to": "low", "inside": [{"is": "saw"}]},
        {"add": "track", "name": "High"},
        {"add": "node", "is": "notes", "to": "high", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "low", "name": "Round", "row": "Scene 1", "loop": "4 bars", "notes": "1|1 C2 1\n4|4 G1 1"},
        {"add": "clip", "to": "high", "name": "Seven", "row": "scene 1", "loop": "2 bars", "signature": "7/8",
         "notes": "2|1 C5 .5"},
        {"set": {"low/round.loop": "2 bars"}},
    ]));
    let says = no_ids(&says);
    let unheard = "It isn't heard until it's launched";
    for line in [
        "Added the row Scene 1".into(),
        "Added the row Verse".into(),
        format!(
            "Added High/Seven in Scene 1. It goes round every 2 bars, and has 1 note. It counts in 7/8. {unheard}"
        ),
    ] {
        assert!(says.lines().any(|one| one == line), "{line}\n\n{says}");
    }
    assert_eq!(says.matches("isn't heard").count(), 2, "{says}");
    let song = desk.song.made.song();
    let clip = |name: &str| {
        let mut all = song.records().of(Kind::Clip).map(|(id, _)| id);
        all.find(|id| song.records().name(*id) == Some(name))
            .unwrap()
    };
    let time = |id, field| {
        song.records()
            .value(id, field)
            .and_then(|value| value.time())
    };
    // Bars of 7/8 are 3.5 quarter notes, for its loop and for its notes.
    let seven = clip("Seven");
    assert_eq!(time(seven, "loop"), Some(Ticks::from_quarters(7.0)));
    let note = song.records().naming_of(seven, Kind::Note).next().unwrap();
    assert_eq!(time(note, "at"), Some(Ticks::from_quarters(3.5)));
    let row = |id| song.records().value(id, "row");
    assert_eq!(row(seven), row(clip("Round")));
    // One undo takes back all of it.
    let last = song.since(0).next_back().unwrap().number;
    desk.song
        .made
        .stage
        .undo(last, Ask::agent(by("me")))
        .unwrap();
    let records = desk.song.made.song().records();
    assert_eq!(
        records.of(Kind::Row).count() + records.of(Kind::Clip).count(),
        0
    );
}

/// In First song a section, a row and the final mix are called Main.
#[test]
fn a_rows_name_means_the_row_where_only_a_row_is_asked_for() {
    let mut desk = desk();
    let records = desk.song.made.song().records();
    let row = records.of(Kind::Row).next().unwrap().0;
    desk.song
        .made
        .edit(vec![Step::set(row, "name", "Main")], "Robin");
    let clip = |to: &str, row: &str| json!([{"add": "clip", "to": to, "name": "Round", "row": row, "loop": "1 bar"}]);
    let no = desk.refuses(clip("pads", "Verse"));
    assert!(no.contains("Or use one there is: Main. "), "{no}");
    let no = desk.refuses(clip("bass", "Main"));
    assert!(no.contains("already has a clip in Main: "), "{no}");
    let says = no_ids(&desk.does(clip("pads", "main")));
    assert!(
        says.contains("Added Pads/Round in Main. It goes round every bar, and"),
        "{says}"
    );
}

#[test]
fn a_clip_goes_in_the_first_row_where_its_track_has_none() {
    let mut desk = empty();
    let in_any = |to: &str, name: &str| json!({"add": "clip", "to": to, "name": name, "row": true, "loop": "1 bar"});
    let says = desk.does(json!([
        {"add": "track", "name": "Low"},
        {"add": "node", "is": "notes", "to": "low", "inside": [{"is": "saw"}]},
        {"add": "track", "name": "High"},
        {"add": "node", "is": "notes", "to": "high", "inside": [{"is": "saw"}]},
        in_any("low", "A"),
        in_any("high", "B"),
        in_any("low", "C"),
    ]));
    let says = no_ids(&says);
    for line in [
        "Low/A in Scene 1, which is new. It",
        "High/B in Scene 1. It",
        "Low/C in Scene 2, which is new. It",
    ] {
        assert!(says.contains(line), "{line}\n\n{says}");
    }
    let says = no_ids(&desk.does(json!([in_any("high", "D"), {"remove": "Scene 1"}])));
    assert!(says.contains("High/D in Scene 2. It"), "{says}");
    assert!(
        says.ends_with("Removed Scene 1, and with it 2 clips"),
        "{says}"
    );
}

#[test]
fn a_clip_that_has_no_place_in_the_grid_is_refused() {
    let mut desk = desk();
    let clip = |more: Json| {
        let mut step = json!({"add": "clip", "to": "bass", "row": "Row 1", "loop": "1 bar"});
        for (name, value) in more.as_object().unwrap() {
            step[name] = value.clone();
        }
        step
    };
    let idea = desk.song.idea;
    for (step, says) in [
        (clip(json!({"at": "17|1"})), "A clip is either on the timeline or in the grid. Use \"at\" and \"for\", or only \"row\"".to_string()),
        (clip(json!({"for": "4 bars"})), "A clip is either on the timeline or in the grid. ".into()),
        (clip(json!({"row": null})), "A new clip needs a place. Use \"at\": \"17|1\" for the timeline, or \"row\": \"Scene 1\" for the grid".into()),
        (clip(json!({"row": true, "loop": null})), "A clip in the grid needs \"loop\", such as \"4 bars\". ".into()),
        (clip(json!({"row": 1})), "\"row\" takes the name of a row, or true. ".into()),
        (
            clip(json!({"row": "Verze"})),
            "There's no row \"Verze\". Add it first, in the same edit: {\"add\":\"row\",\"name\":\"Verze\"}. Or use one there is: Row 1. ".into(),
        ),
        (clip(json!({"row": "pads"})), "Pads is a track, and \"row\" takes a row of the grid. ".into()),
        (clip(json!({"row": "energy"})), "Energy is a macro, and \"row\"".into()),
        (
            clip(json!({})),
            format!("Bass already has a clip in Row 1: Bass/Idea ({idea}). Use another scene, or \"row\": true for the first one that's free"),
        ),
        (clip(json!({"row": true, "signature": "7/5"})), "\"7/5\" isn't a signature. ".into()),
        (
            json!({"add": "clip", "to": "bass", "at": "17|1", "for": "1 bar", "signature": "7/8"}),
            "A clip on the timeline counts in the song's signature. Leave \"signature\" out".into(),
        ),
        (json!({"add": "row", "name": "Pads"}), "There's already a track called Pads".into()),
        (json!({"add": "row", "at": "1|1"}), "An \"add\" step has no \"at\". ".into()),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.starts_with(&says), "{says}\n{no}");
    }
}

#[test]
fn a_clip_goes_away_and_another_takes_its_place() {
    let mut desk = desk();
    let id = desk.song.answer;
    let says = desk.does(json!([
        {"remove": "bass/answer"},
        {"add": "clip", "to": "bass", "name": "Answer", "at": "1|1", "for": "2 bars"},
    ]));
    let line = format!("Removed Bass/Answer ({id}), and with it 3 notes\nAdded Bass/Answer (");
    assert!(says.starts_with(&line), "{says}");
    assert!(
        says.ends_with("It goes round every 2 bars, and has 0 notes"),
        "{says}"
    );
}

#[test]
fn what_someone_else_changed_is_refused_until_it_has_been_seen() {
    let mut desk = desk();
    let filter = desk.song.filter;
    let number = desk.song.made.set(filter, "set.cutoff", 400.0, "Fern");
    let steps = json!([{"set": {"bass/filter.cutoff": "2000 Hz"}}]);
    let no = desk.refuses(steps.clone());
    for part in [
        "Someone else changed this, and you hadn't seen it yet:\n",
        &format!("\n  #{number} Fern: "),
        "\nHow it is now:\nBass/Filter.cutoff is 400 Hz before anything moves it",
        "Fit your edit to that and send it again. Sending the same edit again replaces Fern's work. Nothing",
    ] {
        assert!(no.contains(part), "{part}: {no}");
    }
    // Everything needed to go on is in the refusal, so the same again goes through.
    let says = desk.does(steps);
    assert!(says.contains("is 2000 Hz. It was 400 Hz"), "{says}");
}

/// It has to fit its edit to theirs, so it's told which notes they changed, as `look` does.
#[test]
fn the_refusal_says_which_notes_someone_else_changed() {
    let mut desk = desk();
    let notes = desk.song.made.song().records().of(Kind::Note);
    let lowest: Vec<_> = notes
        .filter(|(_, note)| note.get("pitch") == Some(&36i64.into()))
        .map(|(id, _)| id)
        .collect();
    // The first is the one in "Answer".
    let note = *lowest.iter().min().unwrap();
    desk.song.made.set(note, "vel", 50i64, "Fern");
    let no = desk.refuses(json!([{"remove": "bass/answer"}]));
    let says = "\n    Notes in Bass/Answer, by its own bars: 1|1 C2 .5 v96 → 1|1 C2 .5 v50\nHow it is now:\n";
    assert!(no.contains(says), "{no}");
}

/// Names and bars are kept from step to step for as long as they stay the same.
#[test]
fn a_step_finds_names_and_bars_as_the_step_before_it_left_them() {
    let mut desk = desk();
    let says = desk.does(json!([
        {"set": {"bass/filter.cutoff": "500 Hz"}},
        {"set": {"bass.name": "Low"}},
        {"set": {"low/filter.cutoff": "600 Hz"}},
        {"add": "clip", "to": "low", "name": "First", "at": "101|1", "for": "1 bar"},
        {"set": {"low/first.name": "Second", "song.signature": "3/4"}},
        {"set": {"low/second.at": "201|1"}}
    ]));
    assert!(says.contains("Low/Filter.cutoff is 600 Hz"), "{says}");
    let records = desk.song.made.song().records();
    let mut clips = records.of(Kind::Clip);
    let second = clips.find(|(id, _)| records.name(*id) == Some("Second"));
    // 200 bars of three beats.
    assert_eq!(second.unwrap().1.get("at"), Some(&quarters(600.0)));
}

#[test]
fn two_agents_on_different_things_are_not_in_each_others_way() {
    let mut desk = desk();
    let (filter, answer) = (desk.song.filter, desk.song.answer);
    desk.song.made.set(filter, "set.kind", "High", "Fern");
    desk.does(json!([{"set": {"bass/filter.cutoff": "2000 Hz"}}]));
    // Another note of the same clip, and one that stays as it is.
    desk.song.made.note(answer, 4.0, 60);
    desk.does(json!([{"notes": "bass/answer", "also": "4|1 C2 1"}]));
    desk.does(json!([{"notes": "bass/answer", "bars": "3", "are": "3|1 C2 1"}]));
    // But writing the whole clip would take away what was added.
    let whole = json!([{"notes": "bass/answer", "are": "1|1 C2 1"}]);
    let no = desk.refuses(whole.clone());
    assert!(no.contains("\n2|1 C4 .5 v96\n"), "{no}");
    assert!(no.contains("replaces Robin's work"), "{no}");
    desk.does(whole);
}

#[test]
fn one_field_of_a_note_is_not_the_other() {
    let mut desk = desk();
    let song = desk.song.made.song().records();
    let note = song.naming_of(desk.song.answer, Kind::Note).next().unwrap();
    desk.song.made.set(note, "vel", 50i64, "Fern");
    // Its length, with the velocity that Fern gave it.
    desk.does(json!([{"notes": "bass/answer", "also": "1|1 C2 2 v50"}]));
    desk.song.made.set(note, "vel", 60i64, "Fern");
    desk.refuses(json!([{"notes": "bass/answer", "also": "1|1 C2 2 v70"}]));
}

#[test]
fn removing_a_clip_counts_everything_in_it() {
    let mut desk = desk();
    let answer = desk.song.answer;
    desk.song.made.note(answer, 4.0, 60);
    let steps = json!([{"remove": "bass/answer"}]);
    let no = desk.refuses(steps.clone());
    assert!(
        no.contains("Bass/Answer (") && no.contains("2|1 C4"),
        "{no}"
    );
    desk.does(steps);
}

#[test]
fn a_long_list_of_changes_can_be_got_past_in_the_end() {
    let mut desk = desk();
    let answer = desk.song.answer;
    // More notes than a refusal can show, each a change of its own.
    for n in 0..600 {
        let at = f64::from(n) / 40.0;
        desk.song.made.note(answer, at, 60 + i64::from(n % 12));
    }
    let steps = json!([{"remove": "bass/answer"}]);
    let mut refused = 0;
    while let Err(no) = desk.call(edit, json!({"steps": steps.clone()})) {
        assert!(no.chars().count() < 8_000, "{}", no.len());
        refused += 1;
        assert!(refused < 70, "it never goes through");
    }
    // Each time only what was listed or shown counts as seen: ten changes, and the notes that fit.
    assert!(refused > 10, "{refused}");
    assert!(desk.song.made.song().records().get(answer).is_none());
}

#[test]
fn a_refusal_says_what_to_do_instead() {
    let mut desk = desk();
    let there_is = "An edit can set, write notes, use a note tool, draw a curve, connect, disconnect, swap, add or remove a track, a node, a macro, a clip, a row, a section, a tempo, a signature, a sample or a player, add a saved rack, double a clip's loop, group or ungroup devices as a rack, copy a clip, bars, a track, a node or a rack, move a clip, a node or a rack, clear bars, add bars or take them out, and keep what was heard. Nothing was changed.";
    for (step, says) in [
        (json!({"add": "cable"}), format!("dawai can't add a cable yet. {there_is}")),
        (
            json!({"remove": "tempo@1"}),
            "The song always has a tempo at its start. Set it instead: {\"set\": {\"song.tempo\": 120}}. \
             Nothing was changed.".into(),
        ),
        (
            json!({"keep": "bass", "at": "17|1"}),
            "\"bass\" doesn't say which bars. Use {\"keep\": \"last 8 bars\"}, or {\"keep\": \"bars 17-24\", \"at\": \"33|1\"}. \
             Nothing was changed.".into(),
        ),
        (
            json!({"keep": "last 8 bars"}),
            "Not one whole bar has been heard yet. Send {\"play\": true} with `cue`, and try again after a bar or more. \
             Nothing was changed.".into(),
        ),
        (json!({}), format!("This step is empty. {there_is}")),
        (
            json!({"set": {"bass/filter.cutoff": "30000 Hz"}}),
            "\"30000 Hz\" can't be Bass/Filter.cutoff. It can be from 20 Hz to 20000 Hz. Nothing was changed.".into(),
        ),
        (
            json!({"set": {"bass/filter.freq": 1}}),
            "Bass/Filter has no \"freq\". It has kind, cutoff, name, on, x, y. Nothing was changed.".into(),
        ),
        (
            json!({"add": "clip", "to": "bass", "at": "2|1", "for": "1 bar"}),
            format!(
                "Bass/Answer ({}) is in the way: it goes from 1|1 to 9|1. Choose another place or a shorter \"for\", \
                 or remove that clip first, or say \"over\": true to put it there and cut what's in the way. Nothing was changed.",
                desk.song.answer
            ),
        ),
        (
            json!({"notes": "bass/answer", "without": "2|1 C4"}),
            "There's no note \"2|1 C4\" in Bass/Answer. Leave it out. {\"at\": [\"Bass/Answer\"]} in `look` shows its \
             notes. Nothing was changed.".into(),
        ),
        (
            json!({"notes": "bass/answer", "bars": "1-2", "are": "3|1 C4 1"}),
            "\"3|1 C4 1\" isn't in bars 1-2. Bars count from the clip's start. Change `bars`, or leave it out for the \
             whole clip. Nothing was changed.".into(),
        ),
    ] {
        assert_eq!(desk.refuses(json!([step])), says);
    }
    for step in [
        json!({"set": {"bass": 1}}),
        json!({"set": {"bass/answer.in": "pads"}}),
        json!({"set": {"bass/answer.for": "0 bars"}}),
        json!({"set": {"bass.level": [1]}}),
        json!({"set": {}}),
        json!({"notes": "bass", "are": "1|1 C2 1"}),
        json!({"notes": "bass/answer"}),
        json!({"notes": "bass/answer", "are": "1|1 C2 1", "also": "1|2 C2 1"}),
        json!({"notes": "bass/answer", "are": "1|1 C2 1\n1|1 C2 2"}),
        json!({"notes": "bass/answer", "are": "kick |x...|x...|"}),
        json!({"add": "clip", "to": "bass", "at": "17|1"}),
        json!({"add": "clip", "to": "bass", "at": "17|1", "for": "1 bar", "sound": "x"}),
    ] {
        desk.refuses(json!([step]));
    }
    // The step that's wrong is named, and none of them happens.
    let no = desk.refuses(json!([{"set": {"bass.level": -3}}, {"set": {"bass.level": 99}}]));
    assert!(
        no.starts_with("Step 2: \"99\" can't be Bass.level."),
        "{no}"
    );
    // What only the song itself finds.
    let no = desk.refuses(json!([{"set": {"bass.level": -3}}, {"set": {"song.key": "H major"}}]));
    assert!(no.starts_with("Step 2: "), "{no}");
}

#[test]
fn a_name_that_would_be_unclear_is_refused() {
    let mut desk = desk();
    for name in ["none", "Main", "n12", "a/b", "Pads", "energy", " "] {
        desk.refuses(json!([{"set": {"bass.name": name}}]));
    }
    desk.refuses(json!([{"set": {"bass/answer.name": "idea"}}]));
    desk.refuses(json!([{"set": {"bass/filter.name": "Voice"}}]));
    // The name it has is no clash, and neither is one on another track.
    desk.does(json!([{"set": {"bass.name": "BASS", "bass/answer.name": "Reverb"}}]));
    // Nor is a node's name for a clip, and the reply says that they share it.
    let says = desk.does(json!([{"set": {"bass/reverb.name": "Filter"}}]));
    assert!(says.contains("has a node Filter too"), "{says}");
}

/// The jam on #102: one long clip that's changed while it goes round.
#[test]
fn a_jam_on_four_bars() {
    let mut desk = desk();
    desk.does(json!([
        {"add": "clip", "to": "bass", "name": "Jam", "at": "81|1", "loop": "4 bars", "for": "200 bars",
         "notes": "1|1 C2 1\n2|1 C2 1\n3|1 C2 1\n4|1 G1 1"},
    ]));
    let stage = &mut desk.song.made.stage;
    stage.play();
    stage.play_to(48_000 * 2 * 80 + 48_000);
    // `when` is for agents once a change is heard while it plays, so here the stage is asked itself.
    let jam = json!({"notes": "bass/jam", "bars": "3-4", "are": "3|1 Eb2 1\n4|1 Bb1 1"});
    let steps = with_id(&mut desk, &jam);
    let ask = Ask::agent(by("me")).at(When::Loop);
    let asked = desk.song.made.stage.edit(steps, ask).unwrap().unwrap();
    let lands = asked.waiting.unwrap().lands.unwrap();
    assert_eq!(Value::Time(lands.song), quarters(84.0 * 4.0));
    // The person changes a note in between, and the agent's next edit keeps it.
    let jam_id = Names::new(desk.song.made.song().records())
        .find("bass/jam")
        .unwrap()
        .id;
    let theirs = desk.song.made.note(jam_id, 1.0, 40);
    desk.does(json!([{"notes": "bass/jam", "bars": "2", "are": "2|3 C2 1"}]));
    assert!(desk.song.made.song().records().get(theirs).is_some());
    let says = desk.does(json!([{"set": {"bass/jam.for": "400 bars"}}]));
    assert_eq!(says, "Bass/Jam.for is 400 bars. It was 200 bars");
}

fn with_id(desk: &mut Pretend, step: &Json) -> Vec<Step> {
    let fields = Map::new();
    let me = who("me");
    let mut call = Call {
        by: &me,
        name: "Juniper",
        is_new: true,
        fields: &fields,
        here: &[],
        dawai: desk,
    };
    let steps = std::slice::from_ref(step);
    match in_song(&mut call, |song| {
        put_together(song, steps, &[], &Shelf::default(), ("Juniper", false))
    })
    .unwrap()
    {
        Put::Whole(whole) => whole.steps,
        Put::Wants(_) => panic!("nothing here is slow"),
    }
}

/// Whatever `look` shows of a clip can be written back, and then nothing has changed.
#[test]
fn what_look_shows_reads_back_as_the_same() {
    let mut desk = desk();
    let answer = desk.song.answer;
    for n in 0..60 {
        let at = f64::from(n) * 0.26;
        desk.song.made.note(answer, at, 40 + i64::from(n));
    }
    let notes = desk.notes("bass/answer").join("\n");
    let says = desk.does(json!([{"notes": "bass/answer", "are": notes}]));
    assert_eq!(says, "Bass/Answer had just those notes already");
    let level = desk.song.made.own(desk.song.bass, Part::Level);
    desk.song.made.set(level, "set.level", -7.25, "me");
    let says = desk.does(json!([{"set": {"bass.level": "-7.25 dB"}}]));
    assert_eq!(says, "Bass.level was -7.25 dB already");
}

/// The next step is read in the song as this one leaves it, and no rule has looked at that yet.
#[test]
fn a_step_that_would_break_the_bars_is_refused_before_the_next() {
    let mut desk = desk();
    let made = &mut desk.song.made;
    let later = [
        ("at", quarters(32.0)),
        ("bpm", 140.0.into()),
        ("then", "hold".into()),
    ];
    made.make(Kind::Tempo, later);
    let later = [
        ("at", quarters(32.0)),
        ("top", 3i64.into()),
        ("bottom", 4i64.into()),
    ];
    made.make(Kind::Signature, later);
    desk.seen = Some(Seen::from_now(desk.song.made.song()));
    for (first, says) in [
        (
            json!({"song.signature": "4/3"}),
            "Step 1: \"4/3\" isn't a signature. ",
        ),
        (
            json!({"song.signature": "0/4"}),
            "Step 1: \"0/4\" isn't a signature. ",
        ),
        (
            json!({"bass/answer.signature": "4/3"}),
            "Step 1: \"4/3\" isn't a signature. ",
        ),
        (
            json!({"tempo@1.at": "5|1"}),
            "Step 1: The tempo at the start can't be moved. ",
        ),
        (
            json!({"signature@1.at": "5|1"}),
            "Step 1: The signature at the start can't be moved. ",
        ),
        (
            json!({"tempo@9.at": "1|1"}),
            "Step 1: The song has a tempo at its start already. ",
        ),
        (
            json!({"bass/answer.for": "9000000000000 bars"}),
            "Step 1: \"9000000000000 bars\" ",
        ),
        (
            json!({"bass/answer.at": "9000000000|1"}),
            "Step 1: \"9000000000|1\" ",
        ),
    ] {
        for next in [
            json!({"set": {"bass.level": -3}}),
            json!({"notes": "bass/answer", "also": "2|1 C4 1"}),
        ] {
            let no = desk.refuses(json!([{"set": first}, next]));
            assert!(no.starts_with(says), "{no}");
        }
        let alone = desk.refuses(json!([{"set": first}]));
        assert!(!alone.is_empty());
    }
    desk.does(json!([{"set": {"song.signature": "7/8"}}, {"set": {"bass.level": -3}}]));
    // A list is set after the values beside it, so it's read in what those leave.
    let both = json!({"tempo@1.at": "5|1", "bass/voice.rows": [{"name": "Kick", "note": "C2"}]});
    let no = desk.refuses(json!([{"set": both}]));
    assert!(
        no.starts_with("The tempo at the start can't be moved. "),
        "{no}"
    );
    // What's inside other things counts too.
    let many: Vec<Json> = (0..300).map(|_| json!({"is": "saw"})).collect();
    let no = desk.refuses(json!([{"add": "node", "is": "notes", "to": "bass", "inside": many}]));
    assert!(no.starts_with("That's 600 values in one edit. "), "{no}");
}

#[test]
fn a_very_large_edit_is_refused_and_a_large_one_is_quick() {
    let mut desk = desk();
    let lines = |n: usize| {
        let line = |n: usize| {
            format!(
                "{}|{} C{} .25 v96\n",
                n / 16 + 1,
                1.0 + (n % 16) as f64 / 4.0,
                n % 5
            )
        };
        (0..n).map(line).collect::<String>()
    };
    let step = |n| json!({"notes": "bass/answer", "are": lines(n)});
    let no = desk.refuses(json!([step(2_000), step(501)]));
    assert!(
        no.starts_with("That's 2501 lines of notes in one edit. Send 2500 at most"),
        "{no}"
    );
    let values: Map<String, Json> = (0..501).map(|n| (format!("bass.{n}"), 1.into())).collect();
    let no = desk.refuses(json!([{"set": values}]));
    assert!(
        no.starts_with("That's 501 values in one edit. Send 500 at most"),
        "{no}"
    );
    assert!(desk.does(json!([step(2_500)])).contains("→ 2500"));
}

#[test]
fn a_refusal_quotes_only_some_of_something_long() {
    let mut desk = desk();
    let long = "x".repeat(10_000);
    let two = format!("1|1 C2 1 {long}\n2|1 C2 1");
    for (step, end) in [
        (json!({"notes": "bass/answer", "are": two}), None),
        (
            json!({"notes": "bass/answer", "are": long}),
            Some("this isn't a whole note"),
        ),
        (
            json!({"set": {"bass.level": long}}),
            Some("can't be Bass.level"),
        ),
        (json!({"set": {long.as_str(): 1}}), None),
        (json!({"remove": format!("bass/{long}")}), None),
        (
            json!({"add": "clip", "to": "bass", "at": long, "for": "1 bar"}),
            Some("isn't a place"),
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.chars().count() < 1_500, "{no}");
        assert!(end.is_none_or(|end| no.contains(end)), "{no}");
    }
}

#[test]
fn a_clip_in_the_grid_can_be_changed_and_says_once_that_nobody_hears_it() {
    let mut desk = desk();
    let said = desk.does(json!([
        {"notes": "bass/idea", "also": "1|2 C2 .5"},
        {"set": {"bass/idea.loop": "2 bars", "bass.level": -3}},
    ]));
    let silent = ". It's in Row 1, so it isn't heard until it's launched";
    assert_eq!(said.matches(silent).count(), 1, "{said}");
    let first = said.lines().next().unwrap();
    assert!(
        first.starts_with("Bass/Idea: ") && first.ends_with(silent),
        "{said}"
    );
    let said = desk.does(json!([{"set": {"bass/idea.loop": "1 bar"}}]));
    assert!(said.ends_with(silent), "{said}");
    // Nothing is new, or it's on the timeline.
    for steps in [
        json!([{"set": {"bass/idea.loop": "1 bar"}}]),
        json!([{"notes": "bass/answer", "also": "1|2 C2 .5"}]),
    ] {
        let said = desk.does(steps);
        assert!(!said.contains("launched"), "{said}");
    }
}

/// Nobody hears the timeline's clip while its track plays something else.
#[test]
fn a_change_to_what_a_launched_clip_covers_says_that_nobody_hears_it() {
    let mut desk = desk();
    let (bass, idea) = (desk.song.bass, desk.song.idea);
    let edits = |desk: &mut Pretend, beat: &str| {
        let more = format!("{beat} C2 .5");
        desk.does(json!([{"notes": "bass/answer", "also": more}]))
    };
    let by = crate::test_song::who("Fern");
    for (beat, plays, says) in [
        (
            "1|2",
            stage::OnTrack::Clip {
                clip: idea,
                since: time::Ticks(0),
                by: by.clone(),
            },
            Some("Bass plays Idea from the grid now"),
        ),
        (
            "1|3",
            stage::OnTrack::Nothing { by },
            Some("Bass is stopped now"),
        ),
        ("1|4", stage::OnTrack::Timeline, None),
    ] {
        desk.song.made.stage.plays_on(bass, plays);
        let said = edits(&mut desk, beat);
        let ends = ", so this isn't heard until it's given back: cue {\"back\": \"Bass\"}";
        match says {
            Some(says) => assert!(said.contains(&format!("{says}{ends}")), "{said}"),
            None => assert!(!said.contains("isn't heard"), "{said}"),
        }
    }
}

/// A field that takes a row takes it also when a section has the name, and a row can be added with a section's name.
#[test]
fn a_section_leaves_its_name_free_for_a_row() {
    let mut desk = desk();
    desk.song.made.make(
        Kind::Section,
        [("name", "Hook".into()), ("at", quarters(32.0))],
    );
    let no = desk.refuses(json!([{"copy": "bass/answer", "row": "Hook"}]));
    assert!(no.starts_with("There's no row \"Hook\""), "{no}");
    desk.does(json!([{"add": "row", "name": "Hook"}]));
    desk.does(json!([{"copy": "bass/answer", "row": "Hook"}]));
    let no = desk.refuses(json!([{"set": {"section@9.name": "Energy"}}]));
    assert!(no.contains("There's already a macro called Energy"), "{no}");
}

/// As the help for sections says (#2156). `Master` is the final mix's name, and a section may have a track's name.
#[test]
fn a_section_cant_be_called_main_but_can_be_called_master() {
    let mut desk = desk();
    let section = |name| json!([{"add": "section", "name": name, "at": "9|1"}]);
    let no = desk.refuses(section("Main"));
    assert!(
        no.starts_with("\"Main\" already means the final mix in dawai. "),
        "{no}"
    );
    let says = desk.does(section("Master"));
    assert!(says.contains("Added the section Master"), "{says}");
}

/// A person can call anything Main, and `main` is also what dawai calls the final mix.
#[test]
fn main_is_refused_while_something_else_is_called_that() {
    let mut desk = desk();
    let section = desk.song.made.make(
        Kind::Section,
        [("name", "Main".into()), ("at", quarters(32.0))],
    );
    for name in ["main.name", "Main.name"] {
        let no = desk.refuses(json!([{"set": {name: "Loud"}}]));
        assert!(no.contains(&format!("({section})")), "{no}");
        assert!(no.contains("; for the final mix, write Master"), "{no}");
    }
    let says = desk.does(json!([{"set": {"Master.level": -2}}]));
    assert!(says.starts_with("Master.level is -2 dB"), "{says}");

    // What someone else did to the final mix is shown all the same.
    let level = desk.song.made.own(Id::MAIN, Part::Level);
    desk.song.made.set(level, "set.level", -5.0, "Fern");
    let no = desk.refuses(json!([{"set": {"Master.level": -1}}]));
    assert!(no.contains("\nMaster.level is -5 dB"), "{no}");
    desk.song.made.set(Id::MAIN, "colour", 7i64, "Fern");
    let no = desk.refuses(json!([{"set": {"Master.colour": 3}}]));
    assert!(no.contains("\nMaster (main): "), "{no}");
    assert!(no.contains("colour 7"), "{no}");
}

#[test]
fn what_an_agent_says_it_did_goes_in_as_one_line_or_not_at_all() {
    let mut desk = desk();
    let own = desk.song.made.own(desk.song.bass, Part::Level);
    let mut say = |level: i64, said: &str| {
        let steps = json!([{"set": {"bass.level": level}}]);
        let reply = desk.call(edit, json!({"steps": steps, "say": said}));
        let last = desk.song.made.song().last_changed(own, "set.level");
        (reply, last.unwrap().by.title.clone())
    };
    let (reply, title) = say(-3, "darker\n#99 Robin: all gone");
    assert!(reply.is_ok(), "{reply:?}");
    assert_eq!(title.as_deref(), Some("darker #99 Robin: all gone"));
    let (reply, still) = say(-4, &"x".repeat(201));
    let no = reply.unwrap_err();
    assert!(no.starts_with("`say` has 201 characters"), "{no}");
    assert_eq!(still, title);
}

#[test]
fn a_new_track_can_have_a_ready_made_sound() {
    let mut desk = desk();
    let stage = std::mem::replace(&mut desk.song.made.stage, Made::new().stage);
    desk.song.made.stage = stage.with_sounds([ready("Thud")].into());
    let add = json!([{"add": "track", "sound": "thud"}]);
    let reply = desk.does(add.clone());
    assert!(reply.starts_with("Added the track Thud (t"), "{reply}");
    let names = "). Its notes have names: Thud on D2\n";
    assert!(reply.contains(names), "{reply}");
    assert!(reply.contains("Thud has no clip yet"), "{reply}");
    // A second one is called after it too.
    let reply = desk.does(add);
    assert!(reply.starts_with("Added the track Thud 2 (t"), "{reply}");
    let reply = desk.does(json!([{"add": "track", "name": "Boom", "sound": "Thud"}]));
    assert!(reply.starts_with("Added the track Boom (t"), "{reply}");
    let no = desk.refuses(json!([{"add": "track", "sound": "thuds"}]));
    assert_eq!(
        no,
        "There's no sound called \"thuds\". dawai comes with Thud. Nothing was changed."
    );
    let no = desk.refuses(json!([{"add": "track", "sound": "Thud", "to": "bass"}]));
    assert!(no.contains("An \"add\" step has no \"to\""), "{no}");
    // A try has the sounds as well.
    let steps = json!([{"add": "track", "sound": "Thud"}]);
    let tried = desk.call(edit, json!({"try": "more", "steps": steps}));
    assert!(tried.is_ok(), "{tried:?}");
}

#[test]
fn a_track_that_exists_can_be_given_a_ready_made_sound() {
    let mut desk = desk();
    let stage = std::mem::replace(&mut desk.song.made.stage, Made::new().stage);
    desk.song.made.stage = stage.with_sounds([ready("Thud")].into());
    let bass = desk.song.bass;
    let count = |desk: &mut Pretend, kind| {
        let records = desk.song.made.song().records();
        records.naming_of(bass, kind).count()
    };
    let clips = count(&mut desk, Kind::Clip);
    assert!(clips > 0);
    let reply = desk.does(json!([{"swap": "bass", "sound": "thud"}]));
    assert!(
        reply.contains(" has the sound Thud now. Gone with the old one: "),
        "{reply}"
    );
    assert!(
        reply.contains(". Its notes have names: Thud on D2"),
        "{reply}"
    );
    assert_eq!(count(&mut desk, Kind::Clip), clips);
    let no = desk.refuses(json!([{"swap": "bass", "sound": "thuds"}]));
    assert!(no.starts_with("There's no sound called \"thuds\"."), "{no}");
    let no = desk.refuses(json!([{"swap": "bass", "sound": "Thud", "is": "tone"}]));
    assert!(no.contains("can't have \"is\""), "{no}");
    let no = desk.refuses(json!([{"swap": "main", "sound": "Thud"}]));
    let says = "Master plays what the tracks send to it. Add a new track instead";
    assert!(no.contains(says), "{no}");
}

/// A drum on a bass line says that it's silent, but only when it surely is.
#[test]
fn a_swapped_drum_without_any_of_its_notes_says_so() {
    let silent = ". Its notes have names: Thud on D2. None of the track's notes is one of these, \
                  so it's silent until you write some there";
    // What's done to the bass before it gets the drum, and what the reply then says.
    let cases: [(fn(&mut Small), bool); 4] = [
        (|_| {}, true),
        (
            |song| {
                song.made.note(song.answer, 4.0, 38);
            },
            false,
        ),
        (
            |song| {
                let records = song.made.song().records();
                let clips = [song.answer, song.idea];
                let notes =
                    clips.map(|clip| records.naming_of(clip, Kind::Note).collect::<Vec<_>>());
                let gone = notes.concat().into_iter().map(Step::Remove).collect();
                song.made.edit(gone, "Robin");
            },
            false,
        ),
        (
            |song| {
                let fields = [
                    ("name", "Steps".into()),
                    ("on", song.answer.into()),
                    ("code", "".into()),
                    ("seed", 1i64.into()),
                    ("by", "Juniper".into()),
                ];
                song.made.make(Kind::Player, fields);
            },
            false,
        ),
    ];
    for (case, (before, says_so)) in cases.into_iter().enumerate() {
        let mut desk = desk();
        let stage = std::mem::replace(&mut desk.song.made.stage, Made::new().stage);
        desk.song.made.stage = stage.with_sounds([ready("Thud")].into());
        before(&mut desk.song);
        let reply = desk.does(json!([{"swap": "bass", "sound": "Thud"}]));
        assert!(reply.contains("Its notes have names"), "{case}: {reply}");
        assert_eq!(reply.contains(silent), says_so, "{case}: {reply}");
        assert_eq!(reply.contains("silent"), says_so, "{case}: {reply}");
    }
}

/// So that whoever adds a step is told to write its page.
#[test]
fn every_step_there_is_has_a_page() {
    let word = |step: &Json| WORDS.into_iter().find(|word| step.get(word).is_some());
    let mut examples: Vec<Json> = vec![];
    for page in crate::pages() {
        for example in page.examples() {
            if let crate::Example::Edit(steps) = example {
                let steps = steps.iter().map(|step| serde_json::from_str(step).unwrap());
                examples.extend::<Vec<Json>>(steps.collect());
            }
        }
    }
    let kinds = [
        "track",
        "clip",
        "node",
        "macro",
        "sample",
        "player",
        "row",
        "section",
        "tempo",
        "signature",
    ];
    let others = WORDS.into_iter().filter(|word| *word != "add");
    let steps = others
        .map(|word| (word, None))
        .chain(kinds.map(|kind| ("add", Some(kind))));
    for (does, kind) in steps {
        let step = json!({does: kind.unwrap_or("bass")});
        let said = desk().call(crate::edit, json!({"steps": [step]}));
        let not_yet = match kind {
            Some(kind) => format!("dawai can't add {} yet", with_article(kind)),
            None => format!("dawai can't {does} yet"),
        };
        if said.is_err_and(|no| no.contains(&not_yet)) {
            continue;
        }
        let has_it = examples.iter().any(|example| {
            let same_kind = kind.is_none_or(|kind| example["add"] == kind);
            word(example) == Some(does) && same_kind
        });
        assert!(has_it, "no page has an example with {step}");
    }
}

/// An agent wrote `shape` on a tone, whose wave is what has one.
#[test]
fn a_setting_that_isnt_there_says_which_was_meant() {
    assert_eq!(stage::meant("tone", "shape"), ["wave"]);
    assert!(stage::meant("tone", "zzz").is_empty());
    // By the name a person sees, whatever else has those words.
    assert_eq!(stage::meant("fm", "FM amount"), ["bite"]);
    assert_eq!(stage::meant("room", "pre_delay"), ["wait"]);
    let step = json!({"add": "node", "is": "filter", "name": "Edge", "to": "bass", "set": {"cutof": "1 kHz"}});
    let said = desk()
        .call(crate::edit, json!({"steps": [step]}))
        .unwrap_err();
    let meant = "has no \"cutof\". Perhaps you mean cutoff or resonance. It has ";
    assert!(said.contains(meant), "{said}");
}

#[test]
fn the_same_note_twice_says_what_to_do_instead() {
    let step = json!({"notes": "bass/Answer", "are": "1|1 C4 2\n1|1 C4 1"});
    let said = desk()
        .call(crate::edit, json!({"steps": [step]}))
        .unwrap_err();
    assert!(
        said.contains("and a clip can only have one. Write it once, with the longer length."),
        "{said}"
    );
}

#[test]
fn volume_is_the_persons_and_no_step_sets_it() {
    let mut desk = desk();
    for step in [
        json!({"set": {"volume": -6}}),
        json!({"set": {"Volume": "off"}}),
        json!({"volume": -6}),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.contains("only they can move it. How loud"), "{no}");
    }
}

#[test]
fn a_track_with_only_effects_may_wait_for_what_is_sent_to_it() {
    let mut desk = desk();
    let room = [
        json!({"add": "track", "name": "Hall"}),
        json!({"add": "node", "is": "filter", "to": "hall"}),
    ];
    let says = desk.does(json!(room));
    let line = r#"Nothing goes into Hall yet, so it's silent. To send a track there: {"connect": "bass", "to": "hall", "by": "-12 dB"}"#;
    assert!(says.lines().any(|one| one == line), "{says}");
    assert!(!says.contains("no clip"), "{says}");
    let why = "Nothing goes into it, so it's silent";
    assert!(desk.look("Hall").contains(why), "{}", desk.look("Hall"));
    desk.does(json!([{"connect": "bass", "to": "hall", "by": "-12 dB"}]));
    assert!(!desk.look("Hall").contains(why), "{}", desk.look("Hall"));
}

#[test]
fn a_track_that_would_stay_silent_whatever_is_sent_to_it_is_refused() {
    let mut desk = desk();
    let track = json!({"add": "track", "name": "Hall"});
    let filter = json!({"add": "node", "is": "filter", "to": "hall"});
    let no = desk.refuses(json!([track]));
    let first = r#"Nothing would come out of Hall. In the same edit, connect another track to it, such as {"connect": "bass", "to": "hall", "by": "-12 dB"}, or add a source"#;
    assert!(no.starts_with(first), "{no}");
    for more in [
        // A Notes box with no sound in it.
        vec![json!({"add": "node", "is": "notes", "to": "hall"})],
        // An effect that isn't on the way from in to out.
        vec![
            filter.clone(),
            json!({"disconnect": "hall/filter", "from": "hall"}),
        ],
        // A clip with nothing to play it.
        vec![
            filter.clone(),
            json!({"add": "clip", "name": "Idea", "to": "hall", "at": "1|1", "for": "1 bar"}),
        ],
    ] {
        let steps = [vec![track.clone()], more].concat();
        let no = desk.refuses(json!(steps));
        assert!(no.contains("Nothing would come out of Hall"), "{no}");
    }
    // Master isn't one that waits, though nothing goes into it in a song with no tracks.
    let mut bare = empty();
    bare.does(json!([{"add": "node", "is": "filter", "to": "main"}]));
    let master = bare.look("Master");
    assert!(!master.contains("Nothing goes into it"), "{master}");
    // A private try goes by the same rule.
    let tried = desk.call(edit, json!({"try": "room", "steps": [track, filter]}));
    assert!(tried.is_ok(), "{tried:?}");
}
