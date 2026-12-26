//! An agent's private tries, beside others who go on changing the song.
use super::*;
use crate::test_song::{Small, by, quarters, small, who};
use crate::{Dawai, Playback, Seen, Someone, edit, look, undo};
use serde_json::{Map, Value as Json};
use song::{Records, Who};
use stage::{Ask, Asked, Stage};
use std::collections::HashMap;

struct Desk {
    song: Small,
    seen: HashMap<Who, Seen>,
    tries: HashMap<Who, Tries>,
}

impl Dawai for Desk {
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
        let is = |id: &str| Someone {
            who: who(id),
            name: id.into(),
            before: vec![],
            is_person: id == "Robin",
        };
        vec![is("Robin"), is("Fern"), is("Moss")]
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

    fn is_loaded(&self, _: Id) -> bool {
        true
    }

    fn recording(&self, _: &str) -> Result<crate::Recording, crate::NotHere> {
        Err(crate::NotHere::Missing)
    }

    fn works(&mut self, _: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        Err("nothing slow is done here".into())
    }

    fn render(&mut self, _: Records, _: crate::ToHear, _: crate::Listens) -> Result<(), String> {
        Err("nothing is rendered here".into())
    }

    fn take_seen(&mut self, who: &Who) -> Option<Seen> {
        self.seen.remove(who)
    }

    fn keep_seen(&mut self, who: &Who, seen: Seen) {
        self.seen.insert(who.clone(), seen);
    }

    fn take_tries(&mut self, who: &Who) -> Tries {
        self.tries.remove(who).unwrap_or_default()
    }

    fn keep_tries(&mut self, who: &Who, tries: Tries) {
        self.tries.insert(who.clone(), tries);
    }
}

type Tool = fn(&mut Call) -> Result<String, Refusal>;

/// Fern and Moss are agents that have looked, and Robin made the song.
fn desk() -> Desk {
    let mut desk = Desk {
        song: small(),
        seen: HashMap::new(),
        tries: HashMap::new(),
    };
    for name in ["Fern", "Moss"] {
        desk.call(name, look, json!({})).unwrap();
    }
    desk
}

impl Desk {
    fn call(&mut self, name: &str, tool: Tool, fields: Json) -> Result<String, String> {
        let fields: Map<String, Json> = fields.as_object().unwrap().clone();
        let mut call = Call {
            by: &who(name),
            name,
            is_new: true,
            fields: &fields,
            here: &[],
            dawai: self,
        };
        tool(&mut call).map_err(|no| no.to_string())
    }

    #[track_caller]
    fn does(&mut self, fields: Json) -> String {
        let said = self.call("Fern", edit, fields);
        said.unwrap_or_else(|no| panic!("{no}"))
    }

    /// It has to be refused, with the song and every try as they were.
    #[track_caller]
    fn refuses(&mut self, tool: Tool, fields: Json) -> String {
        let (song, tries) = (
            self.records().clone(),
            self.tries.get(&who("Fern")).cloned(),
        );
        let no = self.call("Fern", tool, fields).unwrap_err();
        assert!(song == *self.records(), "{no}");
        let now = self.tries.get(&who("Fern")).cloned();
        assert_eq!(tries.unwrap_or_default(), now.unwrap_or_default(), "{no}");
        no
    }

    fn records(&self) -> &Records {
        self.song.made.song().records()
    }

    fn robin(&mut self, step: Step) -> u64 {
        self.song.made.edit(vec![step], "Robin").number
    }

    fn newest(&self) -> u64 {
        let newest = self.song.made.song().since(0).next_back();
        newest.unwrap().number
    }

    fn cutoff(&self) -> Option<f64> {
        self.records()
            .value(self.song.filter, "set.cutoff")?
            .number()
    }
}

fn set(name: &str, to: &str) -> Json {
    json!([{"set": {name: to}}])
}

