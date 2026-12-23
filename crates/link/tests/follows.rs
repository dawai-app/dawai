//! A window that only does what each change says always has the song that a new window is sent.
use common::{Desk, SECRET, agent};
use serde_json::{Map, Value};
use song::random::{Dice, allowed};
use song::{By, Kind, Who};
use stage::Ask;
use std::collections::BTreeMap;

mod common;

type Records = BTreeMap<String, Value>;

fn records(whole: &Value) -> Records {
    let all = whole["song"].as_array().unwrap().iter();
    all.map(|r| (r["id"].as_str().unwrap().to_string(), r.clone()))
        .collect()
}

fn follow(song: &mut Records, change: &Value) {
    for fact in change["did"].as_array().unwrap() {
        if let Some(made) = fact.get("made") {
            let id = made["id"].as_str().unwrap().to_string();
            assert_eq!(song.insert(id, made.clone()), None);
        } else if let Some(gone) = fact.get("gone") {
            let was = song.remove(gone["id"].as_str().unwrap());
            assert_eq!(was.as_ref(), Some(gone));
        } else {
            let record = song.get_mut(fact["set"].as_str().unwrap()).unwrap();
            let mut fields = record.as_object_mut().unwrap();
            let mut field = fact["field"].as_str().unwrap();
            let setting = field.strip_prefix("set.");
            if let Some(setting) = setting {
                let set = fields.entry("set").or_insert_with(|| Map::new().into());
                (fields, field) = (set.as_object_mut().unwrap(), setting);
            }
            assert_eq!(fields.get(field), fact.get("was"), "{fact}");
            match fact.get("now") {
                Some(now) => drop(fields.insert(field.into(), now.clone())),
                None => drop(fields.remove(field)),
            }
            let is_empty = fields.is_empty();
            if setting.is_some() && is_empty {
                record.as_object_mut().unwrap().remove("set");
            }
        }
    }
}

#[test]
fn following_the_changes_gives_the_song() {
    for seed in 1..=8 {
        let desk = Desk::new();
        let mut window = desk.window();
        let mut song = records(&window.greet(SECRET, None).1);
        let mut dice = Dice::new(seed);
        let last = desk.does(move |dawai| {
            for _ in 0..150 {
                let steps = dawai.stage.make_steps(|song| allowed(song, &mut dice));
                let ask = match dice.one_in(2) {
                    true => Ask::agent(agent()),
                    false => Ask::person(By::new(&Who::new("p1"), 0, 1)),
                };
                dawai.stage.edit(steps, ask).unwrap();
                if dice.one_in(5) {
                    // Cues share the numbers of changes, so some are left out.
                    dawai.stage.make_steps(|song| song.new_number());
                }
                // As a program does. Edits that are held for a recording make everything slower, and nothing here is
                // about those.
                let samples = dawai.stage.song().records().of(Kind::Sample);
                let files = samples.filter_map(|(_, sample)| sample.get("file")?.text());
                for file in files.map(String::from).collect::<Vec<_>>() {
                    dawai.stage.loaded(&[&file]);
                }
                let newest = dawai.stage.song().since(0).next_back();
                let newest = newest.map_or(0, |change| change.number);
                if newest > 0 && dice.one_in(4) {
                    // Refused if someone changed it since, and then nothing is said.
                    let number = dice.whole((newest as i64 - 5).max(1), newest as i64);
                    let _ = dawai.stage.undo(number as u64, Ask::agent(agent()));
                }
            }
            let newest = dawai.stage.song().since(0).next_back();
            newest.unwrap().number
        });
        let mut before = 0;
        while before < last {
            let message = window.hear().unwrap();
            if message["is"] == "change" {
                let change = &message["change"];
                assert_eq!(change["after"], before, "none is left out");
                before = change["edit"].as_u64().unwrap();
                follow(&mut song, change);
            }
        }
        let whole = desk.window().greet(SECRET, None).1;
        assert_eq!(whole["number"], last);
        assert!(records(&whole) == song, "seed {seed}");
    }
}
