//! Every example in the pages of help, tried as an agent would.
use super::*;
use dawai::memory::Memory;
use dawai::recordings::{Reader, find_in};
use song::saving;
use std::fs;
use std::path::PathBuf;
use tools::{Example, Page};

/// A song in a folder of its own, for the pages that record: nothing is recorded in a song that isn't saved anywhere.
/// The folder is removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn desk(page: &str) -> (Folder, Desk) {
        let name = format!("help-{}-{}", std::process::id(), page.replace(' ', "-"));
        let folder = Folder(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name));
        let _ = fs::remove_dir_all(&folder.0);
        fs::create_dir_all(&folder.0).unwrap();
        let opened = saving::make(&folder.0.join("Song.dawai"), translator::nodes()).unwrap();
        let memory = Memory::new(1 << 30);
        let reader = Reader::start(memory, find_in(opened.samples.clone())).unwrap();
        let song = OpenSong::opened(opened, Moves::Steps, dawai::You::nobody()).read_by(reader);
        let song = song.runs_players_by(helper());
        let mut desk = Desk { song };
        desk.call("Juniper", look, json!({})).unwrap();
        (folder, desk)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What every page's examples start from.
pub fn song() -> Json {
    json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "set": {"release": "200 ms"},
         "inside": [{"is": "saw"}, {"is": "filter", "set": {"cutoff": "300 Hz"}}, {"is": "envelope"}]},
        {"connect": "bass/envelope", "to": "bass/filter.cutoff", "by": "+24 st"},
        {"add": "clip", "to": "bass", "name": "Answer", "at": "1|1", "loop": "2 bars", "for": "8 bars",
         "notes": "1|1 C2 1.5 v100\n1|3 C2 .5 v80\n2|1 G1 2 v100\n2|3.5 Bb1 1 v88"},
        {"add": "track", "name": "Drums"},
        {"add": "node", "is": "notes", "name": "Kick", "to": "drums", "set": {"until": "The end"},
         "inside": [{"is": "kick", "name": "Body"}]},
        {"add": "clip", "to": "drums", "name": "Four", "at": "1|1", "loop": "1 bar", "for": "8 bars",
         "notes": "1|1 C2 .25 v110\n1|2 C2 .25 v110\n1|3 C2 .25 v110\n1|4 C2 .25 v110"}
    ])
}

impl Desk {
    /// One example, and what dawai said.
    fn tries(&mut self, example: &Example) -> Result<String, String> {
        let (tool, mut fields) = match example {
            Example::Edit(steps) => {
                let steps = format!("{{\"steps\": [{}]}}", steps.join(","));
                ("edit", read(&steps)?)
            }
            Example::Call { tool, fields } => (*tool, read(fields)?),
        };
        // The desk says who's asking.
        fields.as_object_mut().unwrap().remove("me");
        match tool {
            "edit" => self.call("Juniper", edit, fields),
            "look" => self.call("Juniper", look, fields),
            "undo" => self.call("Juniper", undo, fields),
            "cue" => self.call("Juniper", cue, fields),
            "find" => {
                let stage = self.song.stage();
                let (records, ready) = (stage.song().records(), stage.ready_sounds());
                find(records, ready, fields.as_object().unwrap()).map_err(|no| no.to_string())
            }
            "hear" => {
                let mut call = Call {
                    by: &Who::new("Juniper"),
                    name: "Juniper",
                    is_new: true,
                    fields: fields.as_object().unwrap(),
                    here: &[],
                    dawai: &mut self.song,
                };
                let later = tools::hear(&mut call).map_err(|no| no.to_string())?;
                later(&|| Ok(())).map_err(|no| no.to_string())
            }
            other => Err(format!("this check can't call {other}")),
        }
    }
}

fn read(text: &str) -> Result<Json, String> {
    serde_json::from_str(text).map_err(|no| no.to_string())
}