#[test]
fn a_try_changes_nothing_until_it_is_applied_as_one_change() {
    let mut desk = desk();
    desk.song.made.stage.play();
    let (before, newest) = (desk.records().clone(), desk.newest());
    let next = desk.song.made.song().next_number();
    let said = desk.does(json!({"try": "darker", "steps": set("bass/filter.cutoff", "400 Hz")}));
    let first = "Your try \"darker\" has 1 edit now. Nobody else sees or hears it, and the song is as it was. `hear` and `look` take `try` too. \
                 edit {\"apply\":\"darker\"} puts it in.";
    assert_eq!(said.lines().next(), Some(first));
    assert!(
        said.contains("Bass/Filter.cutoff is 400 Hz. It was 1000 Hz"),
        "{said}"
    );
    // What the second one starts from is the try, and a new thing is there by its name.
    let clip = json!([{"add": "clip", "to": "bass", "name": "Reply", "at": "17|1", "for": "4 bars", "notes": "1|1 C2 1"}]);
    desk.does(json!({"try": "Darker", "steps": clip, "say": "an answer"}));
    let said = desk.does(json!({"try": "darker", "steps":
        [{"set": {"bass/filter.cutoff": "300 Hz"}}, {"notes": "bass/reply", "also": "1|3 G2 1"}]}));
    assert!(said.contains("It was 400 Hz"), "{said}");
    assert!(before == *desk.records());
    assert_eq!(
        (desk.newest(), desk.song.made.song().next_number()),
        (newest, next)
    );
    assert_eq!(desk.stage().waiting(), []);

    let said = desk.does(json!({"apply": "darker", "when": "now", "say": "darker"}));
    assert!(said.starts_with(&format!("#{next} ")), "{said}");
    assert_eq!(desk.newest(), next);
    assert_eq!(desk.cutoff(), Some(300.0));
    let clips = desk.records().of(Kind::Clip).map(|(id, _)| id);
    let reply = clips
        .filter(|id| desk.records().name(*id) == Some("Reply"))
        .last();
    assert_eq!(
        desk.records().naming_of(reply.unwrap(), Kind::Note).count(),
        2
    );
    desk.call("Fern", undo, json!({})).unwrap();
    assert!(before == *desk.records(), "one undo takes back all of it");
    assert!(
        desk.refuses(edit, json!({"apply": "darker"}))
            .contains("no try called")
    );
}

#[test]
fn applying_never_brings_back_what_a_person_deleted() {
    let mut desk = desk();
    // A new thing of the try isn't in the song either, but nobody deleted that.
    desk.does(json!({"try": "a", "steps": [{"add": "macro", "name": "Bite"}]}));
    let both = json!({"energy": "10 %", "bite": "20 %", "bass/answer.loop": "2 bars"});
    desk.does(json!({"try": "a", "steps": [{"set": both}]}));
    desk.does(json!({"try": "a", "steps": set("pads.level", "-3 dB")}));
    let answer = desk.song.answer;
    let number = desk.robin(Step::Remove(answer));
    let no = desk.refuses(edit, json!({"apply": "a"}));
    assert!(
        no.contains("Edit 2 of \"a\"") && !no.contains("Edit 3"),
        "{no}"
    );
    assert!(no.contains(&format!("#{number} Robin")), "{no}");
    // It goes on without that one, and says so.
    let said = desk.does(json!({"try": "a", "steps": set("pads.pan", "20 %")}));
    assert!(said.contains("Edit 2 of \"a\""), "{said}");
    assert!(desk.records().get(answer).is_none());
    // Once it's back, all of it fits.
    desk.song
        .made
        .stage
        .undo(number, Ask::person(by("Robin")))
        .unwrap();
    desk.call("Fern", look, json!({})).unwrap();
    desk.does(json!({"apply": "a"}));
}

#[test]
fn what_a_person_changed_is_only_replaced_once_the_agent_has_read_of_it() {
    let mut desk = desk();
    desk.does(json!({"try": "a", "steps": set("bass/filter.cutoff", "400 Hz")}));
    desk.robin(Step::set(desk.song.filter, "set.cutoff", 777.0));
    // Working on the try shows it as it is there, so that isn't having seen Robin's.
    desk.does(json!({"try": "a", "steps": set("bass/filter.cutoff", "500 Hz")}));
    let no = desk.refuses(edit, json!({"apply": "a"}));
    assert!(
        no.contains("Someone else changed this") && no.contains("777"),
        "{no}"
    );
    assert_eq!(desk.cutoff(), Some(777.0));
    desk.does(json!({"apply": "a"}));
    assert_eq!(desk.cutoff(), Some(500.0));
}

