use super::*;
use crate::test_song::{Small, by, quarters, small, who};
use crate::{Dawai, Playback, Seen, Someone};
use serde_json::{Map, json};
use song::{By, Id, Kind, Song, Step, Who};
use stage::{Ask, Asked, Cancelled, OnTrack, Stage, StoppedAgents, Taker, When};
use time::Ticks;

mod adding;
mod became;
mod in_step;
mod looping;
mod players;
mod soloing;
mod still_heard;
mod stopping_agents;
mod tempo;

/// Two seconds a bar, and 48,000 samples a second. `me` is an agent, and Fern another.
struct Pretend {
    song: Small,
    is_wanted: bool,
    /// No window is open, so what's wanted ends when the music stops.
    only_this_time: bool,
    no_sound: Option<String>,
    has_window: bool,
    /// Something may still ring.
    rings: bool,
    /// Why every cue is refused, for what the stage itself has no way to refuse here.
    cant_cue: Option<&'static str>,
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

    fn is_wanted_after_a_stop(&self) -> bool {
        self.is_wanted && !self.only_this_time
    }

    fn is_person_here(&self) -> bool {
        self.has_window
    }

    fn lets_go(&mut self) -> bool {
        assert!(
            !self.stage().is_playing(),
            "a stop that's asked for while it plays cuts nothing"
        );
        std::mem::take(&mut self.rings)
    }

    fn no_sound(&self) -> Option<String> {
        self.no_sound.clone()
    }

    fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        if let Some(wrong) = self.cant_cue {
            let fix = "Try later".into();
            return Err(Refused::Stage {
                wrong: wrong.into(),
                fix,
            });
        }
        self.song.made.stage.cue(title, acts, ask)
    }

    fn cancel(&mut self, number: u64, by: By) -> Result<Cancelled, Refused> {
        self.song.made.stage.cancel(number, by)
    }

    fn stop_agents(&mut self, by: By) -> Result<StoppedAgents, Refused> {
        let is_silent = !self.is_wanted;
        self.song.made.stage.stop_agents(by, is_silent)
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
        // As if it had just looked, so that an edit isn't refused.
        Some(Seen::from_now(self.song.made.song()))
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
        only_this_time: false,
        no_sound: None,
        has_window: true,
        rings: false,
        cant_cue: None,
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
        only_this_time: false,
        no_sound: None,
        has_window: true,
        rings: true,
        cant_cue: None,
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
    // Nobody can press anything in a window that isn't there.
    song.has_window = false;
    let said = song.cues(json!({"do": [{"play": true}]}));
    assert!(said.ends_with(SILENT_WITHOUT_A_WINDOW), "{said}");
}

/// A play that starts the music always says whether it's heard. An agent's stop doesn't change that, only the person does.
#[test]
fn a_play_says_whether_the_person_hears_it() {
    let mut song = playing();
    let now = |what: Value| json!({"do": [what], "when": "now"});
    let said = song.cues(now(json!({"stop": true})));
    assert_eq!(after_number(&said), "is done. It has stopped at 1|2.");
    let said = song.cues(json!({"do": [{"play": true}]}));
    let says = format!("is done. It plays from 1|2. {HEARD}");
    assert_eq!(after_number(&said), says);
    // They hear it already, so a jump has nothing to add.
    let said = song.cues(now(json!({"play": "2|1"})));
    assert_eq!(after_number(&said), "is done. It plays from 2|1.");
    song.is_wanted = false;
    let said = song.cues(now(json!({"stop": true})));
    let says = format!("is done. It has stopped at 2|1. {STAYS_SILENT}");
    assert_eq!(after_number(&said), says);
    let said = song.cues(json!({"do": [{"play": true}]}));
    assert!(said.ends_with(SILENT), "{said}");
}

