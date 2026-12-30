use super::*;
use crate::test_song::{Small, by, quarters, small, who};
use crate::{Dawai, Playback, Seen, Someone};
use serde_json::{Map, json};
use song::{By, Id, Kind, Step};
use stage::{Ask, Asked, Stage, When};

/// A song that's paused unless a test plays it. Robin made it, `me` is an agent that has looked, and Fern is another.
struct Pretend {
    song: Small,
    seen: Option<Seen>,
    is_playing: bool,
}

impl Dawai for Pretend {
    fn stage(&self) -> &Stage {
        &self.song.made.stage
    }

    fn playback(&self) -> Playback {
        Playback {
            is_playing: self.is_playing,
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

    fn works(&mut self, _: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        Err("nothing slow is done here".into())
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
}

impl Pretend {
    fn new() -> Pretend {
        let song = small();
        let seen = Some(Seen::from_now(song.made.song()));
        Pretend {
            song,
            seen,
            is_playing: false,
        }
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
            is_new: true,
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

impl Pretend {
    fn new_id(&mut self, kind: Kind) -> Id {
        let stage = &mut self.song.made.stage;
        stage.make_steps(|song| song.new_id(kind))
    }

    /// A clip of the agent's own, and the change that made it.
    fn clip(&mut self) -> (Id, u64) {
        let bass = self.song.bass;
        let clip = self.new_id(Kind::Clip);
        let fields = [
            ("in", bass.into()),
            ("name", "Breath".into()),
            ("at", quarters(64.0)),
            ("for", quarters(16.0)),
            ("loop", quarters(16.0)),
            ("from", quarters(0.0)),
        ];
        let made = self.song.made.edit(vec![Step::make(clip, fields)], "me");
        (clip, made.number)
    }

    fn notes(&mut self, clip: Id, at: &[i32], name: &str) -> (Vec<Id>, u64) {
        let ids: Vec<Id> = at.iter().map(|_| self.new_id(Kind::Note)).collect();
        let make = |(id, at): (&Id, &i32)| {
            let fields = [
                ("in", clip.into()),
                ("at", quarters((*at).into())),
                ("pitch", 40i64.into()),
                ("len", quarters(0.5)),
                ("vel", 96i64.into()),
            ];
            Step::make(*id, fields)
        };
        let steps = ids.iter().zip(at).map(make).collect();
        let made = self.song.made.edit(steps, name);
        (ids, made.number)
    }
}

#[test]
fn with_several_in_the_way_it_says_which_goes_first_and_each_change_once() {
    let mut song = Pretend::new();
    let (clip, mine) = song.clip();
    let (_, two) = song.notes(clip, &[0, 1], "me");
    let (_, last) = song.notes(clip, &[2], "me");
    let said = song.undoes(json!({"change": mine}));
    // Two notes, and one line.
    assert_eq!(said.matches(&format!("\n  #{two} ")).count(), 1, "{said}");
    let ends = format!("\nUndo #{last} first: {{\"change\": {last}}}.");
    assert!(said.ends_with(&ends), "{said}");
    // It works, in that order.
    for number in [last, two, mine] {
        let said = song.undoes(json!({"change": number}));
        assert!(said.contains(&format!("\nundid #{number}: ")), "{said}");
    }
    assert!(song.song.made.song().records().get(clip).is_none());

    // One of somebody else's is enough for another way.
    let (clip, mine) = song.clip();
    song.notes(clip, &[0], "Robin");
    song.notes(clip, &[1], "me");
    let said = song.undoes(json!({"change": mine}));
    let ends = "\nNot all of that is yours to undo. To change how it is now, use `edit`.";
    assert!(said.ends_with(ends), "{said}");
}

/// What somebody calls their change doesn't say what's in the way.
#[test]
fn a_refusal_says_in_dawais_words_what_was_changed_since() {
    let mut song = Pretend::new();
    song.cutoff(900.0, "me");
    let step = Step::set(song.song.filter, "set.cutoff", 1200.0);
    let theirs = By {
        title: Some("a bit warmer".into()),
        ..by("Fern")
    };
    let edit = song.song.made.stage.edit(vec![step], Ask::agent(theirs));
    let number = edit.unwrap().unwrap().number;
    let said = song.undoes(json!({}));
    assert!(
        said.contains(&format!("\n  #{number} Fern: changed ")) && !said.contains("warmer"),
        "{said}"
    );
}

#[test]
fn only_what_a_refusal_names_counts_as_seen() {
    let mut song = Pretend::new();
    let (clip, mine) = song.clip();
    let (notes, named) = song.notes(clip, &[0], "Robin");
    let later = song.song.made.set(notes[0], "vel", 50i64, "Fern");
    let said = song.undoes(json!({"change": mine}));
    assert!(said.contains(&format!("\n  #{named} Robin: ")), "{said}");
    let unseen = |song: &Pretend, field| {
        let seen = song.seen.as_ref().unwrap();
        let change = seen.unseen(song.song.made.song(), &who("me"), notes[0], field);
        change.map(|change| change.number)
    };
    let names_later = said.contains(&format!("\n  #{later} "));
    assert_eq!(unseen(&song, "vel").is_none(), names_later, "{said}");
    assert_eq!(unseen(&song, "pitch"), None);
}

/// While the song plays the first line says when it lands, which sounds as if it will be heard.
#[test]
fn what_is_undone_in_the_grid_says_that_nobody_hears_it() {
    let mut song = Pretend::new();
    song.song.made.stage.play();
    song.song.made.stage.play_to(36_000);
    song.is_playing = true;
    let (idea, answer) = (song.song.idea, song.song.answer);
    let first_note = |song: &Pretend, clip| {
        let records = song.song.made.song().records();
        records.naming_of(clip, Kind::Note).next().unwrap()
    };
    let (silent, heard) = (first_note(&song, idea), first_note(&song, answer));
    song.song.made.set(silent, "vel", 50i64, "me");
    let said = song.undoes(json!({}));
    let ends = "\nBass/Idea is in Row 1, so it isn't heard until it's launched";
    assert!(said.ends_with(ends), "{said}");
    // And bringing it back.
    let last = song.song.made.song().since(0).next_back().unwrap().number;
    let said = song.undoes(json!({"change": last}));
    assert!(
        said.contains("brought back") && said.ends_with(ends),
        "{said}"
    );

    // Several are one line.
    let (bass, row) = (song.song.bass, song.song.row);
    let pads = song.song.made.track("Keys", 4.0);
    let other = song.song.made.grid_clip(pads, "Other", row);
    let both = [idea, other].map(|clip| Step::set(clip, "name", "New"));
    song.song.made.edit(both.into(), "me");
    let said = song.undoes(json!({}));
    let ends = " and 1 more are in the grid, so they aren't heard until they're launched";
    assert!(said.ends_with(ends), "{said}");

    // On the timeline nothing is said, also when a node of the same track is undone.
    song.song.made.set(heard, "vel", 50i64, "me");
    assert!(!song.undoes(json!({})).contains("launched"));
    let level = song.song.made.own(bass, song::Part::Level);
    song.song.made.set(level, "set.level", -9.0, "me");
    assert!(!song.undoes(json!({})).contains("launched"));
}

#[test]
fn an_edit_that_was_still_waiting_is_never_heard() {
    let mut song = Pretend::new();
    song.song.made.stage.play();
    let darker = |song: &mut Pretend, bar| {
        let step = Step::set(song.song.filter, "set.cutoff", 400.0);
        let ask = Ask::agent(by("me")).at(When::AtBar(bar));
        let asked = song.song.made.stage.edit(vec![step], ask);
        asked.unwrap().unwrap().number
    };
    let number = darker(&mut song, 3);
    let says = format!("\n#{number} was still waiting, so it's never heard.\n");
    let said = song.undoes(json!({}));
    assert!(said.contains(&says), "{said}");
    // Undone later than it lands, it's heard until then.
    darker(&mut song, 3);
    let said = song.undoes(json!({"when": "bar 5"}));
    assert!(!said.contains("never heard"), "{said}");
    // One that the song would have ended before.
    let number = darker(&mut song, 40);
    let says = format!("\n#{number} was still waiting, so it's never heard.\n");
    let said = song.undoes(json!({}));
    assert!(said.contains(&says), "{said}");
}