#[test]
fn each_agent_has_its_own_tries() {
    let mut desk = desk();
    desk.does(json!({"try": "a", "steps": set("bass.level", "-6 dB")}));
    let its = json!({"try": "a", "steps": set("bass.level", "-12 dB")});
    desk.call("Moss", edit, its).unwrap();
    desk.does(json!({"apply": "a"}));
    let says = |desk: &mut Desk, name| desk.call(name, look, json!({})).unwrap();
    let line = "Your private tries, not in the song: \"a\" (1 edit)";
    assert!(says(&mut desk, "Moss").contains(line));
    assert!(!says(&mut desk, "Fern").contains("private tries"));
}

#[test]
fn undo_takes_back_the_last_edit_and_drop_all_of_it() {
    let mut desk = desk();
    let before = desk.records().clone();
    desk.does(json!({"try": "a", "steps": set("bass.level", "-6 dB")}));
    desk.does(json!({"try": "a", "steps": set("bass.level", "-9 dB"), "say": "softer still"}));
    let back = |desk: &mut Desk| desk.call("Fern", undo, json!({"try": "a"}));
    assert_eq!(
        back(&mut desk).unwrap(),
        "Taken back: softer still\nYour try \"a\" has 1 edit now."
    );
    let said = desk.does(json!({"try": "a", "steps": set("bass.level", "-7 dB")}));
    assert!(said.contains("It was -6 dB"), "{said}");
    back(&mut desk).unwrap();
    assert!(back(&mut desk).unwrap().ends_with("so it's gone."));
    assert!(back(&mut desk).is_err());
    desk.does(json!({"try": "b", "steps": set("bass.level", "-6 dB")}));
    let said = desk.does(json!({"drop": "b"}));
    assert_eq!(
        said,
        "Your try \"b\" is gone, with 1 edit in it. The song is as it was."
    );
    assert!(before == *desk.records());
}

/// Both ways side by side would be up to twice as loud.
#[test]
fn an_edit_that_rewires_what_a_person_has_rewired_since_is_left_out() {
    let mut desk = desk();
    let filter = desk.song.filter;
    desk.does(json!({"try": "a", "steps": [{"remove": "bass/filter"}]}));
    desk.does(json!({"try": "a", "steps": set("pads.level", "-3 dB")}));
    // Turning it isn't in the way.
    desk.robin(Step::set(filter, "set.cutoff", 500.0));
    let said = desk.does(json!({"try": "a", "steps": set("pads.pan", "20 %")}));
    assert!(!said.contains("doesn't fit"), "{said}");

    let place = |desk: &mut Desk, steps: Json| {
        desk.call("Robin", look, json!({})).unwrap();
        desk.call("Robin", edit, json!({"steps": steps})).unwrap();
        desk.newest()
    };
    place(&mut desk, json!([{"remove": "bass/filter"}]));
    let another = json!([{"add": "node", "is": "filter", "name": "Dark", "to": "bass/voice"}]);
    // Both are in the way, and the newer one is named.
    let number = place(&mut desk, another);
    desk.call("Fern", look, json!({})).unwrap();
    // Sending it again doesn't help.
    for _ in 0..2 {
        let no = desk.refuses(edit, json!({"apply": "a"}));
        let why = format!(
            "doesn't fit the song now: the connections around it have changed since, in #{number} Robin: "
        );
        assert!(no.contains(&why) && no.contains("Edit 1 of \"a\""), "{no}");
        assert!(!no.contains("Edit 2") && !no.contains("Edit 3"), "{no}");
    }
    for _ in 0..3 {
        desk.call("Fern", undo, json!({"try": "a"})).unwrap();
    }
    desk.does(json!({"try": "a", "steps": [{"remove": "bass/dark"}]}));
    desk.does(json!({"apply": "a"}));
}