#[test]
fn a_play_that_no_speaker_gives_never_says_it_is_heard() {
    let mut song = paused();
    song.is_wanted = true;
    song.no_sound = Some("The sound is off.".into());
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}]}));
    assert!(said.ends_with(WAITS_FOR_PLAY), "{said}");
    let said = song.cues(json!({"do": [{"play": true}]}));
    let says = "is done. It plays from 1|1. It plays, but no sound comes out. The sound is off.";
    assert_eq!(after_number(&said), says);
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
        "lands at bar 5, in 7.5 s: stop the music."
    );
    song.only_this_time = true;
    let said = song.cues(json!({"do": [{"stop": true}], "when": "bar 9"}));
    assert!(said.ends_with(STAYS_SILENT), "{said}");
    assert_eq!(song.waits(), 3);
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
fn a_stop_once_the_song_stands_still_cuts_what_rings() {
    let stop = || json!({"do": [{"stop": true}], "when": "now"});
    let mut song = playing();
    song.cues(stop());
    assert!(song.rings, "the first one lets it ring");
    let said = song.cues(stop());
    let says = "Nothing was playing. Whatever still rang is cut now.";
    assert_eq!(said, says);
    let nothing = "Nothing is playing, so there was nothing to stop.";
    assert_eq!(song.cues(stop()), nothing);
    // Together with something else, too.
    song.rings = true;
    let said = song.cues(json!({"do": [{"stop": true}, {"stop": "bass"}]}));
    assert!(said.contains(" Whatever still rang is cut now."), "{said}");
    // One that waits is for the song that plays, wherever that is by then.
    let mut song = playing();
    for _ in 0..2 {
        song.cues(json!({"do": [{"stop": true}], "when": "bar"}));
    }
    assert_eq!((song.waits(), song.rings), (2, true));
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
            json!({"do": [{"automation_on": "bass/filter.cutoff"}]}),
            "Bass/Filter.cutoff has no automation. To give it back its value in the song, use {\"back\": \"bass/filter.cutoff\"}",
        ),
        (
            json!({"do": [{"automation_on": "row 1"}]}),
            "`automation_on` takes a setting, a track or true. ",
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
            json!({"do": [{"ramp": "energy", "to": "90 %"}]}),
            "`ramp` takes a setting, `to` and `over`. ",
        ),
        (
            json!({"do": [{"ramp": "bass", "to": "90 %", "over": "16 bars"}]}),
            "Bass isn't a setting. ",
        ),
        (
            json!({"do": [{"ramp": "bass/filter.kind", "to": "High", "over": "16 bars"}]}),
            "Bass/Filter.kind can't be moved slowly. ",
        ),
        (
            json!({"do": [{"ramp": "energy", "to": "loud", "over": "16 bars"}]}),
            "Energy can't be \"loud\". ",
        ),
        (
            json!({"do": [{"stop_agents": "now"}]}),
            "`stop_agents` takes true. ",
        ),
        (
            json!({"do": [{"stop_agents": true}, {"play": true}]}),
            "`stop_agents` happens at once, so it can't be together with `when` or anything else. ",
        ),
        (
            json!({"do": [{"stop_agents": true}], "when": "now"}),
            "`stop_agents` happens at once, so it can't be together with `when` or anything else. ",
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
            json!({"do": [{"volume": 0}]}),
            "Volume is how loud dawai is on the person's Mac. ",
        ),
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
    let says = "is done: give every track back to Song.";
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

    let mut song = paused();
    song.is_wanted = true;
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}]}));
    let says = format!("is waiting: launch Bass/Idea. {WAITS_AND_IS_HEARD}");
    assert_eq!(after_number(&said), says);
    let said = song.cues(json!({"do": [{"launch": "bass/idea"}, {"play": true}]}));
    let says = format!("is done. It plays from 1|1. {HEARD}");
    assert_eq!(after_number(&said), says);
}

impl Pretend {
    /// Something sets the filter's cutoff in place of the song.
    fn moves(&mut self, by: Taker, name: &str) {
        let filter = self.song.filter;
        assert!(
            (self.song.made.stage).takes(filter, "cutoff", by, &who(name)),
            "it has no cutoff"
        );
    }