/// Tries all of each page's examples in order, on a song of its own, for the pages that are chosen. Without `listens` the
/// calls of `hear` are passed over, because they take too long for the quick check.
#[track_caller]
fn every_example_works(has_calls: bool, listens: bool) {
    let is_call = |example: &Example| matches!(example, Example::Call { .. });
    let chosen =
        tools::pages().filter(|page: &Page| page.examples().iter().any(is_call) == has_calls);
    let mut wrong = vec![];
    let mut tried = 0;
    for page in chosen {
        let (_folder, mut desk) = match page.text.contains("\"render\"") {
            true => {
                let (folder, desk) = Folder::desk(&page.name);
                (Some(folder), desk)
            }
            false => (None, Desk::new()),
        };
        desk.does(song());
        // The page `cue` launches this row.
        desk.does(json!([
            {"add": "row", "name": "Loops"},
            {"add": "clip", "to": "bass", "name": "Idea", "row": "Loops", "loop": "1 bar", "notes": "1|1 C2 1 v100"}
        ]));
        // The page `add bars` speaks of bar 17, so there's something there to move.
        if page.name == "add bars" {
            desk.does(
                json!([{"add": "clip", "to": "bass", "name": "Late", "at": "17|1", "for": "8 bars",
                              "loop": "1 bar", "notes": "1|1 C2 1 v100"}]),
            );
        }
        for example in page.examples() {
            if !listens && matches!(example, Example::Call { tool: "hear", .. }) {
                continue;
            }
            // It needs a dawai with a folder of songs: together/songs.rs tries these.
            if matches!(
                example,
                Example::Call {
                    tool: "project",
                    ..
                }
            ) {
                continue;
            }
            // It needs a file in a home folder of its own: together/files.rs tries these.
            if matches!(&example, Example::Edit(steps) if steps.iter().any(|step| step.contains("\"file\":")))
            {
                continue;
            }
            // It needs a rack that was saved: from_window/for_agents.rs tries these.
            if matches!(&example, Example::Edit(steps) if steps.iter().any(|step| step.contains("\"saved\":")))
            {
                continue;
            }
            // Something has to be heard first.
            if matches!(&example, Example::Edit(steps) if steps.iter().any(|step| step.contains("\"keep\":")))
            {
                desk.goes_on(9);
            }
            tried += 1;
            let said = match desk.tries(&example) {
                Ok(said) if said.starts_with("It was all like that already") => said,
                Ok(_) => continue,
                Err(no) => no,
            };
            wrong.push(format!("{}: {example:?}\n{said}", page.name));
        }
    }
    assert!(tried > 0);
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn every_step_in_the_help_works() {
    every_example_works(false, true);
}

#[test]
fn every_call_in_the_help_works() {
    every_example_works(true, false);
}

#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn every_call_in_the_help_works_in_full() {
    every_example_works(true, true);
}

/// The instructions that ship with dawai. Each block of theirs that's a call is sent as it is (#45).
#[test]
fn every_example_in_the_instructions_works() {
    let text = include_str!("../../../../skills/dawai/SKILL.md");
    let mut desk = Desk::new();
    // What the examples name: a bass with a clip called Verse.
    desk.does(json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "bass", "name": "Verse", "at": "1|1", "loop": "2 bars", "for": "8 bars",
         "notes": "1|1 C2 1 v100"}
    ]));
    let blocks: Vec<&str> = text.split("```json\n").skip(1).collect();
    assert!(blocks.len() >= 2);
    for block in blocks {
        let (fields, _) = block.split_once("```").expect("an end");
        let call = read(fields).unwrap_or_else(|no| panic!("{no}:\n{fields}"));
        let has = |name: &str| call.get(name).is_some();
        // Which tool it's for shows in what it gives.
        let tool = match () {
            _ if has("note") || has("what") || has("bars") => "hear",
            _ if has("do") => "cue",
            _ if has("for") => "find",
            _ if has("steps") || has("apply") || has("drop") => "edit",
            _ => "look",
        };
        let example = Example::Call {
            tool,
            fields: fields.into(),
        };
        let said = desk
            .tries(&example)
            .unwrap_or_else(|no| panic!("{no}:\n{fields}"));
        assert!(
            !said.starts_with("It was all like that already"),
            "{fields}"
        );
    }
}

/// What agents put in the grid is there when the song is opened again.
#[test]
fn rows_and_their_clips_are_saved() {
    let (folder, mut desk) = Folder::desk("rows");
    desk.does(song());
    desk.does(json!([
        {"add": "row", "name": "Scene 1"},
        {"add": "clip", "to": "bass", "name": "Round", "row": "Scene 1", "loop": "1 bar", "signature": "7/8",
         "notes": "1|1 C2 1 v100"},
        {"add": "clip", "to": "drums", "name": "Beat", "row": true, "loop": "1 bar", "notes": "1|1 C2 .25 v110"}
    ]));
    let before = desk.records().clone();
    assert_eq!(before.of(song::Kind::Row).count(), 1);
    desk.song.close().unwrap();
    let opened = saving::open(&folder.0.join("Song.dawai"), translator::nodes()).unwrap();
    assert!(*opened.song.records() == before);
}
