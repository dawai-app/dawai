//! Edits that are put together step by step, for tests of actions.
use super::by;
use song::*;
use std::sync::Arc;

pub fn node(place: Place, is: &str, name: &str) -> AddNode {
    AddNode {
        place,
        is: is.into(),
        name: name.into(),
        box_name: "Box".into(),
        set: vec![],
    }
}

/// An edit that's put together step by step, and then done.
pub struct Desk {
    pub song: Song,
}

impl Desk {
    pub fn new(nodes: Arc<Nodes>) -> Desk {
        Desk {
            song: Song::new(nodes),
        }
    }

    #[track_caller]
    pub fn does<T>(
        &mut self,
        act: impl FnOnce(&mut SongDraft) -> Result<T, Refusal>,
    ) -> (T, Outcome) {
        let before = self.song.records().clone();
        let mut draft = self.song.draft();
        let given = act(&mut draft).unwrap_or_else(|no| panic!("{no}"));
        let expected = draft.records().clone();
        let (steps, outcome) = draft.done();
        assert!(before == *self.song.records(), "a draft changes nothing");
        assert!(self.song.records().lookups_are_right());
        let change = self
            .song
            .edit(steps, by("anna"))
            .unwrap_or_else(|no| panic!("{no}"));
        assert!(
            expected == *self.song.records(),
            "the steps do what the draft showed"
        );
        // It's one undo.
        let mut other = self.song.clone();
        other
            .undo(change.expect("it did something"), by("anna"))
            .unwrap();
        assert!(before == *other.records());
        (given, outcome)
    }

    pub fn track(&mut self, name: &str) -> Id {
        self.does(|draft| {
            draft.add_track(AddTrack {
                name: name.into(),
                ..AddTrack::default()
            })
        })
        .0
    }

    #[track_caller]
    pub fn adds(&mut self, place: Place, is: &str, name: &str) -> Id {
        self.does(|draft| draft.add_node(node(place, is, name)))
            .0
            .node
    }

    #[track_caller]
    pub fn refuses<T>(
        &mut self,
        act: impl FnOnce(&mut SongDraft) -> Result<T, Refusal>,
    ) -> Refusal {
        let before = self.song.records().clone();
        let mut draft = self.song.draft();
        let refusal = act(&mut draft).err().expect("it's refused");
        assert!(before == *draft.records(), "nothing of it is left");
        assert_eq!(draft.done(), (vec![], Outcome::default()));
        refusal
    }

    /// Every way the sound of a node takes through what holds it, by name.
    pub fn ways(&self, from: Id) -> Vec<String> {
        ways(self.song.records(), from)
    }
}

pub fn ways(records: &Records, from: Id) -> Vec<String> {
    let name = records.name(from).unwrap().to_string();
    let holder = records.get(from).unwrap().owner();
    let next = records.of(Kind::Cable).filter_map(|(_, cable)| {
        let end = |field| cable.get(field).and_then(Value::id);
        let into = cable.get("into").and_then(Value::text);
        let to = end("to").filter(|_| end("from") == Some(from) && into != Some("trigger"))?;
        if Some(to) == holder {
            return Some(vec!["the way out".to_string()]);
        }
        (records.get(to)?.owner() == holder).then(|| ways(records, to))
    });
    let mut all: Vec<String> = next
        .flatten()
        .map(|way| format!("{name} > {way}"))
        .collect();
    if all.is_empty() {
        all.push(name);
    }
    all.sort();
    all
}