    /// Automation for the cutoff, all along the song.
    fn is_automated(&mut self) {
        let node = self.song.filter;
        let made = &mut self.song.made;
        let fields = [("node", node.into()), ("setting", "cutoff".into())];
        let curve = made.make(Kind::Curve, fields);
        let fields: [(&str, song::Value); 4] = [
            ("in", curve.into()),
            ("at", song::Value::Time(Ticks(0))),
            ("value", 900.0.into()),
            ("then", "hold".into()),
        ];
        made.make(Kind::Point, fields);
    }
}

fn left(value: f64) -> Taker {
    let value = value.into();
    Taker::Left { value }
}

fn held() -> Taker {
    Taker::Hand {
        on: Some(600.0.into()),
        before: None,
        edits: vec![],
    }
}

/// Of Fern's, halfway from 100 to 10,000.
fn on_its_way() -> Taker {
    Taker::Ramp {
        cue: 7,
        from: (Ticks(0), 100.0),
        to: (Ticks(4 * 3_840), 10_000.0),
    }
}

#[test]
fn a_ramp_says_when_it_begins_and_where_it_arrives() {
    let mut song = playing();
    let said = song.cues(json!({"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}));
    let says =
        "lands at bar 2, in 1.5 s: fade Energy to 90 % over 16 bars. It gets there at bar 18.";
    assert_eq!(after_number(&said), says);
    let number = song.stage().waiting()[0].number;
    let said = song.cues(json!({"do": [{"stop": "energy"}]}));
    let says =
        format!("The ramp on Energy hasn't begun yet. Take it back: {{\"cancel\": {number}}}.");
    assert_eq!(said, says);

    // Once something that waits can take the song elsewhere, nobody knows which bar that will be.
    song.cues(json!({"do": [{"loop": "bars 1-4"}]}));
    let said = song.cues(json!({"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}));
    assert!(said.ends_with("over 16 bars."), "{said}");

    // What it takes the setting from, and what's off from then on.
    song.is_automated();
    song.moves(on_its_way(), "Fern");
    let ramp = json!({"ramp": "bass/filter.cutoff", "to": "2000 Hz", "over": "2 beats"});
    let said = song.cues(json!({"do": [ramp]}));
    let ends = "That ends Fern's ramp on Bass/Filter.cutoff. Its automation is off from then on, until {\"automation_on\": \"bass/filter.cutoff\"}.";
    assert!(said.ends_with(ends), "{said}");
    song.moves(held(), "Fern");
    let said = song.cues(json!({"do": [ramp]}));
    assert!(
        said.starts_with("Fern has a hand on Bass/Filter.cutoff right now. "),
        "{said}"
    );

    let said = paused().cues(json!({"do": [ramp]}));
    assert!(said.ends_with(WAITS_FOR_PLAY), "{said}");
}

#[test]
fn stopping_a_ramp_that_is_not_there_never_says_it_was_stopped() {
    let mut song = playing();
    let stop = json!({"do": [{"stop": "bass/filter.cutoff"}], "when": "now"});
    let says = "No ramp is moving Bass/Filter.cutoff, so nothing was done.";
    assert_eq!(song.cues(stop.clone()), says);
    // Also while something waits, and it's only known afterwards.
    song.cues(json!({"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}));
    let said = song.cues(stop.clone());
    let ends = " No ramp was moving Bass/Filter.cutoff.";
    assert!(said.ends_with(ends), "{said}");
    song.moves(on_its_way(), "me");
    let said = song.cues(stop);
    assert!(!said.contains("No ramp"), "{said}");
}

#[test]
fn a_moved_setting_is_given_back_by_what_it_goes_back_to() {
    let now = |what: Value| json!({"do": [what], "when": "now"});
    let back = || now(json!({"back": "bass/filter.cutoff"}));
    let on = || now(json!({"automation_on": "bass/filter.cutoff"}));
    let mut song = playing();
    let already = "Bass/Filter.cutoff is as the song has it already, so nothing was done.";
    assert_eq!(song.cues(back()), already);
    song.moves(left(400.0), "Fern");
    // It has no automation, so that's what `back` is for, and turning all on leaves it.
    let said = song.cues(now(json!({"automation_on": true})));
    assert!(
        said.starts_with("All automation is on already, so nothing was done."),
        "{said}"
    );
    assert!(
        said.contains("{\"back\": \"bass/filter.cutoff\"}"),
        "{said}"
    );
    assert_eq!(song.stage().settings().len(), 1);
    let said = song.cues(back());
    let says = "is done: give Bass/Filter.cutoff back to the song.";
    assert_eq!(after_number(&said), says);
    assert_eq!(song.stage().settings(), []);

    song.is_automated();
    song.moves(left(400.0), "Fern");
    let said = song.cues(back());
    assert!(
        said.starts_with("Bass/Filter.cutoff has automation"),
        "{said}"
    );
    assert!(
        said.ends_with("{\"automation_on\": \"bass/filter.cutoff\"}."),
        "{said}"
    );
    // `back` for all tracks says what it doesn't do.
    let said = song.cues(now(json!({"back": true})));
    assert!(
        said.contains("Every track plays the song already"),
        "{said}"
    );
    assert_eq!(song.stage().settings().len(), 1);
    let said = song.cues(on());
    let says = "is done: re-enable the automation of Bass/Filter.cutoff.";
    assert_eq!(after_number(&said), says);
    let all = song.cues(now(json!({"automation_on": true})));
    assert_eq!(all, "All automation is on already, so nothing was done.");

    // Someone's hand isn't taken off a knob.
    song.moves(held(), "Fern");
    assert!(song.cues(on()).starts_with("Fern has a hand on "));
    let said = song.cues(now(json!({"automation_on": true})));
    let left = "Fern has a hand on Bass/Filter.cutoff right now, so that one stays with them.";
    assert!(said.contains(left), "{said}");
    assert_eq!(song.stage().settings().len(), 1);
}

/// An agent would otherwise take it for heard, and wonder why nothing sounds different.
#[test]
fn an_edit_of_a_moved_setting_says_it_is_not_heard() {
    let mut song = playing();
    song.moves(left(400.0), "Fern");
    let number = song.turns("me");
    let lines = crate::performed::moved(song.stage(), number, &who("me"), &|who| who.to_string());
    let says = "Bass/Filter.cutoff was moved by Fern, so this isn't heard until it's given back. If they agree: cue {\"back\": \"bass/filter.cutoff\"}";
    assert_eq!(lines, [says]);
    song.moves(left(400.0), "me");
    let lines = crate::performed::moved(song.stage(), number, &who("me"), &|who| who.to_string());
    assert!(lines[0].contains("given back: cue {"), "{lines:?}");
    song.cues(json!({"do": [{"back": "bass/filter.cutoff"}]}));
    let lines = crate::performed::moved(song.stage(), number, &who("me"), &|who| who.to_string());
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn where_a_ramp_is_has_no_more_digits_than_say_something() {
    let is = [606.146, 46.2524, -28.4961, 0.0, 15_234.0].map(crate::performed::on_the_way);
    assert_eq!(is, [606.0, 46.3, -28.5, 0.0, 15_200.0]);
}

/// An agent's launch and a person's stop for the same bar and track: the agent reads it with its next reply.
#[test]
fn an_agent_is_told_that_a_person_went_first_on_a_track() {
    for (theirs, did) in [
        (Act::Silence { track: Id::MAIN }, "stopped that track"),
        (Act::Back { track: None }, "gave that track back to Song"),
        (Act::Launch { clip: Id::MAIN }, "launched Bass/Idea"),
    ] {
        let mut song = playing();
        let (bass, idea) = (song.song.bass, song.song.idea);
        let said = song.cues(json!({"do": [{"launch": "bass/idea"}], "when": "bar"}));
        let number: u64 = said[1..].split(' ').next().unwrap().parse().unwrap();
        let theirs = match theirs {
            Act::Silence { .. } => Act::Silence { track: bass },
            Act::Launch { .. } => Act::Launch { clip: idea },
            back => back,
        };
        let ask = Ask::person(by("Fern")).at(When::Bar);
        song.song
            .made
            .stage
            .cue("theirs", vec![theirs], ask)
            .unwrap();
        song.song.made.stage.play_to(96_001);
        let mut all = song.told(&who("me")).into_iter();
        let (of, what) = all.next().unwrap();
        assert_eq!(of, number);
        let fields = Map::new();
        let call = Call {
            by: &who("me"),
            name: "Juniper",
            is_new: false,
            fields: &fields,
            here: &[],
            dawai: &mut song,
        };
        let said = settings::told(&call, number, &what).unwrap();
        let should = format!(
            "#{number} did nothing on Bass: Fern {did} for the same moment, and a person goes first."
        );
        assert_eq!(said, should);
        // Its clip wasn't ready at its own moment, and what's beside it happened.
        let Told::PersonsTrack {
            track, by, does, ..
        } = what
        else {
            panic!("{what:?}");
        };
        let (waited, rest) = (true, true);
        let late = Told::PersonsTrack {
            track,
            by,
            does,
            waited,
            rest,
        };
        let said = settings::told(&call, number, &late).unwrap();
        let ends = format!(
            "{did} while #{number} was still waiting, and a person goes first. The rest of #{number} happened."
        );
        assert!(said.ends_with(&ends), "{said}");
    }
}

/// A track never fails itself, only what's on it.
#[test]
fn a_restart_with_nothing_left_to_do_says_what_was_running() {
    let song = small();
    let records = song.made.stage.song().records();
    let node = song.filter;
    let track = records.track_of(node).unwrap();
    let names = crate::names::Names::new(records);
    let told = |node| {
        let tried = crate::Tried {
            number: 207,
            node,
            at: time::Ticks(0),
            went: vec![],
            once_more: vec![],
        };
        super::restarting::told(&song.made.stage, &tried)
    };
    let (on, one) = (names.name(track), names.name(node));
    let of_track = format!("#207 did nothing: what had failed on {on} was running again already.");
    let of_node = format!("#207 did nothing: {one} was running again already.");
    assert_eq!([told(track), told(node)], [[of_track], [of_node]]);
}

/// By then it needn't be off any more, so nothing says that it is.
#[test]
fn a_node_that_was_started_once_more_is_not_said_to_be_off() {
    let song = small();
    let mut tried = crate::Tried {
        number: 207,
        node: song.filter,
        at: time::Ticks(0),
        went: vec![(song.filter, Some(crate::WhyFailed::NotSound))],
        once_more: vec![],
    };
    let says = super::restarting::told(&song.made.stage, &tried).concat();
    assert!(says.contains("It's switched off."), "{says}");
    tried.once_more = vec![song.filter];
    let says = super::restarting::told(&song.made.stage, &tried).concat();
    let ends = ". It was started once more after that: `look` says how it is now.";
    assert!(says.starts_with("#207: ") && says.contains(" and failed again: "));
    assert!(
        says.ends_with(ends) && !says.contains("switched off"),
        "{says}"
    );
}

/// Only a person can give a section a track's name, and a section can't be stopped, given back or restarted.
#[test]
fn a_section_named_like_a_track_leaves_the_tracks_cues_clear() {
    let mut song = playing();
    let fields = [("name", "bass".into()), ("at", quarters(64.0))];
    song.song.made.make(Kind::Section, fields);
    // The reply calls the track by its id, since its name alone could be either.
    let bass = song.song.bass;
    for (word, says) in [
        ("stop", format!(": stop {bass}.")),
        ("back", format!(": give {bass} back to Song.")),
        (
            "automation_on",
            format!(": re-enable the automation on {bass}."),
        ),
        ("restart", format!("Nothing on {bass} has failed")),
    ] {
        let said = song.cues(json!({"do": [{word: "bass"}]}));
        assert!(!said.contains("could be"), "{word}: {said}");
        assert!(said.contains(&says), "{word}: {said}");
    }
}