/// The first edit only takes away, and that's done if it's gone. Only with the second one is it in the way.
#[test]
fn the_reply_to_a_connection_says_which_earlier_edit_it_makes_wrong() {
    let mut desk = desk();
    let voice = json!({"disconnect": "bass/voice", "from": "bass"});
    desk.does(json!({"try": "a", "steps": [voice.clone()]}));
    desk.call("Robin", look, json!({})).unwrap();
    desk.call("Robin", edit, json!({"steps": [voice]})).unwrap();
    let said = desk.does(json!({"try": "a", "steps": set("pads.pan", "20 %")}));
    assert!(!said.contains("doesn't fit"), "{said}");
    let join = json!([{"connect": "bass/voice", "to": "bass"}]);
    let said = desk.does(json!({"try": "a", "steps": join}));
    assert!(said.contains("Edit 1 of \"a\""), "{said}");
    assert!(
        desk.refuses(edit, json!({"apply": "a"}))
            .contains("Edit 1 of \"a\"")
    );
}

#[test]
fn what_cannot_be_in_a_try_is_refused() {
    let mut desk = desk();
    desk.does(json!({"try": "a", "steps": set("bass.level", "-6 dB")}));
    let idea = json!({"add": "clip", "to": "bass", "name": "New", "row": true, "loop": "1 bar", "launch": true, "notes": "1|1 C2 1"});
    let sample = json!({"add": "sample", "name": "x", "render": ["bass"], "bars": "1-2"});
    let player = json!({"add": "player", "name": "gaps", "to": "bass/answer", "code": "1"});
    for (fields, says) in [
        (
            json!({"try": "a", "steps": [idea]}),
            "Nothing in a try plays",
        ),
        (
            json!({"try": "a", "steps": [sample]}),
            "takes work of its own first",
        ),
        (
            json!({"try": "a", "steps": [player]}),
            "The code of a player",
        ),
        (
            json!({"try": "a", "steps": [{"keep": "last 4 bars"}]}),
            "can't be kept in a try",
        ),
        (
            json!({"try": "a", "when": "now", "steps": set("bass.level", "0 dB")}),
            "Nothing in a try lands",
        ),
        (json!({"try": "a", "apply": "a"}), "only one of these"),
        (
            json!({"apply": "a", "steps": set("bass.level", "0 dB")}),
            "only one of these",
        ),
        (
            json!({"try": " ", "steps": set("bass.level", "0 dB")}),
            "can't have that name",
        ),
        (
            json!({"try": "a", "steps": set("bass.level", "loud")}),
            "loud",
        ),
        (json!({"try": "a"}), "`edit` needs `steps`"),
        (json!({}), "`edit` needs `steps`"),
        (
            json!({"apply": "b"}),
            "You have no try called \"b\". Yours: \"a\" (1 edit)",
        ),
    ] {
        let no = desk.refuses(edit, fields.clone());
        assert!(no.contains(says), "{fields}: {no}");
    }
    let same = desk.does(json!({"try": "a", "steps": set("bass.level", "-6 dB")}));
    assert!(
        same.starts_with("It was all like that already, so nothing was added."),
        "{same}"
    );
    for n in 1..MOST_TRIES {
        desk.does(json!({"try": format!("{n}"), "steps": set("bass.level", "-6 dB")}));
    }
    let more = json!({"try": "one more", "steps": set("bass.level", "-6 dB")});
    assert!(desk.refuses(edit, more).contains("8 tries already"));
}

