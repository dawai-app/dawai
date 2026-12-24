use super::*;
use crate::test_song::{Small, by, small, who};
use crate::{Dawai, Playback, Seen, Someone};
use serde_json::{Map, json};
use song::{By, Id, Song, Step, Who};
use stage::{Ask, Asked, Cancelled, Stage, When};

/// Two seconds a bar, and 48,000 samples a second. `me` is an agent, and Fern another.
struct Pretend {
    song: Small,
    is_wanted: bool,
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
        vec![Someone {
            who: who("Fern"),
            name: "Fern".into(),
            before: vec![],
            is_person: false,
        }]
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

    fn is_wanted(&self) -> bool {
        self.is_wanted
    }

    fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        self.song.made.stage.cue(title, &[], acts, ask)
    }

    fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.song.made.stage.cancel(number, by)
    }

    fn is_loaded(&self, _: Id) -> bool {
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

impl Pretend {
    /// What the agent reads.
    fn cues(&mut self, fields: Value) -> String {
        let fields: Map<String, Value> = fields.as_object().unwrap().clone();
        let mut call = Call {
            by: &who("me"),
            name: "Juniper",
            is_new: true,
            fields: &fields,
            here: &[],
            dawai: self,
        };
        match cue(&mut call) {
            Ok(text) => text,
            Err(refusal) => refusal.to_string(),
        }
    }

    fn turns(&mut self, name: &str) -> u64 {
        let step = Step::set(self.song.filter, "set.cutoff", 400.0);
        let ask = Ask::agent(by(name)).at(When::Bar);
        let asked = self.song.made.stage.edit(vec![step], ask);
        asked.unwrap().unwrap().number
    }

    fn waits(&self) -> usize {
        self.stage().waiting().len()
    }
}

fn paused() -> Pretend {
    Pretend {
        song: small(),
        is_wanted: false,
    }
}

/// Half a second into the song, and the person hears it.
fn playing() -> Pretend {
    let mut song = small();
    song.made.stage.play();
    song.made.stage.play_to(24_000);
    Pretend {
        song,
        is_wanted: true,
    }
}

/// Without the number it begins with.
fn after_number(said: &str) -> &str {
    said.split_once(' ').unwrap().1
}

#[test]
fn play_starts_at_once_and_says_that_nobody_hears_it() {
    let mut song = paused();
    let said = song.cues(json!({"do": [{"play": "3|1"}], "when": "bar 9"}));
    assert_eq!(
        after_number(&said),
        format!("is done. It plays from 3|1. Nothing was playing, so it didn't wait. {SILENT}")
    );
    assert!(song.stage().is_playing());
    let said = song.cues(json!({"do": [{"play": true}]}));
    assert_eq!(
        said,
        format!("It plays already, so nothing was done. {SILENT}")
    );
}

/// While they hear it nothing has to be said, but a stop ends that.
#[test]
fn it_says_so_unless_the_person_is_hearing_it() {
    let mut song = playing();
    let now = |what: Value| json!({"do": [what], "when": "now"});
    let said = song.cues(now(json!({"stop": true})));
    let says = format!("is done. It has stopped at 1|2. {STAYS_SILENT}");
    assert_eq!(after_number(&said), says);
    song.is_wanted = false;
    let said = song.cues(now(json!({"play": true})));
    assert!(said.ends_with(SILENT), "{said}");
    song.is_wanted = true;
    let said = song.cues(now(json!({"play": "2|1"})));
    assert_eq!(after_number(&said), "is done. It plays from 2|1.");
}

#[test]
fn a_jump_and_a_stop_wait_for_the_bar() {
    let mut song = playing();
    let said = song.cues(json!({"do": [{"play": "3|1"}]}));
    assert_eq!(
        after_number(&said),
        "lands at bar 2, in 1.5 s: play from 3|1."
    );
    let said = song.cues(json!({"do": [{"stop": true}], "when": "4 bars"}));
    assert_eq!(
        after_number(&said),
        format!("lands at bar 5, in 7.5 s: stop the music. {STAYS_SILENT}")
    );
    assert_eq!(song.waits(), 2);
    song.song.made.stage.play_to(96_001);
    assert_eq!(song.playback().at.0, 2 * 3840 + 1);
}

#[test]
fn what_makes_no_difference_is_said_and_not_refused() {
    let said = playing().cues(json!({"do": [{"play": true}]}));
    assert_eq!(said, "It plays already, so nothing was done.");
    let said = paused().cues(json!({"do": [{"stop": true}]}));
    assert_eq!(said, "Nothing is playing, so there was nothing to stop.");
}

#[test]
fn an_agent_cancels_only_its_own() {
    let mut song = playing();
    song.cues(json!({"do": [{"stop": true}]}));
    let stop = song.stage().waiting()[0].number;
    let said = song.cues(json!({"do": [{"cancel": stop}]}));
    let says = format!("#{stop} is cancelled, so it never happens: stop the music.");
    assert_eq!(said, says);
    assert_eq!(song.waits(), 0);
    let said = song.cues(json!({"do": [{"cancel": stop}]}));
    assert!(
        said.starts_with(&format!("#{stop} isn't waiting. ")),
        "{said}"
    );

    let own = song.turns("me");
    let said = song.cues(json!({"do": [{"cancel": own}]}));
    let undo = song.stage().song().since(0).next_back().unwrap().number;
    let back = format!("To bring it back, `undo` #{undo}: {{\"change\": {undo}}}.");
    assert!(said.ends_with(&back), "{said}");
    let said = song.cues(json!({"do": [{"cancel": own}]}));
    assert!(said.contains("isn't waiting any more"), "{said}");

    let ferns = song.turns("Fern");
    let said = song.cues(json!({"do": [{"cancel": ferns}]}));
    let says = format!("#{ferns} is Fern's, and `cancel` only takes back your own. ");
    assert!(said.starts_with(&says), "{said}");
    assert_eq!(song.waits(), 1);
}

#[test]
fn what_cant_be_done_is_refused_before_anything_waits() {
    for (fields, says) in [
        (json!({"do": []}), "`do` is empty. "),
        (
            json!({"do": [{"stop": true}, {"launch": "bass/Answer"}]}),
            "`launch` isn't there yet. So far `cue` takes ",
        ),
        (
            json!({"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}),
            "`ramp` isn't there yet. ",
        ),
        (json!({"do": [{"stop": "bass"}]}), "`stop` can only stop "),
        (
            json!({"do": [{"play": 17}]}),
            "`play` takes true or a place. ",
        ),
        (
            json!({"do": [{"stop": true, "when": "4 bars"}]}),
            "`when` goes beside `do`, not in it",
        ),
        (json!({"do": [{"play": "0|1"}]}), ""),
        (json!({"do": [{"jump": "17|1"}]}), "`cue` has no \"jump\". "),
        (
            json!({"do": [{"play": true, "stop": true}]}),
            "Each part of `do` is one action. ",
        ),
        (
            json!({"do": [{"cancel": 1}], "when": "bar"}),
            "`cancel` happens at once",
        ),
        (
            json!({"do": [{"cancel": 1}, {"stop": true}]}),
            "`cancel` happens at once",
        ),
        (
            json!({"do": [{"stop": true}], "when": "soon"}),
            "\"soon\" isn't a moment. ",
        ),
        (
            json!({"do": [{"stop": true}], "when": "bar 1"}),
            "Bar 1 has already gone by. ",
        ),
    ] {
        let mut song = playing();
        let said = song.cues(fields.clone());
        assert!(
            said.starts_with(says) && !said.contains('#'),
            "{fields}: {said}"
        );
        assert_eq!(song.waits(), 0, "{fields}");
    }
}
