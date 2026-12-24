use super::*;
use crate::test_song::{Small, by, small, who};
use crate::{Dawai, Playback, Seen, Someone};
use serde_json::{Map, json};
use song::{By, Id, Kind, Song, Step, Who};
use stage::{Ask, Asked, Cancelled, OnTrack, Stage, When};

mod looping;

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
        self.song.made.stage.cue(title, acts, ask)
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

    fn told(&mut self, who: &Who) -> Vec<(u64, Told)> {
        let news = self.song.made.stage.take_news().into_iter();
        let mine = news.filter(|news| news.to == *who);
        mine.map(|news| (news.number, news.what)).collect()
    }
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
            json!({"do": [{"stop": true}, {"launch": "bass@1"}]}),
            "Bass/Answer is on the song's timeline, and only clips in the grid can be launched. To hear it, go there: {\"play\": \"1|1\"}",
        ),
        (
            json!({"do": [{"launch": "bass"}]}),
            "Bass is a track. Launch one of its clips in the grid: Bass/Idea",
        ),
        (
            json!({"do": [{"back": "bass/filter.cutoff"}]}),
            "bass/filter.cutoff is a setting, and only tracks can be given back so far. ",
        ),
        (
            json!({"do": [{"launch": "pads"}]}),
            "Pads has no clips in the grid. ",
        ),
        (
            json!({"do": [{"stop": "bass/idea"}]}),
            "Bass/Idea is a clip, and only a whole track can be stopped. Use {\"stop\": \"bass\"}",
        ),
        (
            json!({"do": [{"back": "row 1"}]}),
            "Row 1 is a row, and only tracks can be given back. ",
        ),
        (
            json!({"do": [{"back": "main"}]}),
            "Master is all tracks together. Use {\"back\": true} for every track",
        ),
        (
            json!({"do": [{"launch": 1}]}),
            "`launch` takes the name of a clip or a row. ",
        ),
        (
            json!({"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}),
            "`ramp` isn't there yet. ",
        ),
        (
            json!({"do": [{"stop": "bass/filter"}]}),
            "`stop` takes a track or true. ",
        ),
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

#[test]
fn a_clip_and_a_row_are_launched_and_tracks_stopped_and_given_back() {
    let mut song = playing();
    let (bass, idea) = (song.song.bass, song.song.idea);
    let plays = |song: &Pretend| {
        let all = song.stage().tracks().into_iter();
        let mut all = all.filter(|line| line.track == bass);
        all.next().unwrap().plays
    };
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}]}));
    let says = "lands at bar 2, in 1.5 s: launch Bass/Idea.";
    assert_eq!(after_number(&said), says);
    song.song.made.stage.play_to(96_001);
    assert!(matches!(plays(&song), OnTrack::Clip { clip, .. } if clip == idea));
    let said = song.cues(json!({"do": [{"launch": "row 1"}], "when": "now"}));
    let says = "is done: launch Row 1. Pads and Reverb have no clip in Row 1, so they go on as they were. Bass/Idea was playing already, so it begins again.";
    assert_eq!(after_number(&said), says);
    song.cues(json!({"do": [{"stop": "bass"}], "when": "now"}));
    assert!(matches!(plays(&song), OnTrack::Nothing { .. }));
    let again = song.cues(json!({"do": [{"stop": "bass"}]}));
    assert_eq!(again, "Bass is stopped already, so nothing was done.");
    let said = song.cues(json!({"do": [{"back": true}], "when": "now"}));
    let says = "is done: give every track back to the song.";
    assert_eq!(after_number(&said), says);
    assert_eq!(plays(&song), OnTrack::Timeline);
    let again = song.cues(json!({"do": [{"back": true}]}));
    let says = "Every track plays the song already, so nothing was done.";
    assert_eq!(again, says);
    let both = song.cues(json!({"do": [{"back": "pads"}, {"stop": "bass"}], "when": "now"}));
    assert!(both.ends_with(". Pads played the song already."), "{both}");
}

/// The last one counts, whoever asked for it.
/// In First song a section, a row and the final mix are called Main.
#[test]
fn a_row_counts_before_what_cannot_be_launched() {
    let mut song = playing();
    let records = song.song.made.song().records();
    let row = records.of(Kind::Row).next().unwrap().0;
    song.song
        .made
        .edit(vec![Step::set(row, "name", "Main")], "Robin");
    let said = song.cues(json!({"do": [{"launch": "main"}]}));
    assert!(said.contains(": launch Main. "), "{said}");
}

#[test]
fn who_launches_last_is_told_whose_launch_goes() {
    let mut song = playing();
    let idea = song.song.idea;
    let launch = vec![Act::Launch { clip: idea }];
    let ferns = Ask::agent(by("Fern"));
    song.cue("launch Bass/Idea", launch, ferns).unwrap();
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}]}));
    let ends = " Fern's launch of Bass/Idea for the same moment won't happen.";
    assert!(said.ends_with(ends), "{said}");
}

#[test]
fn a_launch_while_nothing_plays_waits_for_play() {
    let mut song = paused();
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}]}));
    let says = format!("is waiting: launch Bass/Idea. {WAITS_FOR_PLAY}");
    assert_eq!(after_number(&said), says);
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}, {"play": true}]}));
    let says = format!("is done. It plays from 1|1. {SILENT}");
    assert_eq!(after_number(&said), says);
}