#[test]
fn a_look_at_a_try_shows_what_is_in_it_and_counts_as_having_seen_nothing() {
    let mut desk = desk();
    desk.does(json!({"try": "a", "steps": [{"add": "macro", "name": "Bite"}], "say": "a knob"}));
    let both = json!({"bass/filter.cutoff": "400 Hz", "bass/answer.loop": "2 bars"});
    desk.does(json!({"try": "a", "steps": [{"set": both}]}));
    desk.robin(Step::set(desk.song.filter, "set.cutoff", 777.0));
    let seen = desk.seen.clone();
    let looks = |desk: &mut Desk, fields: Json| desk.call("Fern", look, fields).unwrap();
    let says = looks(&mut desk, json!({"try": "a"}));
    let first = "Your try \"a\" has 2 edits, not in the song. edit {\"apply\":\"a\"} puts it in.\n1. a knob\n2. ";
    assert!(says.starts_with(first), "{says}");
    let says = looks(
        &mut desk,
        json!({"try": "a", "at": ["bass/filter.cutoff", "bite"]}),
    );
    assert!(
        says.starts_with("As it is in your try \"a\":\n\n"),
        "{says}"
    );
    assert!(says.contains("400 Hz") && says.contains("Bite"), "{says}");
    assert_eq!(seen, desk.seen);
    let no = desk.refuses(edit, json!({"apply": "a"}));
    assert!(no.contains("777"), "{no}");

    // Both say what isn't in it any more.
    desk.robin(Step::Remove(desk.song.answer));
    for fields in [json!({"try": "a"}), json!({"try": "a", "at": ["bite"]})] {
        let says = looks(&mut desk, fields);
        assert!(says.contains("Edit 2 of \"a\""), "{says}");
        let at = says.starts_with("As it is");
        let ends = says.matches("What doesn't fit isn't in this.").count();
        assert_eq!(ends, usize::from(at), "{says}");
    }
    assert!(
        desk.refuses(look, json!({"try": "b"}))
            .contains("no try called")
    );
    let no = desk.refuses(look, json!({"try": "a", "bars": "1"}));
    assert!(no.contains("needs `at`"), "{no}");
    let no = desk.refuses(
        look,
        json!({"try": "a", "at": ["bass/filter.cutoff", "nothing"]}),
    );
    assert!(no.contains("nothing"), "{no}");
}

#[test]
fn a_look_at_a_long_try_says_what_no_longer_fits_however_much_of_it_is_cut() {
    let mut desk = desk();
    let long = "a long word about this edit ".repeat(5);
    for n in 1..80 {
        let level = set("pads.level", &format!("-{}.{} dB", n / 10 + 1, n % 10));
        desk.does(json!({"try": "a", "steps": level, "say": format!("{long}{n}")}));
    }
    let bars = set("bass/answer.loop", "2 bars");
    desk.does(json!({"try": "a", "steps": bars, "say": format!("{long}80")}));
    let number = desk.robin(Step::Remove(desk.song.answer));
    let says = desk.call("Fern", look, json!({"try": "a"})).unwrap();
    let lines: Vec<&str> = says.lines().collect();
    assert!(lines[0].contains("has 80 edits"), "{says}");
    assert!(lines[1].starts_with("Edit 80 of \"a\""), "{says}");
    assert!(lines[1].contains(&format!("#{number} Robin")), "{says}");
    assert!(lines[2].starts_with("1. "), "{says}");
    // Or it wouldn't try what it's for.
    let shown = lines.len() - 3;
    let last = format!("and {} later edits", 80 - shown);
    assert_eq!(*lines.last().unwrap(), last);
}

/// Four bars go in at bar 9, right after Answer.
fn longer() -> Json {
    json!([{"add": "bars", "at": "9|1", "for": "4 bars"}])
}

fn at(desk: &Desk, id: Id) -> f64 {
    let at = crate::about::time_in(desk.records(), id, "at");
    at.unwrap().quarters()
}

/// The section at bar 5.
fn verse(desk: &Desk) -> Id {
    let mut sections = desk.records().of(Kind::Section).map(|(id, _)| id);
    sections.next().unwrap()
}

