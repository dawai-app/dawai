//! What a person saved, found and added by an agent, and what an agent saves.
use super::*;

/// The steps with `saved` on the page "rack", as an agent reads them there.
fn on_the_page() -> Vec<Value> {
    let page = tools::pages().find(|page| page.name == "rack").unwrap();
    let steps = page.text.lines().filter(|line| line.contains("\"saved\":"));
    let steps: Vec<Value> = steps
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(steps.len(), 2);
    steps
}

#[test]
fn an_agent_finds_a_saved_rack_and_adds_it_with_its_recording() {
    let mut desk = Desk::new();
    let (_, rack, file) = desk.has_a_rack();
    let renamed = desk.edits(json!([{"set": rack, "field": "name", "now": "Growl"}]));
    assert_eq!(renamed["is"], "change", "{renamed}");
    let saved = desk.saves(&rack);
    let new = desk.has_a_new_song("Another");
    let kept = || names(new.join("samples"));
    let agent = Agent::joins(&desk.place, &desk.dawai);
    let edits = |steps: Value| agent.does("edit", json!({"steps": steps}));
    edits(json!([
        {"add": "track", "name": "Bass"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "bass", "inside": [{"is": "saw", "set": {"level": "-50 dB"}}]},
        {"add": "clip", "to": "bass", "name": "Hum", "at": "1|1", "for": "4 bars", "notes": "1|1 C4 4"}
    ]));
    let before = desk.whole();
    let left_nothing = |desk: &Desk| {
        until("nothing of it is left", || kept().is_empty());
        assert_eq!(desk.whole(), before);
    };
    let found = agent.does("find", json!({"for": ["growl"]}));
    let says = "\"Growl\", a saved rack: an instrument, with break 120bpm and Compressor in it";
    assert!(found.contains(says), "{found}");
    let [add, swap] = &on_the_page()[..] else {
        unreachable!()
    };
    let use_it = "{\"swap\": \"bass\", \"saved\": \"Growl\"}";
    assert!(found.contains(use_it), "{found}");

    // A later step is refused, after its recording came in.
    let wrong = json!({"set": {"bass/nothing.level": 1}});
    agent.refused("edit", json!({"steps": [add, wrong]}));
    left_nothing(&desk);
    let no = agent.refused("edit", json!({"steps": [swap], "try": "quietly"}));
    assert!(no.contains("takes work of its own first"), "{no}");
    left_nothing(&desk);
    // Added in a try it has its recording there, and only there.
    agent.does("edit", json!({"steps": [add], "try": "quietly"}));
    assert_eq!((desk.whole(), kept()), (before.clone(), vec![file.clone()]));
    agent.does("edit", json!({"drop": "quietly"}));
    left_nothing(&desk);

    // Beside the sound that's there, and one undo takes all of it away. Its recording stays for the history.
    let says = edits(json!([add]));
    assert!(says.contains("It plays beside Voice"), "{says}");
    assert_eq!(kept(), [file.clone()]);
    let loaded = desk.dawai.does(r#"{"do":"how are you"}"#);
    assert_eq!(loaded["recordings"][0]["is"], "loaded", "{loaded}");
    agent.does("undo", json!({}));
    assert_eq!((desk.whole(), kept()), (before.clone(), vec![file.clone()]));

    // In its place, turned down to what was there.
    let says = edits(json!([swap]));
    assert!(
        says.contains("dB lower than it was saved, to be no louder than"),
        "{says}"
    );
    let song = desk.whole();
    let racks = (of(&song, "rack").len(), of(&song, "sample").len());
    assert_eq!((racks, of(&song, "clip")), ((1, 1), of(&before, "clip")));
    let is_old = |one: &&Value| one["kind"] == "node" && one["name"] == "Voice";
    assert!(!song.as_array().unwrap().iter().any(|one| is_old(&one)));
    agent.does("undo", json!({}));
    assert_eq!(desk.whole(), before);

    // While it waits for its bar it's an edit like any other: what it copied is there, and undoing it changes nothing else.
    desk.dawai.does(r#"{"do":"play"}"#);
    let waits = agent.does("edit", json!({"steps": [add], "when": "bar 3"}));
    assert!(waits.contains("bar 3"), "{waits}");
    agent.does("undo", json!({}));
    assert_eq!(desk.whole(), before);

    // One whose recording is another one now, in a song that hasn't got it.
    let its = desk.place.at("data/racks").join(saved.to_string());
    fs::write(its.join("samples").join(&file), beats(1)).unwrap();
    let third = desk.has_a_new_song("Third");
    let agent = Agent::joins(&desk.place, &desk.dawai);
    agent.does("edit", json!({"steps": [{"add": "track", "name": "Bass"}, {"add": "node", "is": "notes", "to": "bass", "inside": [{"is": "saw"}]}]}));
    let before = desk.whole();
    let no = agent.refused("edit", json!({"steps": [add]}));
    assert!(no.contains("is damaged or another one"), "{no}");
    until("nothing of it is left", || {
        names(third.join("samples")).is_empty()
    });
    assert_eq!(desk.whole(), before);
}

impl Desk {
    /// The lines in History that are no change, as somebody new hears them.
    fn lines(&self) -> Value {
        let mut other = Window::at(self.dawai.window, None).expect("it's let in");
        other.greet(&secret(&self.place), None).1["beside"].take()
    }

    /// The saved racks there are, each by its number, with the whole file.
    fn racks_on_disk(&self) -> Vec<(String, String)> {
        let at = self.place.at("data/racks");
        let numbers = names(at.clone()).into_iter();
        let numbers = numbers.filter(|name| name.parse::<u64>().is_ok());
        numbers
            .map(|one| {
                let file = at.join(&one).join("rack.jsonl");
                (one, fs::read_to_string(file).unwrap())
            })
            .collect()
    }
}

#[test]
fn an_agent_saves_a_rack_beside_the_others_and_history_has_a_line() {
    let mut desk = Desk::new();
    let old = desk.dawai.song();
    let (track, rack, file) = desk.has_a_rack();
    let agent = Agent::joins(&desk.place, &desk.dawai);
    let save = |name: &Value| json!({"do": "save rack", "name": name});

    // A person's own save has no line.
    desk.saves(&rack);
    assert_eq!(desk.lines(), json!([]));
    let (first, song) = (desk.racks_on_disk(), desk.whole());
    let no = agent.refused("project", save(&track));
    assert!(no.contains("isn't a rack"), "{no}");

    // It never takes a name that's there, not even its own agent's.
    for name in ["Break 2", "Break 3"] {
        let says = agent.does("project", save(&rack));
        let begins = format!(
            "\"{name}\" is saved to the browser, for every song. There was \"Break\" already"
        );
        assert!(says.starts_with(&begins), "{says}");
    }
    let all = desk.racks_on_disk();
    assert_eq!(
        (all.len(), &all[0]),
        (3, &first[0]),
        "the first is as it was"
    );
    for ((_, text), name) in all[1..].iter().zip(["Break 2", "Break 3"]) {
        let line: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(
            (&line["name"], &line["by"]),
            (&json!(name), &json!(agent.name))
        );
    }
    assert_eq!(desk.whole(), song, "the song is as it was");
    let lines = desk.lines();
    let line = |at: usize| (&lines[at]["saved_rack"], &lines[at]["name"]);
    assert_eq!(line(0), (&json!("Break 2"), &json!(agent.name)));
    assert_eq!(line(1), (&json!("Break 3"), &json!(agent.name)));
    assert_eq!(lines.as_array().unwrap().len(), 2);

    // Once its recording is gone it can't be saved: nothing of it is there, and no line says it is.
    let recording = old.join("samples").join(&file);
    let kept = fs::read(&recording).unwrap();
    fs::remove_file(&recording).unwrap();
    let no = agent.refused("project", save(&rack));
    assert!(no.contains("isn't saved: its sample"), "{no}");
    assert_eq!((desk.racks_on_disk(), desk.lines()), (all, lines.clone()));
    fs::write(&recording, kept).unwrap();

    // In another song it's found and added, and that song has no line of it.
    let new = desk.has_a_new_song("Another");
    let agent = Agent::joins(&desk.place, &desk.dawai);
    let found = agent.does("find", json!({"for": ["break 2"]}));
    assert!(
        found.contains("\"Break 2\", a saved rack: an instrument"),
        "{found}"
    );
    let steps = json!([{"add": "track", "name": "Bass"}, {"add": "rack", "saved": "Break 2", "to": "bass"}]);
    agent.does("edit", json!({"steps": steps}));
    assert_eq!(of(&desk.whole(), "rack").len(), 1);
    assert_eq!(names(new.join("samples")), [file]);
    assert_eq!(desk.lines(), json!([]));

    // The lines are there again with their own song.
    desk.starts_again(&old);
    let again = desk.lines();
    let says = |lines: &Value| -> Vec<Value> {
        let lines = lines.as_array().unwrap().iter();
        lines
            .map(|one| json!([one["after"], one["date"], one["name"], one["saved_rack"]]))
            .collect()
    };
    assert_eq!(says(&again), says(&lines));
}
