use super::*;
use crate::test_song::{Small, by, quarters, small, who};
use crate::{Dawai, Playback, Seen, Someone};
use serde_json::{Map, json};
use song::{Id, Kind, Step};
use stage::{Ask, Asked, Stage};

/// A paused song. Robin made it, `me` is an agent that has looked, and Fern is another.
struct Pretend {
    song: Small,
    seen: Option<Seen>,
}

impl Dawai for Pretend {
    fn stage(&self) -> &Stage {
        &self.song.made.stage
    }

    fn playback(&self) -> Playback {
        Playback {
            is_playing: false,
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

    fn new_id(&mut self, kind: Kind) -> Id {
        self.song.made.stage.make_steps(|song| song.new_id(kind))
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.song.made.stage.edit(steps, ask)
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.song.made.stage.undo(number, ask)
    }

    fn take_seen(&mut self, _: &Who) -> Option<Seen> {
        self.seen.take()
    }

    fn keep_seen(&mut self, _: &Who, seen: Seen) {
        self.seen = Some(seen);
    }
}

impl Pretend {
    fn new() -> Pretend {
        let song = small();
        let seen = Some(Seen::from_now(song.made.song()));
        Pretend { song, seen }
    }

    fn cutoff(&mut self, to: f64, name: &str) -> u64 {
        let filter = self.song.filter;
        self.song.made.set(filter, "set.cutoff", to, name)
    }

    fn is(&self) -> Option<f64> {
        let records = self.song.made.song().records();
        records.value(self.song.filter, "set.cutoff")?.number()
    }

    /// What the agent reads.
    fn undoes(&mut self, fields: Value) -> String {
        let fields: Map<String, Value> = fields.as_object().unwrap().clone();
        let mut call = Call {
            by: &who("me"),
            name: "Juniper",
            fields: &fields,
            here: &[],
            dawai: self,
        };
        match undo(&mut call) {
            Ok(text) => text,
            Err(refusal) => refusal.to_string(),
        }
    }
}

#[test]
fn it_goes_back_one_more_each_time_and_can_bring_back() {
    let mut song = Pretend::new();
    let first = song.cutoff(400.0, "me");
    let second = song.cutoff(900.0, "me");
    let undo = second + 1;
    let begins = format!("#{undo} is in the song now. Nothing is playing.\nundid #{second}: ");
    let said = song.undoes(json!({}));
    assert!(said.starts_with(&begins), "{said}");
    // With ordinary spaces, and what it did.
    assert!(
        said.ends_with("900 Hz → 400 Hz") && !said.contains('\u{a0}'),
        "{said}"
    );
    assert_eq!(song.is(), Some(400.0));
    let said = song.undoes(json!({}));
    assert!(said.contains(&format!("\nundid #{first}: ")), "{said}");
    assert_eq!(song.is(), Some(1000.0));
    let said = song.undoes(json!({}));
    assert_eq!(
        said,
        "You have no edits to undo in this song. `undo` only takes back your own."
    );

    // Bringing the first back, by the number of what undid it.
    let said = song.undoes(json!({"change": undo + 1}));
    assert!(
        said.contains(&format!("\nbrought back #{first}: ")),
        "{said}"
    );
    assert_eq!(song.is(), Some(400.0));
    song.undoes(json!({}));
    assert_eq!(song.is(), Some(1000.0));
}

#[test]
fn what_someone_else_changed_since_is_named_and_counts_as_seen() {
    let mut song = Pretend::new();
    let mine = song.cutoff(900.0, "me");
    let theirs = song.cutoff(1200.0, "Robin");
    let filter = song.song.filter;
    let unseen = |song: &Pretend| {
        let made = song.song.made.song();
        let seen = song.seen.as_ref().unwrap();
        seen.unseen(made, &who("me"), filter, "set.cutoff")
            .is_some()
    };
    assert!(unseen(&song));
    let said = song.undoes(json!({}));
    let begins = format!(
        "Nothing was undone, because of what's been done since #{mine}:\n  #{theirs} Robin: changed "
    );
    assert!(said.starts_with(&begins), "{said}");
    let ends = "\nNot all of that is yours to undo. To change how it is now, use `edit`.";
    assert!(said.ends_with(ends), "{said}");
    assert!(!unseen(&song) && song.is() == Some(1200.0));
}

#[test]
fn what_it_changed_itself_since_is_to_be_undone_first() {
    let mut song = Pretend::new();
    let first = song.cutoff(900.0, "me");
    let second = song.cutoff(1200.0, "me");
    let said = song.undoes(json!({"change": first}));
    assert!(
        said.contains(&format!("\n  #{second} Juniper (you): changed ")),
        "{said}"
    );
    let ends = format!("\nUndo #{second} first: {{\"change\": {second}}}.");
    assert!(said.ends_with(&ends), "{said}");
}

#[test]
fn whats_not_its_own_or_not_there_is_refused() {
    let mut song = Pretend::new();
    let theirs = song.cutoff(900.0, "Fern");
    assert_eq!(
        song.undoes(json!({"change": theirs})),
        format!(
            "#{theirs} is Fern's, and `undo` only takes back your own edits. To change how it is now, use `edit`."
        )
    );
    for number in [999, 0, -1] {
        let said = format!(
            "#{number} isn't an edit in this song. Without `change`, `undo` takes back your last one."
        );
        assert_eq!(song.undoes(json!({"change": number})), said);
    }
}

#[test]
fn whats_already_undone_says_by_whom_and_is_skipped() {
    let mut song = Pretend::new();
    let first = song.cutoff(900.0, "me");
    song.undoes(json!({}));
    let undo = first + 1;
    assert_eq!(
        song.undoes(json!({"change": first})),
        format!(
            "#{first} is already undone. To bring it back, undo #{undo}: {{\"change\": {undo}}}."
        )
    );
    let kept = song.cutoff(500.0, "me");
    let level = song.song.voice;
    let second = song.song.made.set(level, "set.release", 50.0, "me");
    let theirs = song
        .song
        .made
        .stage
        .undo(second, Ask::person(by("Robin")))
        .unwrap()
        .number;
    assert_eq!(
        song.undoes(json!({"change": second})),
        format!(
            "#{second} is already undone, by Robin in #{theirs}. If it should come back, ask Robin, or make the edit again."
        )
    );
    let said = song.undoes(json!({}));
    assert!(said.contains(&format!("\nundid #{kept}: ")), "{said}");
}

#[test]
fn something_added_since_is_named_too() {
    let mut song = Pretend::new();
    let bass = song.song.bass;
    let clip = song
        .song
        .made
        .stage
        .make_steps(|song| song.new_id(Kind::Clip));
    let fields = [
        ("in", bass.into()),
        ("name", "Breath".into()),
        ("at", quarters(64.0)),
        ("for", quarters(16.0)),
        ("loop", quarters(16.0)),
        ("from", quarters(0.0)),
    ];
    let mine = song
        .song
        .made
        .edit(vec![Step::make(clip, fields)], "me")
        .number;
    let note: Id = song.song.made.note(clip, 0.0, 40);
    let said = song.undoes(json!({"change": mine}));
    let made = song.song.made.song().made_by(note).unwrap().number;
    assert!(said.contains(&format!("\n  #{made} Robin: ")), "{said}");
    assert!(song.song.made.song().records().get(clip).is_some());
}

#[test]
fn more_than_can_be_listed_says_so() {
    for name in ["me", "Robin"] {
        let mut song = Pretend::new();
        let bass = song.song.bass;
        let made = &mut song.song.made;
        let clip = made.stage.make_steps(|song| song.new_id(Kind::Clip));
        let fields = [
            ("in", bass.into()),
            ("name", "Breath".into()),
            ("at", quarters(64.0)),
            ("for", quarters(16.0)),
            ("loop", quarters(16.0)),
            ("from", quarters(0.0)),
        ];
        let mine = made.edit(vec![Step::make(clip, fields)], "me").number;
        for at in 0..12 {
            let note = made.stage.make_steps(|song| song.new_id(Kind::Note));
            let fields = [
                ("in", clip.into()),
                ("at", quarters(at.into())),
                ("pitch", 40i64.into()),
                ("len", quarters(0.5)),
                ("vel", 96i64.into()),
            ];
            made.edit(vec![Step::make(note, fields)], name);
        }
        let said = song.undoes(json!({"change": mine}));
        let ends = "\n  and 2 more\nThat's more than can be listed here. To change how it is now, use `edit`.";
        assert!(said.ends_with(ends), "{said}");
    }
}
