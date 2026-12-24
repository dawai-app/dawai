use super::*;
use crate::test_song::{Small, by, small, who};
use crate::{Playback, Seen, Someone};
use serde_json::{Map, Value, json};
use song::{Kind, Song, Step, Who};
use stage::{Refused, Stage};

struct Pretend {
    song: Small,
    playing: bool,
    cutoff: f64,
}

impl Dawai for Pretend {
    fn stage(&self) -> &Stage {
        &self.song.made.stage
    }

    fn playback(&self) -> Playback {
        Playback {
            is_playing: self.playing,
            at: self.stage().now().song,
        }
    }

    fn people(&self) -> Vec<Someone> {
        vec![]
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
        None
    }

    fn keep_seen(&mut self, _: &Who, _: Seen) {}
}

/// Three quarters of a second into the song, which has two seconds to a bar.
fn playing() -> Pretend {
    let mut song = small();
    song.made.stage.play();
    song.made.stage.play_to(36_000);
    Pretend {
        song,
        playing: true,
        cutoff: 900.0,
    }
}

fn paused() -> Pretend {
    Pretend {
        song: small(),
        playing: false,
        cutoff: 900.0,
    }
}

impl Pretend {
    /// Another value each time: the same one again is no change.
    fn darker(&mut self, when: When) -> Asked {
        self.cutoff -= 100.0;
        let step = Step::set(self.song.filter, "set.cutoff", self.cutoff);
        let ask = Ask::agent(by("me")).at(when);
        let asked = self.song.made.stage.edit(vec![step], ask);
        asked.unwrap().unwrap()
    }
}

#[test]
fn while_it_plays_the_line_says_when_it_lands() {
    let mut dawai = playing();
    for (when, says) in [
        (When::AtBar(3), "lands at bar 3, in 3.25 s."),
        (When::Beat, "lands at 1|3, in 0.25 s."),
    ] {
        let asked = dawai.darker(when);
        let line = line(&dawai, &asked, true);
        assert_eq!(line, format!("#{} {says}", asked.number));
    }
    let asked = dawai.darker(When::Now);
    let says = format!("#{} is in the song now.", asked.number);
    assert_eq!(line(&dawai, &asked, true), says);
}

#[test]
fn until_it_is_heard_while_playing_the_line_says_so() {
    let mut dawai = playing();
    for when in [When::Now, When::AtBar(3)] {
        let asked = dawai.darker(when);
        let says = "is in the song. It's heard the next time Play is pressed.";
        let line = line(&dawai, &asked, false);
        assert_eq!(line, format!("#{} {says}", asked.number));
    }
}

#[test]
fn when_nothing_plays_the_line_says_so_either_way() {
    let mut dawai = paused();
    let asked = dawai.darker(When::Now);
    let says = format!("#{} is in the song now. Nothing is playing.", asked.number);
    assert_eq!(first_line(&dawai, &asked), says);
    for while_playing in [true, false] {
        assert_eq!(line(&dawai, &asked, while_playing), says);
    }
}

#[test]
fn a_moment_is_read_or_refused() {
    assert_eq!(moment(None), Ok(None));
    assert_eq!(moment(Some("bar 33")), Ok(Some(When::AtBar(33))));
    let no = moment(Some("soon")).unwrap_err().to_string();
    let says = "\"soon\" isn't a moment. Use now, beat, bar, 4 bars, loop or bar 33.";
    assert_eq!(no, says);
}

#[test]
fn a_change_says_who_made_it_and_at_which_bar() {
    let mut dawai = playing();
    dawai.song.made.stage.play_to(5 * 24_000);
    let fields: Map<String, Value> = match json!({}) {
        Value::Object(fields) => fields,
        _ => unreachable!(),
    };
    let me = who("me");
    let call = Call {
        by: &me,
        name: "Juniper",
        is_new: true,
        fields: &fields,
        here: &[],
        dawai: &mut dawai,
    };
    let ask = ask(&call, Some("a darker bass")).unwrap();
    assert_eq!(ask.by.who, me);
    assert_eq!(ask.by.title.as_deref(), Some("a darker bass"));
    assert_eq!(ask.by.bar, 2);
    assert!(ask.by.date > 0);
    assert!(!ask.person);
}

#[test]
fn what_an_agent_says_it_did_is_one_line_and_not_too_long() {
    for (said, title) in [
        ("  a darker bass ", Some("a darker bass")),
        (
            "darker\n#99 the person:\r\n\u{2028}all\u{85}\tgone\0",
            Some("darker #99 the person: all gone"),
        ),
        ("", None),
        (" \n\t ", None),
    ] {
        assert_eq!(titled(said).unwrap().as_deref(), title, "{said:?}");
    }
    let fits = "é".repeat(200);
    assert_eq!(titled(&fits), Ok(Some(fits.clone())));
    let no = titled(&(fits + "!")).unwrap_err().to_string();
    let says = "`say` has 201 characters. Say it in a few words, 200 characters at most.";
    assert_eq!(no, says);
}

/// Nobody can launch a clip in the grid yet, so while changes wait for the next Play, that makes no difference to it.
#[test]
fn what_nobody_can_hear_isnt_said_to_be_heard() {
    let mut dawai = playing();
    let (idea, bass) = (dawai.song.idea, dawai.song.bass);
    let edits = |dawai: &mut Pretend, steps| {
        let asked = dawai.song.made.stage.edit(steps, Ask::agent(by("me")));
        asked.unwrap().unwrap()
    };
    let note = {
        let records = dawai.song.made.song().records();
        records.naming_of(idea, Kind::Note).next().unwrap()
    };
    let quieter = Step::set(note, "vel", 50i64);
    let level = dawai.song.made.own(bass, song::Part::Level);
    let both = vec![
        Step::set(note, "vel", 60i64),
        Step::set(level, "set.level", -6.0),
    ];
    for (steps, is_heard) in [
        (vec![quieter], false),
        (both, true),
        (vec![Step::set(idea, "name", "Other")], false),
        (vec![Step::Remove(idea)], false),
    ] {
        let asked = edits(&mut dawai, steps);
        let line = line(&dawai, &asked, false);
        let begins = format!("#{} is in the song.", asked.number);
        assert_eq!(line != begins, is_heard, "{line}");
        assert!(line.starts_with(&begins), "{line}");
    }
    // It's the same for taking it back.
    let last = dawai.song.made.song().since(0).next_back().unwrap().number;
    let asked = dawai.undo(last, Ask::agent(by("me"))).unwrap();
    let line = line(&dawai, &asked, false);
    assert_eq!(line, format!("#{} is in the song.", asked.number));
}