#[test]
fn a_try_with_bars_is_refused_once_the_timeline_has_changed() {
    type Did = fn(&mut Desk) -> (Id, f64);
    let robin_adds: Did = |desk| {
        let made = &mut desk.song.made;
        let id = made.make(
            Kind::Section,
            [("name", "Outro".into()), ("at", quarters(40.0))],
        );
        (id, 40.0)
    };
    let robin_moves: Did = |desk| {
        let verse = verse(desk);
        desk.robin(Step::set(verse, "at", quarters(48.0)));
        (verse, 48.0)
    };
    let fern_adds: Did = |desk| {
        let step = json!({"add": "clip", "to": "bass", "name": "More", "at": "11|1", "loop": "1 bar", "for": "1 bar", "notes": "1|1 C2 1"});
        desk.does(json!({"steps": [step]}));
        let clips = desk.records().of(Kind::Clip).map(|(id, _)| id);
        (clips.last().unwrap(), 40.0)
    };
    for (who, did) in [
        ("Robin", robin_adds),
        ("Robin", robin_moves),
        ("Fern", fern_adds),
    ] {
        let mut desk = desk();
        // Fern has read of everything, so only the rule can stop it.
        desk.does(json!({"try": "longer", "steps": longer()}));
        let (id, place) = did(&mut desk);
        let title = desk
            .song
            .made
            .song()
            .since(0)
            .next_back()
            .unwrap()
            .title
            .clone();
        let why = format!(
            "Edit 1 of \"longer\" (Added 4 empty bars at bar 9. What was at bar 9 is at bar 13 now, and everything after it is 4 bars \
             later too) doesn't fit the song now: what's on the timeline has changed since, in #{} {who}: {title}",
            desk.newest()
        );
        let shown = desk.call("Fern", look, json!({"try": "longer"})).unwrap();
        // The same again doesn't help.
        for _ in 0..2 {
            let no = desk.refuses(edit, json!({"apply": "longer"}));
            let first = no.lines().next().unwrap();
            assert!(
                first.starts_with("Edit 1 of \"longer\" (Added 4 empty bars at bar 9"),
                "{no}"
            );
            let end = why.split_once(") doesn't fit").unwrap().1;
            assert!(first.contains(end), "{no}\n{why}");
            assert!(shown.contains(end), "{shown}\n{why}");
            assert_eq!(at(&desk, id), place);
        }
        // Taken back and made again it's for the song as it is.
        desk.call("Fern", undo, json!({"try": "longer"})).unwrap();
        desk.does(json!({"try": "longer", "steps": longer()}));
        desk.does(json!({"apply": "longer"}));
        assert_eq!(at(&desk, id), place + 16.0);
    }
}

#[test]
fn a_try_with_bars_still_goes_in_after_a_change_to_a_sound() {
    let mut desk = desk();
    let verse = verse(&desk);
    let steps = json!([{"add": "bars", "at": "3|1", "for": "4 bars"}]);
    desk.does(json!({"try": "longer", "steps": steps}));
    desk.robin(Step::set(desk.song.filter, "set.cutoff", 777.0));
    desk.robin(Step::set(desk.song.idea, "name", "Riff"));
    desk.does(json!({"apply": "longer"}));
    assert_eq!((at(&desk, verse), desk.cutoff()), (32.0, Some(777.0)));
}

/// The second part of a clip that's cut is a copy, so a note that's gone would come back in it.
#[test]
fn a_try_that_cuts_a_clip_is_refused_once_somebody_changed_its_notes() {
    let mut desk = desk();
    let steps = json!([{"clear": ["bass"], "bars": "2"}]);
    desk.does(json!({"try": "gap", "steps": steps}));
    let answer = desk.song.answer;
    let last = desk.records().naming_of(answer, Kind::Note).last().unwrap();
    let number = desk.robin(Step::Remove(last));
    let no = desk.refuses(edit, json!({"apply": "gap"}));
    let why = format!(
        "doesn't fit the song now: a clip that it cuts in two has changed since, in #{number} Robin: "
    );
    assert!(no.contains(&why), "{no}");
    desk.call("Fern", undo, json!({"try": "gap"})).unwrap();
    desk.does(json!({"try": "gap", "steps": steps}));
    desk.robin(Step::set(desk.song.answer, "name", "Call"));
    desk.does(json!({"apply": "gap"}));
}
